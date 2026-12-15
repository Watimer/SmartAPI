import { afterEach, describe, expect, it, vi } from 'vitest'
import { rememberProject, startupProject, rememberRequest, startupRequest } from './projectPreference'
import { newRequest } from './types'

afterEach(() => vi.unstubAllGlobals())

describe('last opened project', () => {
  const projects = [{ id: 'default', name: '默认项目' }, { id: 'hospital', name: '九院' }]
  it('restores the last selection across reads and renames', () => {
    const values = new Map<string, string>()
    vi.stubGlobal('localStorage', { getItem: (key: string) => values.get(key) ?? null, setItem: (key: string, value: string) => values.set(key, value) })
    expect(startupProject(projects)).toBe('default')
    rememberProject('hospital')
    expect(startupProject([{ ...projects[1]!, name: '重命名' }, projects[0]!])).toBe('hospital')
    rememberProject('default')
    expect(startupProject(projects)).toBe('default')
  })
  it('falls back when the remembered project was deleted', () => {
    vi.stubGlobal('localStorage', { getItem: () => 'deleted' })
    expect(startupProject(projects)).toBe('default')
    expect(startupProject([projects[1]!])).toBe('hospital')
  })
  it('keeps startup and switching usable when storage is unavailable', () => {
    vi.stubGlobal('localStorage', { getItem: () => { throw new Error('blocked') }, setItem: () => { throw new Error('blocked') } })
    expect(startupProject(projects)).toBe('default')
    expect(() => rememberProject('hospital')).not.toThrow()
  })
})

describe('last selected request', () => {
  it('restores saved definitions by project without persisting request contents', () => {
    const values = new Map<string, string>()
    vi.stubGlobal('localStorage', { getItem: (key: string) => values.get(key) ?? null, setItem: (key: string, value: string) => values.set(key, value) })
    const first = { ...newRequest(), id: 'first', name: 'saved request' }
    const second = { ...newRequest(), id: 'second' }
    rememberRequest('one', first.id)
    rememberRequest('two', second.id)
    expect(startupRequest('one', [first, second])).toEqual(first)
    expect(startupRequest('two', [first, second])).toEqual(second)
    expect(startupRequest('one', [second])).toBeUndefined()
    expect([...values.values()]).toEqual(['first', 'second'])
    rememberRequest('one', '')
    expect(startupRequest('one', [first])).toBeUndefined()
  })
  it('ignores unavailable storage', () => {
    vi.stubGlobal('localStorage', { getItem: () => { throw new Error('blocked') }, setItem: () => { throw new Error('blocked') } })
    expect(() => rememberRequest('one', 'first')).not.toThrow()
    expect(startupRequest('one', [])).toBeUndefined()
  })
})
