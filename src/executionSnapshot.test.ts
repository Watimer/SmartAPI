import { describe, expect, it } from 'vitest'
import { executionSnapshot } from './executionSnapshot'
import { emptyWorkspace, newRequest } from './types'

describe('execution snapshot', () => {
  it('excludes project requests and inactive environments while keeping variable layers', () => {
    const workspace = emptyWorkspace()
    workspace.scriptLibrary = [{ id: 'script', name: 'unused', source: 'throw 1' }]
    workspace.globals = [{ key: 'token', value: 'global-demo', enabled: true, secret: true }]
    workspace.environments[0]!.overrides = [{ key: 'token', value: 'personal-demo', enabled: true, secret: true }]
    workspace.environments.push({ id: 'other', name: 'Other', variables: [{ key: 'token', value: 'unused-demo', enabled: true }] })
    workspace.requests = Array.from({ length: 321 }, () => ({ ...newRequest(), body: 'x'.repeat(8192) }))
    const snapshot = executionSnapshot(workspace)
    expect(snapshot.requests).toEqual([])
    expect(snapshot.scriptLibrary).toBeUndefined()
    expect(snapshot.folders).toEqual([])
    expect(snapshot.environments).toEqual([workspace.environments[0]])
    expect(snapshot.globals).toEqual(workspace.globals)
    expect(snapshot.activeEnvironment).toBe('local')
    expect(JSON.stringify(snapshot).length).toBeLessThan(1024)
    snapshot.environments[0]!.variables[0]!.value = 'changed'
    expect(workspace.environments[0]!.variables[0]!.value).toBe('http://localhost:8080')
    expect(workspace.requests).toHaveLength(321)
  })

  it('keeps global variables with no selected environment and isolates the snapshot', () => {
    const workspace = emptyWorkspace()
    workspace.activeEnvironment = ''
    workspace.globals = [{ key: 'scope', value: 'global', enabled: true }]
    const snapshot = executionSnapshot(workspace)
    expect(snapshot.environments).toEqual([])
    workspace.globals[0]!.value = 'edited-after-send'
    expect(snapshot.globals[0]!.value).toBe('global')
  })
})
