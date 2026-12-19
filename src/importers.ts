import { parse } from 'yaml'
import { newRequest, type ApiRequest, type Pair, type Workspace } from './types'
import { normalizeWorkspace } from './folders'
import { validateScriptLibrary, validStep } from './scriptSteps'

export interface ImportResult { requests: ApiRequest[]; warnings: string[]; globals?: Pair[] }
const field = (key: string, value = '', metadata: Partial<Pick<Pair, 'name' | 'defaultValue' | 'description'>> = {}): Pair => ({ key, value, enabled: true, ...metadata })
const text = (value: unknown): string => typeof value === 'string' ? value : value == null ? '' : JSON.stringify(value)
const methods = ['get', 'post', 'put', 'patch', 'delete', 'head', 'options', 'trace']

export function shellWords(input: string): string[] {
  const words: string[] = []
  let word = '', quote = '', started = false
  for (let index = 0; index < input.length; index++) {
    const char = input[index]!
    if (char === '\\' && quote !== "'") {
      const next = input[++index]
      if (next === undefined) throw new Error('cURL 转义符后缺少字符')
      if (next !== '\n') { word += next; started = true }
    } else if (quote) {
      if (char === quote) quote = ''
      else word += char
    } else if (char === '"' || char === "'") { quote = char; started = true }
    else if (/\s/.test(char)) { if (started) words.push(word); word = ''; started = false }
    else if ('|;&<>`'.includes(char) || (char === '$' && input[index + 1] === '(')) throw new Error('不支持 shell 管道、重定向或命令替换')
    else { word += char; started = true }
  }
  if (quote) throw new Error('cURL 引号未闭合')
  if (started) words.push(word)
  return words
}

