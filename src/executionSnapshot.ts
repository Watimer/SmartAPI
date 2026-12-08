import type { Workspace } from './types'

export function executionSnapshot(workspace: Workspace): Workspace {
  return JSON.parse(JSON.stringify({
    version: workspace.version,
    folders: [],
    requests: [],
    globals: workspace.globals,
    environments: workspace.environments.filter(environment => environment.id === workspace.activeEnvironment),
    activeEnvironment: workspace.activeEnvironment,
    defaultTimeout: workspace.defaultTimeout,
    defaultRedirects: workspace.defaultRedirects,
  }))
}
