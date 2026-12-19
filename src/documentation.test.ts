import { describe, expect, it } from 'vitest'
import { generateDocumentation } from './documentation'
import { emptyWorkspace, newRequest } from './types'

describe('documentation export', () => {
  function workspace() {
    const value = emptyWorkspace()
    const request = newRequest('default-folder')
    request.name = '查询用户'
    request.method = 'GET'
    request.url = '{{baseUrl}}/users'
    request.description = '按条件查询用户'
    request.query = [{ key: 'page', value: '1', enabled: true, name: '页码', defaultValue: '1', description: '从第一页开始' }]
    request.headers = [{ key: 'Authorization', value: 'Bearer secret', enabled: true }]
    request.auth.kind = 'bearer'
    request.auth.token = 'secret-token'
    request.bodyKind = 'json'
    request.body = '{"token":"private","name":"Ada"}'
    value.requests = [request]
    return value
  }

  it('generates markdown with parameter metadata and redacts credentials', () => {
    const output = generateDocumentation(workspace(), '用户服务', 'markdown')
    expect(output).toContain('# 用户服务 API 文档')
    expect(output).toContain('页码')
    expect(output).toContain('从第一页开始')
    expect(output).toContain('Bearer Token（值已隐藏）')
    expect(output).toContain('[已隐藏]')
    expect(output).not.toContain('secret-token')
    expect(output).not.toContain('Bearer secret')
  })

  it('generates escaped html grouped by folder', () => {
    const value = workspace()
    value.folderNames = { 'default-folder': '用户 <服务>' }
    value.requests[0]!.name = '查询 <用户>'
    const output = generateDocumentation(value, '用户服务', 'html')
    expect(output).toContain('<h2>用户 &lt;服务&gt;</h2>')
    expect(output).toContain('查询 &lt;用户&gt;')
    expect(output).toContain('<table>')
    expect(output).toContain('页码')
  })

  it('keeps markdown request bodies intact when they contain backticks', () => {
    const value = workspace()
    value.requests[0]!.body = '{"template":"```\ntext\n```"}'
    const output = generateDocumentation(value, '用户服务', 'markdown')
    expect(output).toContain('````json')
    expect(output).toContain('```\ntext\n```')
  })
})
