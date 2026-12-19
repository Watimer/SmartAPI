import type { ApiRequest, Workspace } from './types'

export function executionSnapshot(workspace: Workspace, owner?: ApiRequest): Workspace {
  const targets = new Set(owner?.scriptsEnabled ? [...owner.preScripts ?? [], ...owner.postScripts ?? []]
    .filter(step => step.enabled && (step.kind === 'call' || step.kind === 'poll')).map(step => step.action?.targetId) : [])
  const requests = workspace.requests.filter(request => targets.has(request.id)).map(request => ({
    ...request, scriptsEnabled: false, preScripts: [], postScripts: [], preScript: '', postScript: '',
  }))
  return JSON.parse(JSON.stringify({
    version: workspace.version,
    folders: [],
    requests,
    globals: workspace.globals,
    environments: workspace.environments.filter(environment => environment.id === workspace.activeEnvironment),
    activeEnvironment: workspace.activeEnvironment,
    defaultTimeout: workspace.defaultTimeout,
    defaultRedirects: workspace.defaultRedirects,
  }))
}
