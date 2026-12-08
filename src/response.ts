import type { ActualRequest, ResponseData } from './types'

export function cookies(headers: [string, string][]) {
  return headers.filter(([name]) => name.toLowerCase() === 'set-cookie').map(([, raw]) => {
    const [pair = '', ...parts] = raw.split(';')
    const separator = pair.indexOf('=')
    const attributes = Object.fromEntries(parts.map(part => {
      const split = part.indexOf('=')
      return split < 0 ? [part.trim().toLowerCase(), 'true'] : [part.slice(0, split).trim().toLowerCase(), part.slice(split + 1).trim()]
    }))
    return { name: separator < 0 ? pair : pair.slice(0, separator), value: separator < 0 ? '' : pair.slice(separator + 1), attributes, raw }
  })
}

export function validateResponse(response: ResponseData, expected: number) {
  return response.status === expected && !(response.scripts ?? []).some(report => report.error || report.assertions.some(assertion => !assertion.passed))
}

export function requestCode(request: ActualRequest, language: string): string {
  if (request.bodyUnavailable) return '流式上传或超出预览上限的正文未保留，无法生成完整请求代码。请使用请求编辑区的 cURL 导出。'
  const headers = request.headers.filter(([name]) => !['content-length', 'host', 'transfer-encoding'].includes(name.toLowerCase()))
  const quote = (value: string) => `'${value.replaceAll("'", "'\"'\"'")}'`
  if (language === 'Shell') {
    if (request.method === 'HEAD' && request.body !== null) return '携带正文的 HEAD 无法通过此 cURL 模板重放，请查看 HTTP 请求。'
    if ([request.url, request.body ?? '', ...headers.flat()].some(value => value.includes('\0'))) return '请求包含 NUL 字符，无法安全生成 Shell 参数。'
    const flags = ['curl']
    if (/[\[\]{}]/.test(request.url)) flags.push('--globoff')
    if (request.redirects) flags.push('--location')
    flags.push(request.method === 'HEAD' ? '--head' : `--request ${quote(request.method)}`, quote(request.url))
    const args = [flags.join(' ')]
    for (const [name, value] of headers) args.push(`--header ${quote(value ? `${name}: ${value}` : `${name};`)}`)
    if (request.body !== null) {
      if (!headers.some(([name]) => name.toLowerCase() === 'content-type')) args.push("--header 'Content-Type:'")
      args.push(`--data-raw ${quote(request.body)}`)
    }
    return args.join(' \\\n  ')
  }
  if (language === 'JavaScript') {
    if (['GET', 'HEAD'].includes(request.method) && request.body !== null) return 'Fetch 不支持 GET / HEAD 请求体，请使用 Shell 或 HTTP。'
    return `const response = await fetch(${JSON.stringify(request.url)}, {\n  method: ${JSON.stringify(request.method)},\n  headers: ${JSON.stringify(headers, null, 2)},\n  redirect: ${JSON.stringify(request.redirects ? 'follow' : 'manual')},\n  signal: AbortSignal.timeout(${request.timeout * 1000})${request.body !== null ? `,\n  body: ${JSON.stringify(request.body)}` : ''}\n});\nconsole.log(response.status, await response.text());`
  }
  if (language === 'Python') {
    const data = JSON.stringify({ method: request.method, url: request.url, headers, body: request.body, timeout: request.timeout, redirects: request.redirects })
    return `import json\nimport urllib3\nfrom urllib3._collections import HTTPHeaderDict\n\nconfig = json.loads(${JSON.stringify(data)})\nheaders = HTTPHeaderDict()\nfor name, value in config['headers']:\n    headers.add(name, value)\nresponse = urllib3.PoolManager().request(\n    config['method'], config['url'], headers=headers,\n    body=config['body'].encode('utf-8') if config['body'] is not None else None,\n    timeout=config['timeout'], redirect=config['redirects'], retries=urllib3.Retry(total=10, connect=0, read=0, status=0, other=0, redirect=10, raise_on_redirect=False)\n)\nprint(response.status, response.data.decode('utf-8', errors='replace'))`
  }
  const url = new URL(request.url)
  return `${request.method} ${url.pathname}${url.search} HTTP/1.1\nHost: ${url.host}\n${headers.map(([name, value]) => `${name}: ${value}`).join('\n')}\n\n${request.body ?? ''}`
}
