export interface Pair { key: string; value: string; enabled: boolean; name?: string; defaultValue?: string; description?: string; secret?: boolean; file?: boolean }
export interface Auth { kind: 'none' | 'bearer' | 'basic' | 'apiKey'; token: string; username: string; password: string; key: string; value: string; location: 'header' | 'query' }
export interface LibraryScript { id: string; name: string; source: string }
export type ActionKind = 'call' | 'poll' | 'wait'
export interface Condition { path: string; operator: string; value: string }
export interface PollConfig {
  intervalMs: number; timeout: number; totalTimeout: number; retries: number
  matchTask: boolean; taskVariable: string; taskPath: string
  mode: 'rules' | 'javascript'; success: Condition; failure: Condition; pending: Condition; messagePath: string
}
export interface ActionConfig { targetId: string; delayMs: number; poll?: PollConfig }
export interface ScriptStep extends LibraryScript { enabled: boolean; kind: 'javascript' | 'shell' | ActionKind; action?: ActionConfig }
export interface ActionProgress {
  sequence?: number
  phase: string; name: string; elapsed: number; attempt: number; message: string
  status: number | null; request: string; response: string
}
export interface ApiRequest {
  parentRequestId?: string;
  id: string; name: string; folder: string; method: string; url: string; description: string;
  query: Pair[]; headers: Pair[]; bodyKind: 'none' | 'json' | 'text' | 'form' | 'multipart';
  body: string; form: Pair[]; auth: Auth; timeout: number; redirects: boolean;
  preScript: string; postScript: string; scriptsEnabled: boolean;
  preScripts?: ScriptStep[]; postScripts?: ScriptStep[];
  preScriptKind?: 'javascript' | 'shell'; postScriptKind?: 'javascript' | 'shell'; scriptDirectory?: string;
}
export interface Environment { id: string; name: string; variables: Pair[]; overrides?: Pair[] }
export interface Project { id: string; name: string }
export interface Draft { id: string; request: ApiRequest }
export interface Workspace { version: 1; folders: string[]; folderNames?: Record<string, string>; folderParents?: Record<string, string>; requests: ApiRequest[]; scriptLibrary?: LibraryScript[]; globals: Pair[]; environments: Environment[]; activeEnvironment: string; defaultTimeout?: number; defaultRedirects?: boolean }
export interface ScriptReport { phase: string; name?: string | null; logs: string[]; assertions: { name: string; passed: boolean }[]; error: string | null }
export interface ActualRequest { method: string; url: string; finalUrl: string; headers: [string, string][]; body: string | null; bodyUnavailable: boolean; timeout: number; redirects: boolean }
export interface ResponseData { actualRequest?: ActualRequest | null; id: string; status: number; elapsed: number; size: number; headers: [string, string][]; preview: string; truncated: boolean; binary: boolean; scripts?: ScriptReport[]; scriptVariables?: Pair[] }
export interface HistoryEntry { id: string; created: string; request: ApiRequest; response: ResponseData; outcome?: 'success' | 'http_error' | 'script_error' | 'timeout' | 'cancelled' | 'error'; error?: string }
export const pair = (): Pair => ({ key: '', value: '', enabled: true, name: '', defaultValue: '', description: '' })
export const newRequest = (folder = 'default-folder'): ApiRequest => ({
  id: crypto.randomUUID(), name: '未命名请求', folder, method: 'GET', url: '', description: '',
  query: [], headers: [], bodyKind: 'none', body: '', form: [],
  auth: { kind: 'none', token: '', username: '', password: '', key: 'X-API-Key', value: '', location: 'header' },
  timeout: 30, redirects: true, preScript: '', postScript: '', scriptsEnabled: false,
})
export const emptyWorkspace = (): Workspace => ({ version: 1, folders: ['default-folder'], folderNames: { 'default-folder': '默认集合' }, folderParents: {}, requests: [], scriptLibrary: [], globals: [], environments: [{ id: 'local', name: '本地环境', variables: [{ key: 'baseUrl', value: 'http://localhost:8080', enabled: true }] }], activeEnvironment: 'local' })
