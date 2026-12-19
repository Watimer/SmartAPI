import { describe, expect, it } from 'vitest'
import { appendScript, formatScript, scriptSteps, setScriptSteps, validateScriptLibrary } from './scriptSteps'
import { emptyWorkspace, newRequest } from './types'
import { parseBackup } from './importers'

describe('script lists', () => {
  it('round trips action configurations while disabling imported workflows', () => {
    const request = newRequest(), query = newRequest()
    request.scriptsEnabled = true
    appendScript(request, 'preScripts', 'wait')
    appendScript(request, 'postScripts', 'call').action!.targetId = query.id
    const poll = appendScript(request, 'postScripts', 'poll')
    poll.action!.targetId = query.id
    const backup = () => JSON.stringify({ ...emptyWorkspace(), requests: [request, query] })
    expect(parseBackup(backup()).requests[0]).toEqual({ ...request, scriptsEnabled: false })
    poll.action!.poll!.intervalMs = -1
    expect(() => parseBackup(backup())).toThrow('脚本列表')
    delete poll.action
    expect(() => parseBackup(backup())).toThrow('脚本列表')
  })
  it('presents legacy scripts without editing and does not revive deleted scripts', () => {
    const request = newRequest()
    request.preScript = 'console.log(1)'
    expect(scriptSteps(request, 'preScripts')[0]?.source).toBe(request.preScript)
    expect(request.preScripts).toBeUndefined()
    setScriptSteps(request, 'preScripts', [])
    expect(request.preScript).toBe('')
    expect(scriptSteps(request, 'preScripts')).toEqual([])
  })
  it('keeps legacy shell disabled and preserves lists on backup restore with execution off', () => {
    const request = newRequest()
    request.preScript = 'pwd'; request.preScriptKind = 'shell'
    expect(scriptSteps(request, 'preScripts')[0]?.enabled).toBe(false)
    request.preScripts = [{ id: 'one', name: 'first', source: 'console.log(1)', enabled: true, kind: 'javascript' }]
    request.scriptsEnabled = true
    const workspace = { ...emptyWorkspace(), requests: [request] }
    const restored = parseBackup(JSON.stringify(workspace))
    expect(restored.requests[0]?.preScripts).toEqual(request.preScripts)
    expect(restored.requests[0]?.scriptsEnabled).toBe(false)
    expect(() => parseBackup(JSON.stringify({ ...workspace, requests: [{ ...request, preScripts: [{}] }] }))).toThrow('脚本列表')
  })
})

describe('project script library', () => {
  const entry = { id: 'template', name: '记录时间', source: 'console.log(Date.now())' }

  it('appends independent copies to either phase without changing the execution switch', () => {
    const request = newRequest()
    request.preScript = 'console.log(1)'
    const pre = appendScript(request, 'preScripts', entry)
    const post = appendScript(request, 'postScripts', entry)
    expect(request.preScripts?.map(step => step.source)).toEqual(['console.log(1)', entry.source])
    expect(request.postScripts).toEqual([{ ...entry, id: post.id, enabled: true, kind: 'javascript' }])
    expect(new Set([entry.id, pre.id, post.id]).size).toBe(3)
    pre.source = 'edited'
    expect(post.source).toBe(entry.source)
    expect(request.scriptsEnabled).toBe(false)
  })

  it('enforces the per-phase limit', () => {
    const request = newRequest()
    for (let index = 0; index < 20; index++) appendScript(request, 'preScripts', entry)
    expect(() => appendScript(request, 'preScripts', entry)).toThrow('20')
    expect(request.preScripts).toHaveLength(20)
    expect(appendScript(request, 'postScripts', entry).name).toBe(entry.name)
  })

  it('preserves the library on restore and handles old backups', () => {
    const workspace = emptyWorkspace()
    expect(parseBackup(JSON.stringify({ ...workspace, scriptLibrary: undefined })).scriptLibrary).toEqual([])
    const backup = JSON.stringify({ ...workspace, scriptLibrary: [entry] })
    expect(parseBackup(backup).scriptLibrary).toEqual([entry])
    for (const invalid of [null, {}, [null], [entry, entry], [{ ...entry, source: 1 }]]) {
      expect(() => parseBackup(JSON.stringify({ ...workspace, scriptLibrary: invalid }))).toThrow('脚本库')
    }
  })

  it('rejects blank, conflicting or oversized entries', () => {
    for (const changes of [{ name: ' ' }, { name: 'a'.repeat(81) }, { source: ' ' }, { source: '字'.repeat(22000) }]) {
      expect(() => validateScriptLibrary([{ ...entry, ...changes }])).toThrow()
    }
    expect(() => validateScriptLibrary([entry, { ...entry, id: 'another' }])).toThrow('同名')
  })
})

describe('JavaScript formatting', () => {
  it('uses four spaces without executing code', async () => {
    const formatted = await formatScript("if(true){throw new Error('not executed')}")
    expect(formatted).toContain("\n    throw new Error('not executed');\n")
  })
  it('rejects invalid and oversized scripts', async () => {
    await expect(formatScript('const = ;')).rejects.toThrow()
    await expect(formatScript(' '.repeat(65537))).rejects.toThrow('64 KiB')
  })
})
