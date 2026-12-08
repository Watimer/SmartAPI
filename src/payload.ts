export const FORMAT_LIMIT = 256 * 1024
export type PayloadMode = 'pretty' | 'compact' | 'raw'
export interface JsonToken { value: string; kind: string }

export function formatJson(source: string, mode: Exclude<PayloadMode, 'raw'>): string {
  if (new TextEncoder().encode(source).length > FORMAT_LIMIT) throw new Error('报文超过 256 KiB，请下载原始内容后处理。')
  if (!source.trim()) throw new Error('请先输入 JSON 报文。')
  try { JSON.parse(source) } catch { throw new Error('JSON 格式无效，请检查引号、逗号和括号；内容未修改。变量需要放在 JSON 字符串中。') }
  const tokens = source.match(/"(?:\\.|[^"\\])*"|-?\d+(?:\.\d+)?(?:[eE][+-]?\d+)?|true|false|null|[{}\[\],:]/g) ?? []
  if (mode === 'compact') return tokens.join('')
  let depth = 0
  let result = ''
  const newline = () => '\n' + '    '.repeat(depth)
  for (let index = 0; index < tokens.length; index++) {
    const token = tokens[index]!
    const next = tokens[index + 1]
    const previous = tokens[index - 1]
    if (token === '{' || token === '[') {
      result += token
      depth++
      if (depth > 100) throw new Error('JSON 嵌套超过 100 层，请在外部编辑器中处理。')
      if (next !== '}' && next !== ']') result += newline()
    } else if (token === '}' || token === ']') {
      depth--
      if (previous !== '{' && previous !== '[') result += newline()
      result += token
    } else if (token === ',') result += ',' + newline()
    else if (token === ':') result += ': '
    else result += token
    if (result.length > 2 * 1024 * 1024) throw new Error('格式化后的报文过大，请使用紧凑模式或原文。')
  }
  return result
}

export function highlightJson(source: string): JsonToken[] {
  if (source.length > FORMAT_LIMIT) return [{ value: source, kind: 'plain' }]
  const fragments = source.matchAll(/"(?:\\.|[^"\\])*"\s*(?=:)|"(?:\\.|[^"\\])*"|-?\d+(?:\.\d+)?(?:[eE][+-]?\d+)?|\b(?:true|false|null)\b|[^"\d\-tfn]+|./g)
  const tokens: JsonToken[] = []
  let offset = 0
  for (const [value] of fragments) {
    if (tokens.length === 6000) return [{ value: source, kind: 'plain' }]
    offset += value.length
    let next = offset
    while (next < source.length && /\s/.test(source[next]!)) next++
    const kind = value.startsWith('"') ? (source[next] === ':' ? 'key' : 'string') : /^-?\d/.test(value) ? 'number' : /^(true|false|null)$/.test(value) ? 'literal' : 'plain'
    tokens.push({ value, kind })
  }
  return tokens
}
