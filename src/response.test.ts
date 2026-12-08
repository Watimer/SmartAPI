import { describe, expect, it } from 'vitest'
import { cookies, requestCode, validateResponse } from './response'
import type { ActualRequest, ResponseData } from './types'
import { createServer } from 'node:http'
import { spawn } from 'node:child_process'
describe('response details', () => {
  it('executes generated curl against a real local server without evaluating body text', async () => {
    let received = ''
    const server = createServer((request, response) => {
      request.on('data', chunk => { received += chunk.toString() })
      request.on('end', () => { response.end('OK') })
    })
    await new Promise<void>(resolve => server.listen(0, '127.0.0.1', resolve))
    try {
      const address = server.address() as { port: number }
      const body = "O'Reilly $(pwd) `pwd`"
      const request: ActualRequest = { method: 'POST', url: `http://127.0.0.1:${address.port}/echo`, finalUrl: '', headers: [], body, bodyUnavailable: false, timeout: 2, redirects: false }
      const result = await new Promise<number | null>((resolve, reject) => {
        const child = spawn('/bin/sh', ['-c', requestCode(request, 'Shell')], { stdio: 'ignore' })
        child.on('error', reject)
        child.on('close', resolve)
      })
      expect(result).toBe(0)
      expect(received).toBe(body)
    } finally { await new Promise<void>(resolve => server.close(() => resolve())) }
  })
  it('keeps cookie duplicates, equals signs and expiry commas', () => {
    const rows = cookies([['Set-Cookie', 'session=a=b; Expires=Wed, 09 Jun 2027 10:18:14 GMT; HttpOnly; Secure'], ['set-cookie', 'session=other; Path=/api']])
    expect(rows).toHaveLength(2)
    expect(rows[0]?.value).toBe('a=b')
    expect(rows[0]?.attributes.expires).toBe('Wed, 09 Jun 2027 10:18:14 GMT')
    expect(rows[0]?.attributes.httponly).toBe('true')
  })
  it('checks status and script failures together', () => {
    const response = { status: 200, scripts: [{ error: null, assertions: [{ passed: false }] }] } as ResponseData
    expect(validateResponse(response, 200)).toBe(false)
    response.scripts = []
    expect(validateResponse(response, 201)).toBe(false)
    expect(validateResponse(response, 200)).toBe(true)
  })
  it('quotes shell literals and refuses incomplete request bodies', () => {
    const request: ActualRequest = { method: 'POST', url: 'https://example.com', finalUrl: 'https://example.com', headers: [], body: "a'b $(pwd)", bodyUnavailable: false, timeout: 30, redirects: false }
    expect(requestCode(request, 'Shell')).toContain(`'a'"'"'b $(pwd)'`)
    expect(requestCode(request, 'Shell').startsWith("curl --request 'POST' 'https://example.com'")).toBe(true)
    expect(requestCode(request, 'Shell')).not.toMatch(/#!|set -eu|--max-time|--max-redirs|--globoff/)
    expect(requestCode({ ...request, bodyUnavailable: true }, 'Shell')).toContain('无法生成完整请求代码')
  })
})
