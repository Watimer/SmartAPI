import type { ApiRequest } from './types'

export function linkRequestCases(requests: ApiRequest[]): void {
  const source = (request: ApiRequest) => request.description.match(/Apifox 来源：项目 (\d+) \/ 接口 (\d+)(?: \/ 请求用例 (\d+))?/)
  const parents = new Map<string, string>()
  for (const request of requests) {
    const match = source(request)
    if (match && !match[3] && !request.parentRequestId && !parents.has(`${match[1]}:${match[2]}`)) parents.set(`${match[1]}:${match[2]}`, request.id)
  }
  for (const request of requests) {
    const match = source(request)
    if (!request.parentRequestId && match?.[3]) request.parentRequestId = parents.get(`${match[1]}:${match[2]}`)
  }
  const byId = new Map(requests.map(request => [request.id, request]))
  for (const request of requests) {
    const parent = byId.get(request.parentRequestId ?? '')
    if (!parent || parent === request || parent.parentRequestId) delete request.parentRequestId
    else request.folder = parent.folder
  }
}

export function requestGroups(requests: ApiRequest[], search = '') {
  const query = search.trim().toLowerCase()
  const matches = (request: ApiRequest) => `${request.name} ${request.url} ${request.method}`.toLowerCase().includes(query)
  const children = new Map<string, ApiRequest[]>()
  const ids = new Set(requests.map(request => request.id))
  for (const request of requests) {
    if (request.parentRequestId && ids.has(request.parentRequestId)) {
      const items = children.get(request.parentRequestId) ?? []
      items.push(request); children.set(request.parentRequestId, items)
    }
  }
  return requests.filter(request => !request.parentRequestId || !ids.has(request.parentRequestId)).map(request => {
    const cases = children.get(request.id) ?? []
    return { request, cases: matches(request) ? cases : cases.filter(matches), total: cases.length }
  }).filter(group => matches(group.request) || group.cases.length > 0)
}

export function caseLabel(request: ApiRequest, parent: ApiRequest): string {
  const prefix = parent.name + ' · '
  return request.name.startsWith(prefix) ? request.name.slice(prefix.length) : request.name
}
