import type { Pair } from './types'

export function parseParameters(source: string): Pair[] {
  const values: unknown = JSON.parse(source)
  if (!Array.isArray(values) || values.some(value => !value || typeof value.key !== 'string' || typeof value.value !== 'string' || typeof value.enabled !== 'boolean' || (value.name !== undefined && typeof value.name !== 'string') || (value.defaultValue !== undefined && typeof value.defaultValue !== 'string') || (value.description !== undefined && typeof value.description !== 'string') || (value.secret !== undefined && typeof value.secret !== 'boolean') || (value.file !== undefined && typeof value.file !== 'boolean'))) throw new Error('参数须为数组，每项包含 key、value 字符串和 enabled 布尔值；name、defaultValue、description、secret、file 为可选字段')
  return values
}