export function importCurl(input: string): ImportResult {
  const words = shellWords(input.trim())
  if (words.shift() !== 'curl') throw new Error('请粘贴以 curl 开头的命令')
  const request = newRequest('cURL 导入')
  const warnings: string[] = []
  let explicitMethod = false
  let dataContentType = ''
  request.redirects = false
  for (let index = 0; index < words.length; index++) {
    let option = words[index]!
    let inline: string | undefined
    if (/^--[^=]+=/.test(option)) { const split = option.indexOf('='); inline = option.slice(split + 1); option = option.slice(0, split) }
    else if (/^-[XHduF].+/.test(option)) { inline = option.slice(2); option = option.slice(0, 2) }
    const value = () => {
      const result = inline ?? words[++index]
      if (result === undefined) throw new Error(`${option} 缺少参数`)
      return result
    }
    switch (option) {
      case '-X': case '--request': request.method = value().toUpperCase(); explicitMethod = true; break
      case '--url': if (request.url) throw new Error('一次只能导入一个 URL'); request.url = value(); break
      case '-H': case '--header': {
        const header = value(), split = header.indexOf(':')
        if (split < 1) throw new Error('Header 必须采用 Key: Value 格式')
        request.headers.push(field(header.slice(0, split).trim(), header.slice(split + 1).trim())); break
      }
      case '-d': case '--data': case '--data-raw': case '--data-binary': case '--json': {
        const body = value()
        if (option !== '--data-raw' && body.startsWith('@')) throw new Error('暂不支持 cURL 从文件读取请求体，请在编辑器中填写')
        if (request.bodyKind === 'multipart') throw new Error('不能混合表单文件与原始请求体')
        if (request.body) throw new Error('暂不支持多个 --data 参数，请合并后导入')
        request.body = body; request.bodyKind = option === '--json' ? 'json' : 'text'
        if (!explicitMethod) request.method = 'POST'
        if (option === '--json') request.headers.push(field('Accept', 'application/json'))
        else dataContentType = 'application/x-www-form-urlencoded'
        break
      }
      case '-F': case '--form': {
        if (request.bodyKind !== 'none' && request.bodyKind !== 'multipart') throw new Error('不能混合原始请求体和 multipart')
        const entry = value(), split = entry.indexOf('=')
        if (split < 1 || entry.includes(';')) throw new Error('仅支持简单的 -F key=value 或 -F key=@file')
        const content = entry.slice(split + 1)
        request.form.push({ ...field(entry.slice(0, split), content.replace(/^@/, '')), file: content.startsWith('@') })
        request.bodyKind = 'multipart'; if (!explicitMethod) request.method = 'POST'; break
      }
      case '-u': case '--user': {
        const credentials = value(), split = credentials.indexOf(':')
        request.auth.kind = 'basic'; request.auth.username = split < 0 ? credentials : credentials.slice(0, split); request.auth.password = split < 0 ? '' : credentials.slice(split + 1); break
      }
      case '-L': case '--location': request.redirects = true; break
      case '-I': case '--head': request.method = 'HEAD'; explicitMethod = true; break
      case '-m': case '--max-time': {
        request.timeout = Number(value())
        if (!Number.isInteger(request.timeout) || request.timeout < 1 || request.timeout > 300) throw new Error('超时范围为 1–300 秒的整数')
        break
      }
      case '--compressed': warnings.push('--compressed 未迁移：首版保留服务端返回的原始字节，不自动解压'); break
      case '-s': case '--silent': case '-S': case '--show-error': case '-v': case '--verbose': warnings.push(`${option} 是终端显示选项，已忽略`); break
      default:
        if (option.startsWith('-')) throw new Error(`不支持参数 ${option}，请移除或手动配置；未导入任何请求`)
        if (request.url) throw new Error('一次只能导入一个 URL')
        request.url = option
    }
  }
  if (!/^https?:\/\//.test(request.url)) throw new Error('cURL 缺少有效 HTTP/HTTPS URL')
  if (dataContentType && !request.headers.some(header => header.key.toLowerCase() === 'content-type')) request.headers.push(field('Content-Type', dataContentType))
  if (request.headers.some(header => header.key.toLowerCase() === 'content-type' && header.value.includes('application/json')) && request.bodyKind === 'text') request.bodyKind = 'json'
  request.name = new URL(request.url).pathname || 'cURL 请求'
  return { requests: [request], warnings }
}

function postmanValue(value: unknown): string {
  if (Array.isArray(value)) return postmanValue(value[0])
  if (value && typeof value === 'object' && 'value' in value) return text((value as { value?: unknown }).value)
  return text(value)
}

function postmanHeaders(items: unknown): Pair[] {
  if (!Array.isArray(items)) return []
  return items.flatMap(item => {
    if (!item || typeof item !== 'object') return []
    const header = item as { key?: unknown; value?: unknown; disabled?: unknown; description?: unknown }
    if (typeof header.key !== 'string' || !header.key.trim()) return []
    return [{ ...field(header.key, postmanValue(header.value), { description: text(header.description) }), enabled: header.disabled !== true }]
  })
}

function postmanAuth(raw: any, warnings: Set<string>): ApiRequest['auth'] {
  const auth = { kind: 'none' as const, token: '', username: '', password: '', key: 'X-API-Key', value: '', location: 'header' as const }
  if (!raw || typeof raw !== 'object' || typeof raw.type !== 'string') return auth
  if (raw.type === 'bearer') return { ...auth, kind: 'bearer', token: postmanValue(raw.bearer) }
  if (raw.type === 'basic') return { ...auth, kind: 'basic', username: postmanValue(raw.basic?.find?.((item: any) => item.key === 'username')?.value), password: postmanValue(raw.basic?.find?.((item: any) => item.key === 'password')?.value) }
  if (raw.type === 'apikey') {
    const key = postmanValue(raw.apikey?.find?.((item: any) => item.key === 'key')?.value)
    const value = postmanValue(raw.apikey?.find?.((item: any) => item.key === 'value')?.value)
    const location = postmanValue(raw.apikey?.find?.((item: any) => item.key === 'in')?.value)
    return { ...auth, kind: 'apiKey', key: key || auth.key, value, location: location === 'query' ? 'query' : 'header' }
  }
  warnings.add(`认证 ${raw.type} 未迁移，请手动配置`)
  return auth
}

function postmanUrl(raw: unknown): { url: string; query: Pair[] } {
  if (typeof raw === 'string') return { url: raw, query: [] }
  if (!raw || typeof raw !== 'object') return { url: '', query: [] }
  const value = raw as { raw?: unknown; protocol?: unknown; host?: unknown; path?: unknown; query?: unknown }
  const host = Array.isArray(value.host) ? value.host.join('.') : text(value.host)
  const path = Array.isArray(value.path) ? value.path.join('/') : text(value.path)
  const rawUrl = typeof value.raw === 'string' ? value.raw : `${value.protocol ? `${value.protocol}://` : ''}${host}${path ? `/${path}` : ''}`
  const query = Array.isArray(value.query) ? value.query.flatMap(item => {
    if (!item || typeof item !== 'object') return []
    const pair = item as { key?: unknown; value?: unknown; disabled?: unknown; description?: unknown }
    return typeof pair.key === 'string' && pair.key ? [{ ...field(pair.key, postmanValue(pair.value), { description: text(pair.description) }), enabled: pair.disabled !== true }] : []
  }) : []
  return { url: rawUrl, query }
}

function postmanEvents(items: unknown, listen: string): string {
  if (!Array.isArray(items)) return ''
  return items.filter(item => item?.listen === listen && Array.isArray(item.script?.exec)).map(item => item.script.exec.join('\n')).join('\n\n')
}

export function importPostmanCollection(input: string): ImportResult {
  const document = JSON.parse(input) as any
  const schema = String(document?.info?.schema ?? '')
  if (!schema.includes('/collection/v2.0') && !schema.includes('/collection/v2.1')) throw new Error('仅支持 Postman Collection 2.0 / 2.1 JSON')
  if (!Array.isArray(document.item)) throw new Error('Postman Collection 缺少 item')
  const warnings = new Set<string>()
  const requests: ApiRequest[] = []
  const inheritedPre = postmanEvents(document.event, 'prerequest')
  const inheritedPost = postmanEvents(document.event, 'test')
  const walk = (items: unknown[], parents: string[]) => {
    for (const item of items) {
      if (!item || typeof item !== 'object') continue
      const entry = item as any
      if (Array.isArray(entry.item)) { walk(entry.item, [...parents, String(entry.name || '未命名集合')]); continue }
      if (!entry.request || typeof entry.request !== 'object') { warnings.add(`条目 ${entry.name || '未命名'} 没有可导入的请求`); continue }
      const raw = entry.request
      const request = newRequest(parents.join(' / ') || String(document.info?.name || 'Postman 导入'))
      request.name = String(entry.name || raw.name || '未命名请求')
      request.description = typeof raw.description === 'string' ? raw.description : text(raw.description)
      request.method = String(raw.method || 'GET').toUpperCase()
      const url = postmanUrl(raw.url)
      request.url = url.url
      request.query = url.query
      request.headers = postmanHeaders(raw.header)
      request.auth = postmanAuth(raw.auth, warnings)
      if (raw.body && typeof raw.body === 'object') {
        if (raw.body.mode === 'raw') {
          request.body = typeof raw.body.raw === 'string' ? raw.body.raw : text(raw.body.raw)
          request.bodyKind = raw.body.options?.raw?.language === 'json' || request.headers.some(header => header.key.toLowerCase() === 'content-type' && header.value.includes('json')) ? 'json' : 'text'
        } else if (raw.body.mode === 'urlencoded' || raw.body.mode === 'formdata') {
          request.bodyKind = raw.body.mode === 'formdata' ? 'multipart' : 'form'
          request.form = Array.isArray(raw.body[raw.body.mode]) ? raw.body[raw.body.mode].flatMap((item: any) => {
            if (!item || typeof item.key !== 'string' || !item.key) return []
            const isFile = raw.body.mode === 'formdata' && item.type === 'file'
            return [{ key: item.key, value: isFile ? postmanValue(item.src) : postmanValue(item.value), enabled: item.disabled !== true, file: isFile }]
          }) : []
        } else if (raw.body.mode === 'file') {
          warnings.add(`${request.name}：文件正文未迁移，请重新选择文件`)
        } else if (raw.body.mode) warnings.add(`${request.name}：正文模式 ${raw.body.mode} 未迁移`)
      }
      request.preScript = [inheritedPre, postmanEvents(entry.event ?? raw.event, 'prerequest')].filter(Boolean).join('\n\n')
      request.postScript = [inheritedPost, postmanEvents(entry.event ?? raw.event, 'test')].filter(Boolean).join('\n\n')
      request.scriptsEnabled = false
      if (request.preScript || request.postScript) warnings.add(`${request.name}：脚本已导入但默认关闭，请检查同步 SDK 兼容性`)
      requests.push(request)
    }
  }
  walk(document.item, [])
  const globals = Array.isArray(document.variable) ? document.variable.flatMap((item: any) => typeof item?.key === 'string' && item.key ? [{ key: item.key, value: postmanValue(item.value ?? item.initial), enabled: item.disabled !== true, secret: item.type === 'secret' }] : []) : []
  if (document.auth) warnings.add('Collection 级认证不会自动继承到请求，请检查每个请求的认证配置')
  if (!requests.length) throw new Error('没有找到可导入的 Postman 请求')
  return { requests, warnings: [...warnings], globals }
}

type Node = Record<string, any>
export function importOpenApi(input: string): ImportResult {
  const document = parse(input, { maxAliasCount: 50 }) as Node
  if (!document || !/^3\.(0|1)\./.test(document.openapi)) throw new Error('仅支持 OpenAPI 3.0 / 3.1 JSON 或 YAML')
  if (!document.paths || typeof document.paths !== 'object') throw new Error('OpenAPI 缺少 paths')
  const warnings = new Set<string>()
  const resolve = (node: Node | undefined, seen = new Set<string>()): Node => {
    if (!node || typeof node !== 'object') return {}
    if (!node.$ref) return node
    if (typeof node.$ref !== 'string' || !node.$ref.startsWith('#/')) { warnings.add(`未解析外部引用 ${node.$ref}`); return {} }
    if (seen.has(node.$ref)) { warnings.add(`跳过循环引用 ${node.$ref}`); return {} }
    seen.add(node.$ref)
    const target = node.$ref.slice(2).split('/').reduce((value: any, key: string) => value?.[key.replace(/~1/g, '/').replace(/~0/g, '~')], document)
    if (!target) warnings.add(`引用不存在 ${node.$ref}`)
    return resolve(target, seen)
  }
  const example = (raw: Node, depth = 0): unknown => {
    if (depth > 6) { warnings.add('Schema 示例生成最多展开 6 层'); return null }
    const schema = resolve(raw)
    if (schema.example !== undefined) return schema.example
    if (schema.default !== undefined) return schema.default
    if (schema.enum?.length) return schema.enum[0]
    if (schema.oneOf || schema.anyOf || schema.allOf) warnings.add('组合 Schema 未合并，请检查请求体')
    if (schema.type === 'object' || schema.properties) return Object.fromEntries(Object.entries(schema.properties ?? {}).map(([key, value]) => [key, example(value as Node, depth + 1)]))
    if (schema.type === 'array') return [example(schema.items ?? {}, depth + 1)]
    if (schema.type === 'integer' || schema.type === 'number') return 0
    if (schema.type === 'boolean') return false
    return ''
  }
  const requests: ApiRequest[] = []
  for (const [path, raw] of Object.entries(document.paths)) {
    const item = resolve(raw as Node)
    for (const method of methods) {
      if (!item[method]) continue
      const operation = resolve(item[method])
      const request = newRequest(operation.tags?.[0] || document.info?.title || 'OpenAPI 导入')
      request.method = method.toUpperCase(); request.name = operation.summary || operation.operationId || path
      request.description = operation.description || ''
      const servers = operation.servers || item.servers || document.servers || []
      if (servers.length > 1) warnings.add('多个 server 仅使用第一项')
      const server = servers[0] || { url: '{{baseUrl}}' }
      let base = String(server.url).replace(/\{([^{}]+)\}/g, (match, name) => text(server.variables?.[name]?.default) || `{{${name}}}`)
      if (base.includes('{{{')) base = '{{baseUrl}}'
      if (base.startsWith('/')) { base = `{{baseUrl}}${base}`; warnings.add('相对 server URL 需要配置 baseUrl 环境变量') }
      request.url = base.replace(/\/$/, '') + path.replace(/\{([^{}]+)\}/g, '{{$1}}')
      const merged = new Map<string, Node>()
      for (const param of [...(item.parameters || []), ...(operation.parameters || [])]) { const value = resolve(param); merged.set(`${value.in}:${value.name}`, value) }
      for (const param of merged.values()) {
        if (!param.name) continue
        const schema = resolve(param.schema || {})
        const value = text(param.example ?? schema.example ?? schema.default ?? example(schema))
        const metadata = { name: text(param['x-name'] ?? schema.title), defaultValue: schema.default === undefined ? '' : text(schema.default), description: text(param.description) }
        if (param.style || param.explode !== undefined || schema.type === 'object' || schema.type === 'array') warnings.add(`${request.name}：参数 ${param.name} 的复杂序列化需手动核对`)
        if (param.in === 'query') request.query.push(field(param.name, value, metadata))
        else if (param.in === 'header') request.headers.push(field(param.name, value, metadata))
        else if (param.in === 'path') warnings.add(`路径参数 ${param.name} 已转换为环境变量，请填写`)
        else warnings.add(`未迁移 ${param.in} 参数 ${param.name}`)
      }
      const body = resolve(operation.requestBody)
      if (body.content) {
        const contentTypes = Object.keys(body.content)
        const type = contentTypes.find(type => type.includes('json')) || contentTypes[0]!
        if (contentTypes.length > 1) warnings.add(`${request.name}：请求体仅导入 ${type}`)
        const media = body.content[type]
        const namedExample = Object.values(media.examples || {})[0] as Node | undefined
        const value = media.example ?? (namedExample ? resolve(namedExample).value : undefined) ?? example(media.schema || {})
        if (type.includes('json')) { request.bodyKind = 'json'; request.body = JSON.stringify(value, null, 2); request.headers.push(field('Content-Type', type)) }
        else if (type === 'application/x-www-form-urlencoded' || type === 'multipart/form-data') {
          request.bodyKind = type.startsWith('multipart') ? 'multipart' : 'form'
          request.form = Object.entries((value && typeof value === 'object') ? value : {}).map(([key, value]) => ({ ...field(key, text(value)), file: resolve(resolve(media.schema).properties?.[key]).format === 'binary' }))
          if (media.encoding) warnings.add(`${request.name}：自定义表单 encoding 未迁移`)
        } else { request.bodyKind = 'text'; request.body = text(value); request.headers.push(field('Content-Type', type)) }
      }
      const security = operation.security ?? document.security
      if (security?.length) {
        const entries = Object.keys(security[0])
        if (security.length > 1 || entries.length > 1) warnings.add(`${request.name}：多认证方案仅迁移第一项`)
        const scheme = resolve(document.components?.securitySchemes?.[entries[0]!])
        if (scheme.type === 'http' && scheme.scheme?.toLowerCase() === 'bearer') { request.auth.kind = 'bearer'; request.auth.token = '{{token}}' }
        else if (scheme.type === 'http' && scheme.scheme?.toLowerCase() === 'basic') { request.auth.kind = 'basic'; request.auth.username = '{{username}}'; request.auth.password = '{{password}}' }
        else if (scheme.type === 'apiKey' && ['header', 'query'].includes(scheme.in)) { request.auth.kind = 'apiKey'; request.auth.key = scheme.name; request.auth.value = '{{apiKey}}'; request.auth.location = scheme.in }
        else warnings.add(`${request.name}：认证 ${entries[0]} 需手动配置`)
      }
      if (operation.callbacks) warnings.add(`${request.name}：callbacks 未迁移`)
      requests.push(request)
    }
  }
  if (document.webhooks) warnings.add('webhooks 未迁移')
  if (/\bx-[\w-]+/.test(input)) warnings.add('厂商 x-* 扩展（包括脚本和 Mock）未迁移')
  warnings.add('仅迁移请求定义与示例；响应 Schema、响应示例、链接及文档元数据不保存')
  if (!requests.length) throw new Error('没有找到可导入的 HTTP 接口')
  return { requests, warnings: [...warnings] }
}

export function parseBackup(input: string): Workspace {
  const data = JSON.parse(input)
  if ((data?.defaultTimeout !== undefined && (!Number.isInteger(data.defaultTimeout) || data.defaultTimeout < 1 || data.defaultTimeout > 300)) || (data?.defaultRedirects !== undefined && typeof data.defaultRedirects !== 'boolean')) throw new Error('项目默认配置无效')
  if (data?.version !== 1 || !Array.isArray(data.requests) || !Array.isArray(data.folders) || !Array.isArray(data.environments) || !Array.isArray(data.globals) || typeof data.activeEnvironment !== 'string') throw new Error('不是有效的 SmartAPI v1 备份')
  if (data.scriptLibrary === undefined) data.scriptLibrary = []
  validateScriptLibrary(data.scriptLibrary)
  const validPairs = (items: any): boolean => Array.isArray(items) && items.every(item => item && typeof item.key === 'string' && typeof item.value === 'string' && typeof item.enabled === 'boolean' && (item.name === undefined || typeof item.name === 'string') && (item.defaultValue === undefined || typeof item.defaultValue === 'string') && (item.description === undefined || typeof item.description === 'string') && (item.secret === undefined || typeof item.secret === 'boolean') && (item.file === undefined || typeof item.file === 'boolean'))
  const ids = new Set<string>()
  for (const request of data.requests) {
    if (request?.parentRequestId !== undefined && typeof request.parentRequestId !== 'string') throw new Error('用例所属接口字段无效')
    if (!request || !['id', 'name', 'folder', 'method', 'url', 'body', 'description'].every(key => typeof request[key] === 'string') || ids.has(request.id)) throw new Error('备份中请求字段无效或 ID 重复')
    ids.add(request.id)
    if ([request.preScriptKind, request.postScriptKind].some(kind => kind !== undefined && !['javascript', 'shell'].includes(kind)) || (request.scriptDirectory !== undefined && typeof request.scriptDirectory !== 'string')) throw new Error('备份中的脚本语言或工作目录无效')
    if ((request.preScript !== undefined && typeof request.preScript !== 'string') || (request.postScript !== undefined && typeof request.postScript !== 'string') || (request.scriptsEnabled !== undefined && typeof request.scriptsEnabled !== 'boolean')) throw new Error('备份中的脚本配置无效')
    for (const steps of [request.preScripts, request.postScripts]) {
      if (steps === undefined) continue
      if (!Array.isArray(steps) || steps.length > 20 || !steps.every(validStep) || new Set(steps.map(step => step.id)).size !== steps.length) throw new Error('备份中的脚本列表无效')
    }
    request.scriptsEnabled = false
    if (![request.query, request.headers, request.form].every(validPairs) || !['none', 'json', 'text', 'form', 'multipart'].includes(request.bodyKind) || !Number.isInteger(request.timeout) || request.timeout < 1 || request.timeout > 300 || typeof request.redirects !== 'boolean') throw new Error('备份中请求配置无效')
    if (!request.auth || !['none', 'bearer', 'basic', 'apiKey'].includes(request.auth.kind) || !['header', 'query'].includes(request.auth.location) || !['token', 'username', 'password', 'key', 'value'].every(key => typeof request.auth[key] === 'string')) throw new Error('备份中认证配置无效')
  }
  for (const request of data.requests as ApiRequest[]) {
    if (!request.parentRequestId) continue
    const parent = (data.requests as ApiRequest[]).find(item => item.id === request.parentRequestId)
    if (!parent || parent.id === request.id || parent.parentRequestId) throw new Error('用例所属接口不存在或存在循环嵌套')
  }
  if (!data.folders.every((folder: unknown) => typeof folder === 'string') || !validPairs(data.globals) || !data.environments.every((env: any) => env && typeof env.id === 'string' && typeof env.name === 'string' && validPairs(env.variables))) throw new Error('备份中集合或环境配置无效')
  if (data.requests.some((request: ApiRequest) => !data.folders.includes(request.folder)) || new Set(data.environments.map((env: any) => env.id)).size !== data.environments.length || (data.activeEnvironment && !data.environments.some((env: any) => env.id === data.activeEnvironment))) throw new Error('备份中的集合或环境引用无效')
  if (data.environments.some((env: any) => env.overrides !== undefined && !validPairs(env.overrides))) throw new Error('个人覆盖配置无效')
  if (new Set(data.folders).size !== data.folders.length) throw new Error('目录 ID 重复')
  if (data.folderNames && Object.keys(data.folderNames).length) {
    if (typeof data.folderNames !== 'object' || Array.isArray(data.folderNames) || data.folders.some((id: string) => typeof data.folderNames[id] !== 'string' || !data.folderNames[id].trim())) throw new Error('目录名称配置无效')
    if (data.folderParents && (typeof data.folderParents !== 'object' || Array.isArray(data.folderParents))) throw new Error('目录层级配置无效')
    for (const id of data.folders) {
      const seen = new Set<string>(); let parent = id
      while (parent) {
        if (!data.folders.includes(parent) || seen.has(parent)) throw new Error('目录存在循环或无效父目录')
        seen.add(parent); parent = data.folderParents?.[parent] ?? ''
      }
    }
  }
  return normalizeWorkspace(data)
}
