import { describe, expect, it } from 'vitest'
import { parseParameters } from './parameters'
import { formatJson } from './payload'

describe('parameter formatting', () => {
  it('preserves duplicate keys, disabled rows, file and secret metadata', () => {
    const rows = [{ key: 'tag', value: 'one', enabled: true }, { key: 'tag', value: 'two', enabled: false, secret: true }, { key: 'file', value: '/tmp/a.txt', enabled: true, file: true }]
    expect(parseParameters(formatJson(JSON.stringify(rows), 'pretty'))).toEqual(rows)
  })
  it('preserves string values and rejects malformed or lossy representations', () => {
    const source = '[{"key":"count","value":"9007199254740993123","enabled":true}]'
    expect(parseParameters(source)[0]?.value).toBe('9007199254740993123')
    for (const text of ['{}', '[null]', '[{"key":"a","value":123,"enabled":true}]', '[{"key":"a","value":"b","enabled":"true"}]', '[{"key":"a","value":"b","enabled":true,"secret":1}]']) expect(() => parseParameters(text)).toThrow()
  })
})
