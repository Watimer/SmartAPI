import type { ApiRequest, ScriptStep } from './types'

export type ScriptPhase = 'preScripts' | 'postScripts'
export function scriptSteps(request: ApiRequest, phase: ScriptPhase): ScriptStep[] {
  if (request[phase]) return request[phase]
  const source = phase === 'preScripts' ? request.preScript : request.postScript
  const kind = (phase === 'preScripts' ? request.preScriptKind : request.postScriptKind) ?? 'javascript'
  return source ? [{ id: `legacy-${phase}`, name: '原有脚本', source, enabled: kind === 'javascript', kind }] : []
}

export function setScriptSteps(request: ApiRequest, phase: ScriptPhase, steps: ScriptStep[]) {
  request[phase] = steps
  if (phase === 'preScripts') { request.preScript = ''; request.preScriptKind = 'javascript' }
  else { request.postScript = ''; request.postScriptKind = 'javascript' }
}

export async function formatScript(source: string): Promise<string> {
  if (new TextEncoder().encode(source).length > 64 * 1024) throw new Error('脚本超过 64 KiB，请缩小后再格式化。')
  const [{ format }, babel, estree] = await Promise.all([
    import('prettier/standalone'), import('prettier/plugins/babel'), import('prettier/plugins/estree'),
  ])
  return format(source, { parser: 'babel', plugins: [babel, estree], tabWidth: 4, useTabs: false, singleQuote: true })
}
