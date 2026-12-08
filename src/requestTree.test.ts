import { describe, expect, it } from 'vitest'
import { caseLabel, linkRequestCases, requestGroups } from './requestTree'
import { emptyWorkspace, newRequest } from './types'
import { parseBackup } from './importers'

describe('interface and case hierarchy', () => {
  it('links migrated cases by source identity rather than matching names', () => {
    const parent = { ...newRequest('folder'), id: 'parent', description: 'Apifox 来源：项目 7792127 / 接口 123' }
    const child = { ...newRequest('old'), id: 'child', description: 'Apifox 来源：项目 7792127 / 接口 123 / 请求用例 456 (DEBUG_CASE)' }
    const unrelated = { ...newRequest(), name: parent.name + ' · similar' }
    const requests = [parent, child, unrelated]
    linkRequestCases(requests)
    expect(requests[1]?.parentRequestId).toBe('parent')
    expect(requests[1]?.folder).toBe('folder')
    expect(requests[2]?.parentRequestId).toBeUndefined()
    linkRequestCases(requests)
    expect(requestGroups(requests)).toHaveLength(2)
  })
  it('keeps a matching case with its parent during search and group pagination', () => {
    const parent = { ...newRequest(), id: 'parent', name: '订单接口' }
    const child = { ...newRequest(), parentRequestId: 'parent', name: '失败场景' }
    const sibling = { ...newRequest(), parentRequestId: 'parent', name: '成功场景' }
    const groups = requestGroups([parent, child, sibling], '失败')
    expect(groups).toHaveLength(1)
    expect(groups[0]?.request).toBe(parent)
    expect(groups[0]?.cases).toEqual([child])
    expect(groups[0]?.total).toBe(2)
    expect(requestGroups([parent, child, sibling], '订单')[0]?.cases).toHaveLength(2)
  })
  it('keeps orphan requests visible and shortens only an exact parent prefix', () => {
    const parent = { ...newRequest(), name: '查询' }
    const child = { ...newRequest(), name: '查询 · 正常', parentRequestId: 'missing' }
    expect(requestGroups([child])).toHaveLength(1)
    expect(caseLabel(child, parent)).toBe('正常')
    linkRequestCases([child])
    expect(child.parentRequestId).toBeUndefined()
  })
  it('preserves case relationships through backups and rejects invalid parents', () => {
    const workspace = emptyWorkspace()
    const parent = newRequest()
    workspace.requests = [parent, { ...newRequest(), parentRequestId: parent.id }]
    expect(parseBackup(JSON.stringify(workspace)).requests[1]?.parentRequestId).toBe(parent.id)
    parent.parentRequestId = workspace.requests[1]!.id
    expect(() => parseBackup(JSON.stringify(workspace))).toThrow('循环')
  })
})
