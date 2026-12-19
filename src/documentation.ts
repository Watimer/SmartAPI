import { folderPath } from './folders'
import type { ApiRequest, Pair, Workspace } from './types'

export type DocumentationFormat = 'html' | 'markdown'

const sensitiveParts = ['authorization', 'cookie', 'password', 'secret', 'token', 'apikey', 'accesskey']
const sensitiveKey = (key: string) => sensitiveParts.some(part => key.toLowerCase().replace(/[-_]/g, '').includes(part))
const mask = '[已隐藏]'

function escapeHtml(value: string): string {
  return value.replace(/[&<>"']/g, char => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' })[char]!)
}

function escapeMarkdown(value: string): string {
  return value.replace(/[|\\`]/g, char => `\\${char}`).replace(/\r?\n/g, '<br>')
}

function markdownCodeFence(value: string, language = ''): string {
  const runs = value.match(/`+/g) ?? []
  const longest = runs.reduce((length, run) => Math.max(length, run.length), 0)
  const fence = '`'.repeat(Math.max(3, longest + 1))
  return `${fence}${language}\n${value}\n${fence}`
}

function redactJson(value: unknown): unknown {
  if (Array.isArray(value)) return value.map(redactJson)
  if (value && typeof value === 'object') return Object.fromEntries(Object.entries(value).map(([key, item]) => [key, sensitiveKey(key) ? mask : redactJson(item)]))
  return value
}

function redactBody(source: string): string {
  if (!source.trim()) return ''
  try { return JSON.stringify(redactJson(JSON.parse(source)), null, 2) }
  catch {
    return source.replace(/(token|password|secret|api[-_]?key|authorization)(\s*[:=]\s*)(["']?)[^\s,"'}]+/gi, `$1$2$3${mask}`)
  }
}

function pairRows(pairs: Pair[], location: string) {
  return pairs.filter(pair => pair.key || pair.name || pair.description).map(pair => ({
    location,
    key: pair.key,
    name: pair.name ?? '',
    defaultValue: pair.defaultValue ?? '',
    description: pair.description ?? '',
    value: pair.secret || sensitiveKey(pair.key) ? mask : pair.value,
  }))
}

function parameters(request: ApiRequest) {
  return [
    ...pairRows(request.query, 'Query'),
    ...pairRows(request.headers, 'Header'),
    ...pairRows(request.form, request.bodyKind === 'multipart' ? 'Multipart' : 'Form'),
  ]
}

function authLabel(request: ApiRequest): string {
  if (request.auth.kind === 'none') return '无认证'
  if (request.auth.kind === 'bearer') return 'Bearer Token（值已隐藏）'
  if (request.auth.kind === 'basic') return 'Basic Auth（凭证已隐藏）'
  if (request.auth.kind === 'apiKey') return `API Key · ${request.auth.location === 'query' ? 'Query' : 'Header'}（值已隐藏）`
  return '自定义认证'
}

function requestMarkdown(request: ApiRequest): string {
  const rows = parameters(request)
  const body = redactBody(request.body)
  const lines = [`### ${escapeMarkdown(request.name || '未命名请求')}`, '', `\`${request.method} ${escapeMarkdown(request.url)}\``, '']
  if (request.description.trim()) lines.push(escapeMarkdown(request.description.trim()), '')
  lines.push(`**认证**：${escapeMarkdown(authLabel(request))}`, '')
  if (rows.length) {
    lines.push('| 位置 | Key | 中文名称 | 默认值 | 备注 |', '| --- | --- | --- | --- | --- |')
    rows.forEach(row => lines.push(`| ${row.location} | ${escapeMarkdown(row.key)} | ${escapeMarkdown(row.name)} | ${escapeMarkdown(row.defaultValue || row.value)} | ${escapeMarkdown(row.description)} |`))
    lines.push('')
  }
  if (body) lines.push(`#### 请求体（${request.bodyKind}）`, '', markdownCodeFence(body, request.bodyKind === 'json' ? 'json' : ''), '')
  return lines.join('\n')
}

function requestHtml(request: ApiRequest): string {
  const rows = parameters(request)
  const body = redactBody(request.body)
  const parametersHtml = rows.length ? `<h4>参数</h4><table><thead><tr><th>位置</th><th>Key</th><th>中文名称</th><th>默认值</th><th>备注</th></tr></thead><tbody>${rows.map(row => `<tr><td>${escapeHtml(row.location)}</td><td><code>${escapeHtml(row.key)}</code></td><td>${escapeHtml(row.name)}</td><td><code>${escapeHtml(row.defaultValue || row.value)}</code></td><td>${escapeHtml(row.description)}</td></tr>`).join('')}</tbody></table>` : ''
  const bodyHtml = body ? `<h4>请求体 <small>${escapeHtml(request.bodyKind)}</small></h4><pre>${escapeHtml(body)}</pre>` : ''
  return `<article><h3>${escapeHtml(request.name || '未命名请求')}</h3><p class="endpoint"><strong>${escapeHtml(request.method)}</strong> <code>${escapeHtml(request.url)}</code></p>${request.description.trim() ? `<p>${escapeHtml(request.description.trim())}</p>` : ''}<p><strong>认证</strong> ${escapeHtml(authLabel(request))}</p>${parametersHtml}${bodyHtml}</article>`
}

export function generateDocumentation(workspace: Workspace, projectName: string, format: DocumentationFormat): string {
  const title = projectName.trim() || 'SmartAPI 接口文档'
  const requests = workspace.requests.filter(request => !request.parentRequestId || !workspace.requests.some(parent => parent.id === request.parentRequestId))
  const groups = new Map<string, ApiRequest[]>()
  for (const request of requests) {
    const folder = folderPath(workspace, request.folder) || '未分类'
    groups.set(folder, [...groups.get(folder) ?? [], request])
  }
  if (format === 'markdown') {
    const sections = [`# ${escapeMarkdown(title)} API 文档`, '', `> 由 SmartAPI 生成 · 共 ${requests.length} 个接口`, '']
    for (const [folder, items] of groups) sections.push(`## ${escapeMarkdown(folder)}`, '', ...items.map(requestMarkdown))
    return `${sections.join('\n').trim()}\n`
  }
  const sections = [...groups].map(([folder, items]) => `<section><h2>${escapeHtml(folder)}</h2>${items.map(requestHtml).join('')}</section>`).join('')
  return `<!doctype html><html lang="zh-CN"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>${escapeHtml(title)} API 文档</title><style>:root{color-scheme:light;--ink:#1d1d1f;--muted:#6e6e73;--line:#d2d2d7;--bg:#f5f5f7;--card:#fff;--accent:#0062ce}*{box-sizing:border-box}body{margin:0;background:var(--bg);color:var(--ink);font:15px/1.7 -apple-system,BlinkMacSystemFont,"SF Pro Text","PingFang SC",sans-serif}main{max-width:1040px;margin:0 auto;padding:48px 24px 72px}h1{font-size:34px;letter-spacing:-.04em;margin:0 0 8px}h2{font-size:22px;margin:40px 0 16px}h3{font-size:18px;margin:0 0 8px}h4{font-size:14px;margin:20px 0 8px;color:var(--muted)}p{margin:8px 0;color:var(--muted)}section>article{background:var(--card);border:1px solid var(--line);border-radius:14px;padding:22px 24px;margin:14px 0;box-shadow:0 2px 8px #00000008}.endpoint{font-family:ui-monospace,SFMono-Regular,Menlo,monospace;color:var(--ink)}.endpoint strong{color:var(--accent);margin-right:12px}code,pre{font-family:ui-monospace,SFMono-Regular,Menlo,monospace}table{width:100%;border-collapse:collapse;font-size:13px}th,td{text-align:left;padding:9px 10px;border-bottom:1px solid var(--line);vertical-align:top}th{color:var(--muted);font-weight:500}pre{padding:14px;background:var(--bg);border-radius:8px;overflow:auto;white-space:pre-wrap}</style></head><body><main><h1>${escapeHtml(title)} API 文档</h1><p>由 SmartAPI 生成 · 共 ${requests.length} 个接口</p>${sections}</main></body></html>`
}
