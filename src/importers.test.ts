import { describe, expect, it } from 'vitest'
import { importCurl, importOpenApi, importPostmanCollection, parseBackup } from './importers'
import { emptyWorkspace } from './types'

describe('cURL import', () => {
  it('preserves quoted JSON, headers and auth', () => {
    const { requests } = importCurl(`curl 'https://example.com/items' -H 'Content-Type: application/json' -d '{"name":"hello world"}' -u 'user:pa:ss'`)
    expect(requests[0]!.method).toBe('POST')
    expect(requests[0]!.body).toBe('{"name":"hello world"}')
    expect(requests[0]!.auth.password).toBe('pa:ss')
    expect(requests[0]!.redirects).toBe(false)
  })
  it('rejects unsupported flags and shell operations', () => {
    for (const command of ['curl https://example.com --insecure', 'curl https://example.com; touch x', 'curl $(whoami)', 'curl https://a.com https://b.com', "curl https://a.com -d @file"]) expect(() => importCurl(command)).toThrow()
  })
  it('imports multipart without reading the file', () => {
    expect(importCurl('curl https://example.com -F file=@/tmp/file.txt').requests[0]!.form[0]!.file).toBe(true)
  })
  it('does not duplicate content type when data comes before headers', () => {
    const request = importCurl(`curl https://example.com -d '{}' -H 'Content-Type: application/json'`).requests[0]!
    expect(request.headers.filter(header => header.key.toLowerCase() === 'content-type')).toHaveLength(1)
    expect(request.bodyKind).toBe('json')
  })
})

describe('OpenAPI import', () => {
  it('resolves local refs and overrides path parameters', () => {
    const result = importOpenApi(JSON.stringify({ openapi: '3.0.3', servers: [{ url: 'https://example.com' }], components: { schemas: { Input: { type: 'object', properties: { name: { type: 'string', example: 'Ada' } } } } }, paths: { '/users/{id}': { parameters: [{ name: 'q', in: 'query', example: 'old' }], post: { parameters: [{ name: 'q', in: 'query', example: 'new' }], requestBody: { content: { 'application/json': { schema: { $ref: '#/components/schemas/Input' } } } } } } } }))
    expect(result.requests[0]!.url).toBe('https://example.com/users/{{id}}')
    expect(result.requests[0]!.query[0]!.value).toBe('new')
    expect(result.requests[0]!.query[0]!.description).toBe('')
    expect(result.requests[0]!.query[0]!.defaultValue).toBe('')
    expect(JSON.parse(result.requests[0]!.body)).toEqual({ name: 'Ada' })
  })
  it('reads YAML and reports external refs', () => {
    const result = importOpenApi('openapi: 3.1.0\npaths:\n  /ping:\n    get:\n      parameters:\n        - $ref: other.yaml#/param\n')
    expect(result.requests).toHaveLength(1)
    expect(result.requests[0]!.url).toBe('{{baseUrl}}/ping')
    expect(result.warnings.join(' ')).toContain('外部引用')
  })
  it('rejects incompatible specs', () => expect(() => importOpenApi('{"swagger":"2.0"}')).toThrow())
})

describe('Postman collection import', () => {
  it('imports nested requests, variables, auth and scripts', () => {
    const result = importPostmanCollection(JSON.stringify({
      info: { name: 'Demo', schema: 'https://schema.getpostman.com/json/collection/v2.1.0/collection.json' },
      variable: [{ key: 'baseUrl', value: 'https://example.com', type: 'string' }],
      item: [{ name: 'Users', item: [{ name: 'Create', request: { method: 'POST', url: { raw: '{{baseUrl}}/users', query: [{ key: 'active', value: 'true' }] }, header: [{ key: 'Content-Type', value: 'application/json' }], body: { mode: 'raw', raw: '{"name":"Ada"}', options: { raw: { language: 'json' } } }, auth: { type: 'bearer', bearer: [{ key: 'token', value: '{{token}}' }] }, event: [{ listen: 'test', script: { exec: ['pm.test("ok", () => {});'] } }] } }] }],
    }))
    expect(result.requests).toHaveLength(1)
    expect(result.requests[0]!.folder).toBe('Users')
    expect(result.requests[0]!.url).toBe('{{baseUrl}}/users')
    expect(result.requests[0]!.bodyKind).toBe('json')
    expect(result.requests[0]!.auth.token).toBe('{{token}}')
    expect(result.requests[0]!.postScript).toContain('pm.test')
    expect(result.globals?.[0]?.key).toBe('baseUrl')
  })
  it('rejects non-collection JSON', () => expect(() => importPostmanCollection('{"info":{"schema":"https://example.com/openapi"}}')).toThrow())
})

describe('backup', () => {
  it('round trips and rejects invalid nested data', () => {
    expect(parseBackup(JSON.stringify(emptyWorkspace())).version).toBe(1)
    expect(() => parseBackup(JSON.stringify({ ...emptyWorkspace(), requests: [{}] }))).toThrow()
  })
})
