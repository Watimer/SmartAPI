import type { ActionKind, ApiRequest, LibraryScript, ScriptStep } from './types'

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

export const actionNames = { call: '接口调用', poll: '接口轮询', wait: '等待' }
export const operators = { eq: '等于', ne: '不等于', contains: '包含', notContains: '不包含', gt: '大于', lt: '小于', exists: '存在' }

function createAction(kind: ActionKind): ScriptStep {
  const condition = (value: string) => ({ path: '$.data.status', operator: 'eq', value })
  const step: ScriptStep = {
    id: crypto.randomUUID(), name: actionNames[kind], kind, enabled: true, source: '',
    action: { targetId: '', delayMs: kind === 'wait' ? 1000 : 0 },
  }
  if (kind === 'poll') {
    step.action!.poll = {
      intervalMs: 2000, timeout: 10, totalTimeout: 180, retries: 3,
      matchTask: true, taskVariable: 'taskCode', taskPath: '$.data.taskCode',
      mode: 'rules', success: condition('SUCCESS'), failure: condition('FAILED'), pending: condition('RUNNING'), messagePath: '$.data.message',
    }
    step.source = `const status = pm.response.json()?.data?.status;
if (status === 'SUCCESS') api.poll.success('任务执行成功');
else if (status === 'RUNNING') api.poll.retry('任务执行中');
else api.poll.fail('任务失败或状态未知：' + status);`
  }
  return step
}

export function validStep(step: ScriptStep): boolean {
  if (!step || typeof step.id !== 'string' || typeof step.name !== 'string' || typeof step.source !== 'string' || typeof step.enabled !== 'boolean') return false
  if (step.kind === 'javascript' || step.kind === 'shell') return step.action === undefined
  const action = step.action
  const validNumber = (value: number) => Number.isSafeInteger(value) && value >= 0
  if (!Object.hasOwn(actionNames, step.kind) || !action || typeof action.targetId !== 'string' || !validNumber(action.delayMs)) return false
  const poll = action.poll
  if (step.kind !== 'poll') return poll === undefined
  return !!poll && [poll.intervalMs, poll.timeout, poll.totalTimeout, poll.retries].every(validNumber)
    && typeof poll.matchTask === 'boolean' && [poll.taskVariable, poll.taskPath, poll.messagePath].every(item => typeof item === 'string')
    && ['rules', 'javascript'].includes(poll.mode) && [poll.success, poll.failure, poll.pending].every(rule =>
      rule && typeof rule.path === 'string' && typeof rule.value === 'string' && typeof rule.operator === 'string' && Object.hasOwn(operators, rule.operator))
}

export function appendScript(request: ApiRequest, phase: ScriptPhase, template?: LibraryScript | ActionKind): ScriptStep {
  const steps = scriptSteps(request, phase)
  if (steps.length >= 20) throw new Error('每阶段最多支持 20 个脚本')
  const step: ScriptStep = typeof template === 'string' ? createAction(template) : {
    id: crypto.randomUUID(), name: template?.name ?? `脚本 ${steps.length + 1}`,
    source: template?.source ?? '', enabled: true, kind: 'javascript',
  }
  setScriptSteps(request, phase, [...steps, step])
  return step
}

export function validateScriptLibrary(entries: unknown): asserts entries is LibraryScript[] {
  if (!Array.isArray(entries)) throw new Error('脚本库格式无效')
  const ids = new Set<string>(), names = new Set<string>()
  for (const entry of entries) {
    if (typeof entry?.id !== 'string' || !entry.id.trim() || ids.has(entry.id)) throw new Error('脚本库 ID 无效或重复')
    if (typeof entry.name !== 'string' || !entry.name.trim() || entry.name.length > 80) throw new Error('脚本库名称须为 1 至 80 个字符')
    if (names.has(entry.name.trim())) throw new Error('脚本库中已有同名脚本，请修改名称')
    if (typeof entry.source !== 'string' || !entry.source.trim()) throw new Error('脚本库中的脚本内容不能为空')
    if (new TextEncoder().encode(entry.source).length > 64 * 1024) throw new Error('脚本库中的单个脚本不能超过 64 KiB')
    ids.add(entry.id)
    names.add(entry.name.trim())
  }
}

export async function formatScript(source: string): Promise<string> {
  if (new TextEncoder().encode(source).length > 64 * 1024) throw new Error('脚本超过 64 KiB，请缩小后再格式化。')
  const [{ format }, babel, estree] = await Promise.all([
    import('prettier/standalone'), import('prettier/plugins/babel'), import('prettier/plugins/estree'),
  ])
  return format(source, { parser: 'babel', plugins: [babel, estree], tabWidth: 4, useTabs: false, singleQuote: true })
}
