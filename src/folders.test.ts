import { describe, expect, it } from 'vitest'
import { descendants, folderPath, folderRows, normalizeWorkspace } from './folders'
import { emptyWorkspace, newRequest } from './types'
import { parseBackup } from './importers'

describe('project folder migration', () => {
  it('preserves legacy shell text but disables execution on load', () => {
    const workspace = emptyWorkspace()
    workspace.requests.push({ ...newRequest(), preScript: 'pwd', preScriptKind: 'shell', scriptsEnabled: true })
    const migrated = normalizeWorkspace(workspace)
    expect(migrated.requests[0]?.preScript).toBe('pwd')
    expect(migrated.requests[0]?.preScriptKind).toBe('shell')
    expect(migrated.requests[0]?.scriptsEnabled).toBe(false)
  })
  it('migrates legacy folder references deterministically without changing request IDs or secrets', () => {
    const original = { ...emptyWorkspace(), folders: ['旧目录'], folderNames: undefined, requests: [{ ...newRequest('旧目录'), id: 'saved', preScript: undefined, postScript: undefined, scriptsEnabled: undefined }] }
    const migrated = normalizeWorkspace(JSON.parse(JSON.stringify(original)))
    expect(migrated.requests[0]?.id).toBe('saved')
    expect(migrated.requests[0]?.folder).toBe('legacy-folder-0')
    expect(migrated.requests[0]?.preScript).toBe('')
    expect(normalizeWorkspace(migrated)).toEqual(migrated)
    expect(original.folders).toEqual(['旧目录'])
  })
  it('preserves identity on rename and calculates nested paths and collapse', () => {
    const workspace = { ...emptyWorkspace(), folders: ['a', 'b', 'c'], folderNames: { a: '账户', b: '登录', c: '业务' }, folderParents: { b: 'a' } }
    expect(folderRows(workspace)).toEqual([{ id: 'a', depth: 0 }, { id: 'b', depth: 1 }, { id: 'c', depth: 0 }])
    expect(folderRows(workspace, ['a']).map(row => row.id)).toEqual(['a', 'c'])
    workspace.folderNames.a = '认证'
    expect(folderPath(workspace, 'b')).toBe('认证 / 登录')
    expect(descendants(workspace, 'a')).toEqual(['a', 'b'])
  })
  it('rejects cyclic backups and disables imported executable scripts', () => {
    const workspace = emptyWorkspace()
    workspace.requests.push({ ...newRequest(), preScript: 'throw new Error()', scriptsEnabled: true })
    const imported = parseBackup(JSON.stringify(workspace))
    expect(imported.requests[0]?.scriptsEnabled).toBe(false)
    expect(imported.requests[0]?.preScript).toBe('throw new Error()')
    workspace.folderParents = { 'default-folder': 'default-folder' }
    expect(() => parseBackup(JSON.stringify(workspace))).toThrow('循环')
  })
})
