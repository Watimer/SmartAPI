import { describe, expect, it } from 'vitest'
import { formatJson, highlightJson, FORMAT_LIMIT } from './payload'

describe('lossless JSON formatting', () => {
  it('indents nested objects and arrays with four spaces per level', () => {
    expect(formatJson('{"items":[1,{"ok":true}],"empty":{}}', 'pretty')).toBe('{\n    "items": [\n        1,\n        {\n            "ok": true\n        }\n    ],\n    "empty": {}\n}')
  })
  it('preserves large numbers, duplicate keys, escapes and variable placeholders', () => {
    const source = '{"id":90071992547409931234,"id":1e+30,"text":"line\\n\\\"quote\\\"","token":"{{token}}"}'
    expect(formatJson(formatJson(source, 'pretty'), 'compact')).toBe(source)
  })
  it('supports scalar values without altering whitespace inside strings', () => {
    expect(formatJson(' "hello  world" ', 'compact')).toBe('"hello  world"')
    expect(formatJson(' true ', 'pretty')).toBe('true')
  })
  it('rejects invalid, oversized and overly nested input', () => {
    for (const source of ['', '{"a":}', '{"id":{{id}}}', ' '.repeat(FORMAT_LIMIT) + '{}']) expect(() => formatJson(source, 'pretty')).toThrow()
    expect(() => formatJson('['.repeat(101) + '0' + ']'.repeat(101), 'pretty')).toThrow()
  })
  it('keeps all source text during highlighting and bounds token count', () => {
    const source = '{"html":"<script>alert(1)</script>","ok":true,"id":42}'
    expect(highlightJson(source).map(token => token.value).join('')).toBe(source)
    expect(highlightJson('["a",'.repeat(7000)).length).toBe(1)
  })
  it('falls back losslessly for dense JSON and preserves token kinds for small payloads', () => {
    const dense = JSON.stringify(Array.from({ length: 10000 }, (_, index) => index))
    expect(highlightJson(dense)).toEqual([{ value: dense, kind: 'plain' }])
    const tokens = highlightJson('{"名称": "订单", "ok": true, "count": -1.2e+3}')
    expect(tokens.filter(token => token.kind === 'key').map(token => token.value.trim())).toEqual(['"名称"', '"ok"', '"count"'])
    expect(tokens.find(token => token.kind === 'literal')?.value).toBe('true')
    expect(tokens.find(token => token.kind === 'number')?.value).toBe('-1.2e+3')
  })
})
