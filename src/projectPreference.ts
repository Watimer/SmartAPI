import type { ApiRequest, Project } from './types'

const key = 'apitool.lastProjectId'

export function startupProject(projects: Project[]): string {
  let saved: string | null = null
  try { saved = localStorage.getItem(key) } catch {}
  return projects.find(project => project.id === saved)?.id
    ?? projects.find(project => project.id === 'default')?.id
    ?? projects[0]?.id ?? 'default'
}

export function rememberProject(id: string) {
  try { localStorage.setItem(key, id) } catch {}
}

export function rememberRequest(projectId: string, requestId: string) {
  try { localStorage.setItem(`apitool.lastRequest.${projectId}`, requestId) } catch {}
}

export function startupRequest(projectId: string, requests: ApiRequest[]): ApiRequest | undefined {
  try {
    const id = localStorage.getItem(`apitool.lastRequest.${projectId}`)
    return requests.find(request => request.id === id)
  } catch { return undefined }
}
