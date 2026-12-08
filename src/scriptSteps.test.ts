import { describe, expect, it } from 'vitest'
import { formatScript, scriptSteps, setScriptSteps } from './scriptSteps'
import { emptyWorkspace, newRequest } from './types'
import { parseBackup } from './importers'

describe('script lists', () => {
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
