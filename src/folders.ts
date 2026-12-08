import type { Workspace } from './types'
import { linkRequestCases } from './requestTree'

export function normalizeWorkspace(workspace: Workspace): Workspace {
  const next: Workspace = structuredClone(workspace)
  if (!next.folderNames || !Object.keys(next.folderNames).length) {
    const ids = new Map(next.folders.map((name, index) => [name, `legacy-folder-${index}`]))
    next.folderNames = Object.fromEntries(next.folders.map(name => [ids.get(name)!, name]))
    next.folderParents = {}
    next.folders = [...ids.values()]
    next.requests.forEach(request => request.folder = ids.get(request.folder) ?? request.folder)
  }
  next.folderParents ??= {}
  linkRequestCases(next.requests)
  next.requests.forEach(request => { request.preScript ??= ''; request.postScript ??= ''; request.scriptsEnabled ??= false })
  next.requests.forEach(request => { if (request.preScriptKind === 'shell' || request.postScriptKind === 'shell') request.scriptsEnabled = false })
  return next
}

export function folderPath(workspace: Workspace, id: string): string {
  const names: string[] = [], seen = new Set<string>()
  while (id && !seen.has(id)) {
    seen.add(id); names.unshift(workspace.folderNames?.[id] ?? id); id = workspace.folderParents?.[id] ?? ''
  }
  return names.join(' / ')
}

export function descendants(workspace: Workspace, id: string): string[] {
  const result = [id]
  for (let index = 0; index < result.length; index++) {
    for (const child of workspace.folders) if (workspace.folderParents?.[child] === result[index] && !result.includes(child)) result.push(child)
  }
  return result
}

export function folderRows(workspace: Workspace, collapsed: string[] = []): { id: string; depth: number }[] {
  const result: { id: string; depth: number }[] = [], seen = new Set<string>()
  const visit = (parent: string, depth: number) => {
    for (const id of workspace.folders) {
      if ((workspace.folderParents?.[id] ?? '') !== parent || seen.has(id)) continue
      seen.add(id); result.push({ id, depth })
      if (!collapsed.includes(id)) visit(id, depth + 1)
    }
  }
  visit('', 0)
  return result
}
