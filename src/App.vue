<script setup lang="ts">
import { computed, nextTick, onMounted, onUnmounted, ref, watch } from 'vue'
import { darkTheme, NButton, NConfigProvider, NDropdown, NInput, NInputNumber, NModal, NRadioButton, NRadioGroup, NSelect, NSplit, NSwitch, zhCN, dateZhCN } from 'naive-ui'
import { darkThemeOverrides, theme } from './theme'
import appLogo from '../src-tauri/icons/128x128.png'
import { Channel, invoke, isTauri } from '@tauri-apps/api/core'
import { getCurrentWindow } from '@tauri-apps/api/window'
import { open, save } from '@tauri-apps/plugin-dialog'
import { ArrowDownToLine, ArrowUpFromLine, ArrowUpRight, Check, ChevronDown, ChevronRight, CircleHelp, Code2, Copy, FileJson, FileText, Folder, FolderPlus, Globe2, History, Layers, Library, LoaderCircle, LockKeyhole, MoreHorizontal, PanelLeft, Plus, Search, Send, Settings2, ShieldCheck, Square, Trash2, X } from 'lucide-vue-next'
import PairEditor from './components/PairEditor.vue'
import PayloadEditor from './components/PayloadEditor.vue'
import PayloadViewer from './components/PayloadViewer.vue'
import ResponseDetails from './components/ResponseDetails.vue'
import ScriptEditor from './components/ScriptEditor.vue'
import ScriptLibrary from './components/ScriptLibrary.vue'
import type { ScriptPhase } from './scriptSteps'
import SidebarResizer from './components/SidebarResizer.vue'
import { caseLabel, requestGroups } from './requestTree'
import { emptyWorkspace, newRequest, type ActionProgress, type ApiRequest, type Draft, type HistoryEntry, type LibraryScript, type Project, type ResponseData, type Workspace } from './types'
import { importCurl, importOpenApi, importPostmanCollection, parseBackup, type ImportResult } from './importers'
import { descendants, folderPath, folderRows, normalizeWorkspace } from './folders'
import { executionSnapshot } from './executionSnapshot'
import { rememberProject, startupProject, rememberRequest, startupRequest } from './projectPreference'
import { generateDocumentation, type DocumentationFormat } from './documentation'

interface Tab { responseCollapsed?: boolean; request: ApiRequest; response?: ResponseData; running?: string; error?: string; executionEnvironment?: string; progress?: ActionProgress[] }
const desktop = isTauri()
const workspace = ref<Workspace>(emptyWorkspace())
const projects = ref<Project[]>([{ id: 'default', name: '默认项目' }]), projectId = ref('default'), switching = ref(false)
const projectSessions = new Map<string, { workspace?: Workspace; tabs: Tab[]; activeId: string }>()
const ready = ref(false), fatal = ref(''), saving = ref(false)
const tabs = ref<Tab[]>([{ request: newRequest() }]), activeId = ref(tabs.value[0]!.request.id)
const current = computed(() => tabs.value.find(tab => tab.request.id === activeId.value))
const tabStrip = ref<HTMLElement>()
watch(() => [ready.value, projectId.value, activeId.value, workspace.value.requests], () => {
  if (desktop && ready.value && !switching.value) rememberRequest(projectId.value, workspace.value.requests.some(request => request.id === activeId.value) ? activeId.value : '')
}, { flush: 'post' })
watch(activeId, async () => {
  await nextTick()
  tabStrip.value?.querySelector('.request-tab.active')?.scrollIntoView({ block: 'nearest', inline: 'nearest' })
})
watch(() => tabs.value.map(tab => JSON.stringify(tab.request)), () => {
  if (!desktop || !ready.value || switching.value || fatal.value) return
  clearTimeout(draftTimer)
  draftTimer = setTimeout(() => { void persistDrafts() }, 700)
}, { flush: 'post' })
function scrollTabs(event: WheelEvent) {
  const strip = tabStrip.value
  if (!strip || strip.scrollWidth <= strip.clientWidth || Math.abs(event.deltaX) >= Math.abs(event.deltaY)) return
  event.preventDefault()
  strip.scrollLeft += event.deltaY * (event.deltaMode === 1 ? 16 : event.deltaMode === 2 ? strip.clientWidth : 1)
}
const responseCollapsed = computed(() => current.value?.responseCollapsed ?? !(current.value?.response || current.value?.running || current.value?.error))
const section = ref('collection'), search = ref(''), collapsed = ref<string[]>([]), requestLimit = ref(100)
const editorTab = ref('params'), responseTab = ref('body')
const requestPaneSize = ref<number | string>(0.6)
const historyEntries = ref<HistoryEntry[]>([]), historyOffset = ref(0), historyMore = ref(false)
const modal = ref(''), envDraft = ref<Workspace>(emptyWorkspace()), envId = ref('')
const scriptEditor = ref<InstanceType<typeof ScriptEditor>>()
const libraryPhase = ref<ScriptPhase>(), libraryDraft = ref<LibraryScript>()
const curlPreview = ref<{ source: string; request: ApiRequest; workspace: Workspace }>()
const generatingCurl = ref(false)
const envLayer = ref<'variables' | 'overrides'>('variables')
const folderDraft = ref({ id: '', name: '', parent: '' })
const sidebarWidth = ref(260), expandedRequests = ref<string[]>([])
const sidebarHidden = ref(false)
const visibleFolders = computed(() => folderRows(workspace.value, search.value.trim() ? [] : collapsed.value))
const importText = ref(''), importMode = ref('openapi'), importResult = ref<ImportResult>(), importError = ref('')
const toast = ref('')
const reload = () => window.location.reload()
let toastTimer: ReturnType<typeof setTimeout> | undefined
let draftTimer: ReturnType<typeof setTimeout> | undefined
let removeAppearanceListener: (() => void) | undefined
const systemDark = ref(false)
const uiTheme = computed(() => systemDark.value ? darkTheme : null)
const uiThemeOverrides = computed(() => systemDark.value ? darkThemeOverrides : theme)
let removeCloseListener: (() => void) | undefined
let askResolve: ((answer: string | null) => void) | undefined
const question = ref<{ title: string; description: string; value: string; input: boolean; danger: boolean }>()
const clone = <T,>(value: T): T => JSON.parse(JSON.stringify(value))
const randomId = () => crypto.randomUUID()
watch(modal, (next, previous) => {
  if (previous === 'environment' && next !== previous) { envDraft.value = emptyWorkspace(); envId.value = '' }
  if (previous === 'curl' && next !== previous) curlPreview.value = undefined
  if (previous === 'import' && next !== previous) { importText.value = ''; importResult.value = undefined; importError.value = '' }
})
const filteredRequests = computed(() => requestGroups(workspace.value.requests, search.value))
const visibleRequests = computed(() => filteredRequests.value.slice(0, requestLimit.value))
function toggleCases(id: string) { expandedRequests.value = expandedRequests.value.includes(id) ? expandedRequests.value.filter(item => item !== id) : [...expandedRequests.value, id] }
function addCase(parent: ApiRequest) {
  openRequest({ ...clone(parent), id: randomId(), name: '新建用例', parentRequestId: parent.id })
  if (!expandedRequests.value.includes(parent.id)) expandedRequests.value.push(parent.id)
}
const selectedEnv = computed(() => envId.value === 'global' ? envDraft.value.globals : envDraft.value.environments.find(env => env.id === envId.value)?.[envLayer.value] ?? [])
const variableSources = computed(() => {
  const values = new Map<string, { key: string; source: string }>()
  const environment = envDraft.value.environments.find(env => env.id === envId.value)
  for (const [source, pairs] of [['项目默认', envDraft.value.globals], ['当前环境', environment?.variables ?? []], ['个人覆盖', environment?.overrides ?? []]] as const) {
    for (const pair of pairs) if (pair.enabled && pair.key) values.set(pair.key, { key: pair.key, source })
  }
  return [...values.values()]
})
const dirty = (tab: Tab) => {
  const saved = workspace.value.requests.find(request => request.id === tab.request.id)
  const baseline = saved ?? { ...newRequest(tab.request.folder), id: tab.request.id }
  return JSON.stringify(baseline) !== JSON.stringify(tab.request)
}
const byteSize = (size: number) => size < 1024 ? `${size} B` : size < 1048576 ? `${(size / 1024).toFixed(1)} KB` : `${(size / 1048576).toFixed(1)} MB`
const historyOutcome = (entry: HistoryEntry) => {
  if (entry.error) return entry.outcome === 'cancelled' ? '已取消' : entry.outcome === 'timeout' ? '已超时' : '未完成'
  if (entry.outcome === 'http_error') return `HTTP ${entry.response.status}`
  if (entry.outcome === 'script_error') return `HTTP ${entry.response.status} · 脚本失败`
  return `HTTP ${entry.response.status}`
}
function notify(message: string) { toast.value = message; clearTimeout(toastTimer); toastTimer = setTimeout(() => toast.value = '', 4500) }
function ask(title: string, description = '', value?: string, danger = false): Promise<string | null> {
  question.value = { title, description, value: value ?? '', input: value !== undefined, danger }
  return new Promise(resolve => { askResolve = resolve })
}
function answer(value: string | null) { question.value = undefined; askResolve?.(value); askResolve = undefined }
async function persist(next: Workspace) {
  if (!ready.value || fatal.value) throw new Error('工作区尚未加载，不能保存')
  if (saving.value) throw new Error('正在保存，请稍后再试')
  saving.value = true
  try { if (desktop) await invoke('save_workspace', { projectId: projectId.value, workspace: clone(next) }); workspace.value = clone(next) }
  finally { saving.value = false }
}
async function persistDrafts() {
  if (!desktop || !ready.value || fatal.value || switching.value) return
  const saved = new Set(workspace.value.requests.map(request => request.id))
  try {
    for (const tab of tabs.value) {
      if (tab.running) continue
      if (dirty(tab)) await invoke('save_draft', { projectId: projectId.value, request: clone(tab.request) })
      else if (saved.has(tab.request.id)) await invoke('delete_draft', { projectId: projectId.value, id: tab.request.id })
    }
  } catch (error) {
    notify(`未保存草稿暂存失败：${String(error)}`)
  }
}
async function restoreDrafts() {
  const drafts = await invoke<Draft[]>('load_drafts', { projectId: projectId.value })
  if (!drafts.length) return
  const initial = tabs.value.length === 1 && !tabs.value[0]!.request.url && tabs.value[0]!.request.name === '未命名请求'
  if (initial) tabs.value = []
  for (const draft of drafts) {
    const existing = tabs.value.find(tab => tab.request.id === draft.id)
    if (existing) existing.request = clone(draft.request)
    else tabs.value.push({ request: clone(draft.request) })
  }
  activeId.value = drafts.at(-1)!.id
  notify(`已恢复 ${drafts.length} 个未保存草稿`)
}
function openLibrary(phase?: ScriptPhase, step?: LibraryScript) {
  libraryPhase.value = phase
  libraryDraft.value = step ? { id: '', name: step.name, source: step.source } : undefined
  modal.value = 'library'
}
async function saveLibrary(entries: LibraryScript[]) {
  await persist({ ...workspace.value, scriptLibrary: entries })
  notify('脚本库已保存')
}
function chooseScript(entry: LibraryScript) {
  if (!scriptEditor.value) return
  scriptEditor.value.add(entry)
  modal.value = ''
  notify(current.value?.request.scriptsEnabled ? '已添加脚本副本，请保存接口' : '已添加脚本副本，如需运行请开启“发送时执行”并保存接口')
}
async function switchProject(id: string) {
  if (id === projectId.value || switching.value || saving.value) return
  if (tabs.value.some(tab => tab.running)) return notify('请等待或取消当前项目正在执行的请求')
  await persistDrafts()
  switching.value = true
  try {
    const loaded = desktop ? await invoke<Workspace | null>('load_workspace', { projectId: id }) : projectSessions.get(id)?.workspace
    if (tabs.value.length || !desktop) projectSessions.set(projectId.value, { workspace: desktop ? undefined : clone(workspace.value), tabs: tabs.value, activeId: activeId.value })
    else projectSessions.delete(projectId.value)
    const session = projectSessions.get(id)
    workspace.value = loaded ? normalizeWorkspace(loaded) : emptyWorkspace(); projectId.value = id
    if (desktop) rememberProject(id)
    const remembered = desktop ? startupRequest(id, workspace.value.requests) : undefined
    tabs.value = session?.tabs ?? (remembered ? [{ request: clone(remembered) }] : []); activeId.value = session?.activeId ?? remembered?.id ?? ''
    projectSessions.delete(id)
    search.value = ''; collapsed.value = []; expandedRequests.value = []; requestLimit.value = 100; historyEntries.value = []; modal.value = ''
    await refreshHistory()
  } catch (error) { notify(String(error)) }
  finally { switching.value = false }
}
async function editProject(create: boolean) {
  const name = await ask(create ? '新建项目' : '重命名项目', '每个项目独立保存接口、环境、个人覆盖和请求历史。', create ? '' : projects.value.find(project => project.id === projectId.value)!.name)
  if (!name?.trim()) return
  if (name.trim().length > 80) return notify('项目名称最多 80 个字符')
  const project = { id: create ? randomId() : projectId.value, name: name.trim() }
  try {
    if (desktop) await invoke('edit_project', { project, create })
    if (create) projects.value.push(project); else projects.value = projects.value.map(item => item.id === project.id ? project : item)
    if (create) await switchProject(project.id)
  } catch (error) { notify(String(error)) }
}
async function deleteProject() {
  if (switching.value || saving.value || tabs.value.some(tab => tab.running)) return notify('请等待当前操作完成后再删除项目')
  if (projects.value.length <= 1) return notify('至少保留一个项目')
  const target = projects.value.find(project => project.id === projectId.value)
  if (!target) return
  const confirmation = await ask(`删除项目「${target.name}」？`, '将删除此项目的全部接口、用例、环境、请求历史及未保存编辑，无法撤销。其他项目不受影响。请输入完整项目名称确认。', '', true)
  if (confirmation === null) return
  if (confirmation !== target.name) return notify('项目名称不匹配，未删除')
  if (projectId.value !== target.id || switching.value || saving.value || tabs.value.some(tab => tab.running)) return notify('项目状态已变化，请重试')
  const fallback = projects.value.find(project => project.id !== target.id)
  if (!fallback) return notify('至少保留一个项目')
  switching.value = true
  try {
    const loaded = desktop ? await invoke<Workspace | null>('load_workspace', { projectId: fallback.id }) : projectSessions.get(fallback.id)?.workspace
    const nextWorkspace = loaded ? normalizeWorkspace(loaded) : emptyWorkspace()
    if (desktop) await invoke('delete_project', { projectId: target.id })
    const session = projectSessions.get(fallback.id)
    projects.value = projects.value.filter(project => project.id !== target.id)
    projectSessions.delete(target.id); projectSessions.delete(fallback.id)
    workspace.value = nextWorkspace; projectId.value = fallback.id
    if (desktop) rememberProject(fallback.id)
    const remembered = desktop ? startupRequest(fallback.id, workspace.value.requests) : undefined
    tabs.value = session?.tabs ?? (remembered ? [{ request: clone(remembered) }] : []); activeId.value = session?.activeId ?? remembered?.id ?? ''
    search.value = ''; collapsed.value = []; expandedRequests.value = []; requestLimit.value = 100
    historyEntries.value = []; historyOffset.value = 0; historyMore.value = false; modal.value = ''
    notify(`项目「${target.name}」已删除`)
    await refreshHistory()
  } catch (error) { notify(String(error)) }
  finally { switching.value = false }
}
function projectAction(key: string) { if (key === 'delete') void deleteProject(); else if (key === 'rename') void editProject(false) }
function addRequest(folder = workspace.value.folders[0] || '默认集合') {
  const request = newRequest(folder); request.timeout = workspace.value.defaultTimeout ?? 30; request.redirects = workspace.value.defaultRedirects ?? true; tabs.value.push({ request }); activeId.value = request.id
}
function openRequest(request: ApiRequest) {
  if (!tabs.value.some(tab => tab.request.id === request.id)) {
    tabs.value.push({ request: clone(request) })
  }
  activeId.value = request.id
}
async function closeTab(tab: Tab) {
  if (tab.running) return notify('请先取消正在发送的请求')
  if (dirty(tab) && await ask('关闭未保存的请求？', '尚未保存的编辑将丢失。', undefined, true) === null) return
  tabs.value = tabs.value.filter(item => item !== tab)
  if (desktop && ready.value) await invoke('delete_draft', { projectId: projectId.value, id: tab.request.id }).catch(error => notify(String(error)))
  if (activeId.value === tab.request.id) activeId.value = tabs.value.at(-1)?.request.id || ''
}
async function saveRequest() {
  if (!current.value) return
  const savedTab = current.value
  try {
    const request = clone(savedTab.request)
    if (!request.name.trim()) throw new Error('请输入请求名称')
    const next = clone(workspace.value), index = next.requests.findIndex(item => item.id === request.id)
    if (request.parentRequestId) {
      const parent = next.requests.find(item => item.id === request.parentRequestId && !item.parentRequestId)
      if (!parent) throw new Error('所属接口不存在，请重新打开用例')
      request.folder = parent.folder
    } else {
      next.requests.filter(item => item.parentRequestId === request.id).forEach(item => { item.folder = request.folder })
    }
    if (!next.folders.includes(request.folder)) { next.folders.push(request.folder); next.folderNames![request.folder] = request.folder === 'default-folder' ? '默认集合' : request.folder }
    if (index < 0) next.requests.push(request); else next.requests[index] = request
    await persist(next)
    if (desktop) await invoke('delete_draft', { projectId: projectId.value, id: request.id })
    tabs.value.forEach(tab => { if (tab.request.parentRequestId === request.id) tab.request.folder = request.folder })
    savedTab.request.folder = request.folder
    notify(desktop ? '请求已保存到本机' : '预览模式：仅保留在当前页面')
  } catch (error) { notify(String(error)) }
}
async function sendRequest() {
  const tab = current.value
  if (!tab || tab.running) return
  if (!desktop) return notify('浏览器仅用于界面预览；请启动 Mac 客户端发送请求')
  if (!tab.request.url.trim()) return notify('请输入请求地址')
  const id = crypto.randomUUID(); tab.running = id; tab.responseCollapsed = false; tab.error = ''; tab.response = undefined
  tab.executionEnvironment = workspace.value.activeEnvironment
  tab.progress = []
  const onProgress = new Channel<ActionProgress>()
  let sequence = 0
  onProgress.onmessage = event => {
    if (!tab.progress || (tab.running !== id && tab.response?.id !== id)) return
    tab.progress.unshift({ ...event, sequence: ++sequence })
    if (tab.progress.length > 100) tab.progress.pop()
  }
  try {
    tab.response = await invoke<ResponseData>('send_request', {
      id, projectId: projectId.value, request: clone(tab.request), workspace: executionSnapshot(workspace.value, tab.request), onProgress,
    })
    if (tab === current.value && (tab.progress.length || tab.response.scripts?.some(report => report.error || report.assertions.some(assertion => !assertion.passed)))) responseTab.value = 'scripts'
    if (tab.response.scriptVariables?.length) await applyScriptVariables(tab)
    await refreshHistory()
  }
  catch (error) { tab.error = String(error); await refreshHistory().catch(historyError => notify(String(historyError))) }
  finally { tab.running = undefined }
}
async function applyScriptVariables(tab = current.value) {
  const variables = tab?.response?.scriptVariables
  if (!tab || !variables?.length) return
  const next = clone(workspace.value), environment = next.environments.find(env => env.id === tab.executionEnvironment)
  if (!environment) return notify('本次运行未选择环境，或该环境已被删除')
  environment.overrides = [...(environment.overrides ?? []).filter(pair => !variables.some(value => value.key === pair.key)), ...clone(variables)]
  try { await persist(next); notify(`提取变量已保存到「${environment.name}」个人覆盖`); if (modal.value === 'environment') { const draft = envDraft.value.environments.find(env => env.id === environment.id); if (draft) draft.overrides = [...(draft.overrides ?? []).filter(pair => !variables.some(value => value.key === pair.key)), ...clone(variables)] } } catch (error) { notify(`HTTP 已完成，但变量保存失败：${String(error)}。可点击“保存到个人覆盖”重试，无需重发请求。`) }
}
async function cancel() {
  try { if (current.value?.running) await invoke('cancel_request', { id: current.value.running }) }
  catch (error) { notify(String(error)) }
}
async function refreshHistory(append = false) {
  if (!desktop) return
  const offset = append ? historyOffset.value + 30 : 0
  const result = await invoke<HistoryEntry[]>('history', { projectId: projectId.value, offset })
  historyEntries.value = append ? [...historyEntries.value, ...result] : result
  historyOffset.value = offset; historyMore.value = result.length === 30
}
async function reuseHistory(entry: HistoryEntry) {
  const request = { ...clone(entry.request), id: crypto.randomUUID(), name: `${entry.request.name} · 历史` }
  if (!workspace.value.folders.includes(request.folder)) request.folder = workspace.value.folders.find(id => workspace.value.folderNames?.[id] === request.folder) ?? workspace.value.folders[0] ?? 'default-folder'
  const tab: Tab = { request, response: clone(entry.response) }
  try { if (!entry.error && !entry.response.binary && entry.response.size) tab.response!.preview = await invoke<string>('read_response', { projectId: projectId.value, id: entry.id }) }
  catch (error) { tab.error = String(error) }
  tabs.value.push(tab); activeId.value = request.id
}
async function clearHistory(id: string | null = null) {
  if (await ask(id ? '删除这条历史？' : '清空全部请求历史？', '相应的响应缓存也会被删除。', undefined, true) === null) return
  try { await invoke('delete_history', { projectId: projectId.value, id }); await refreshHistory() } catch (error) { notify(String(error)) }
}
function folderAction(folder = '') {
  folderDraft.value = { id: folder, name: workspace.value.folderNames?.[folder] ?? '', parent: workspace.value.folderParents?.[folder] ?? '' }; modal.value = 'folder'
}
async function saveFolder() {
  const draft = folderDraft.value, name = draft.name.trim()
  if (!name) return notify('请输入目录名称')
  if (workspace.value.folders.some(id => id !== draft.id && workspace.value.folderNames?.[id] === name && (workspace.value.folderParents?.[id] ?? '') === draft.parent)) return notify('同级目录名称已存在')
  if (draft.parent && descendants(workspace.value, draft.id).includes(draft.parent)) return notify('不能移动到自身或子目录')
  const next = clone(workspace.value), id = draft.id || randomId()
  if (!draft.id) next.folders.push(id)
  next.folderNames![id] = name; next.folderParents![id] = draft.parent
  try { await persist(next); modal.value = '' } catch (error) { notify(String(error)) }
}
async function reorderFolder(direction: number) {
  const next = clone(workspace.value), id = folderDraft.value.id
  const siblings = next.folders.filter(item => (next.folderParents?.[item] ?? '') === (next.folderParents?.[id] ?? ''))
  const target = siblings[siblings.indexOf(id) + direction]
  if (!target) return
  const originIndex = next.folders.indexOf(id), targetIndex = next.folders.indexOf(target)
  next.folders[originIndex] = target; next.folders[targetIndex] = id
  try { await persist(next) } catch (error) { notify(String(error)) }
}
async function deleteFolder(folder: string) {
  const removed = descendants(workspace.value, folder)
  if (tabs.value.some(tab => removed.includes(tab.request.folder) && tab.running)) return notify('目录中有请求正在发送，请先取消')
  if (await ask(`删除「${folderPath(workspace.value, folder)}」？`, '子目录、内部请求和已打开的编辑也将删除，历史记录保留。', undefined, true) === null) return
  const next = clone(workspace.value); next.folders = next.folders.filter(item => !removed.includes(item)); next.requests = next.requests.filter(item => !removed.includes(item.folder))
  removed.forEach(id => { delete next.folderNames![id]; delete next.folderParents![id] })
  try { await persist(next); tabs.value = tabs.value.filter(tab => !removed.includes(tab.request.folder)); activeId.value = tabs.value.at(-1)?.request.id || '' } catch (error) { notify(String(error)) }
}
async function deleteRequest() {
  const tab = current.value
  if (!tab || tab.running) return
  const removed = new Set([tab.request.id, ...[...workspace.value.requests, ...tabs.value.map(item => item.request)].filter(item => item.parentRequestId === tab.request.id).map(item => item.id)])
  if (tabs.value.some(item => removed.has(item.request.id) && item.running)) return notify('请先取消接口或用例正在执行的请求')
  if (await ask('删除当前请求？', removed.size > 1 ? `将同时删除所属的 ${removed.size - 1} 个用例，历史记录保留。` : '已保存的定义和当前编辑将删除，历史记录保留。', undefined, true) === null) return
  const next = clone(workspace.value); next.requests = next.requests.filter(request => !removed.has(request.id))
  try { await persist(next); tabs.value = tabs.value.filter(item => !removed.has(item.request.id)); activeId.value = tabs.value.at(-1)?.request.id || '' } catch (error) { notify(String(error)) }
}
function openEnvironments() { envDraft.value = clone({ ...workspace.value, requests: [], folders: [], folderNames: {}, folderParents: {} }); envDraft.value.defaultTimeout ??= 30; envDraft.value.defaultRedirects ??= true; envId.value = envDraft.value.activeEnvironment || 'global'; modal.value = 'environment' }
async function addEnvironment() {
  const name = await ask('新建环境', '例如：开发环境、测试环境', '')
  if (name?.trim()) { const id = crypto.randomUUID(); envDraft.value.environments.push({ id, name: name.trim(), variables: [] }); envId.value = id }
}
async function removeEnvironment() {
  if (await ask('删除当前环境？', '保存后生效。', undefined, true) === null) return
  envDraft.value.environments = envDraft.value.environments.filter(env => env.id !== envId.value)
  if (envDraft.value.activeEnvironment === envId.value) envDraft.value.activeEnvironment = ''
  envId.value = 'global'
}
async function saveEnvironments() {
  if (!Number.isInteger(envDraft.value.defaultTimeout) || envDraft.value.defaultTimeout! < 1 || envDraft.value.defaultTimeout! > 300) return notify('项目默认超时须为 1–300 秒整数')
  try { await persist({ ...clone(workspace.value), globals: envDraft.value.globals, environments: envDraft.value.environments, activeEnvironment: envDraft.value.activeEnvironment, defaultTimeout: envDraft.value.defaultTimeout, defaultRedirects: envDraft.value.defaultRedirects }); modal.value = ''; notify('环境配置已保存') } catch (error) { notify(String(error)) }
}
async function switchEnvironment(id: string) {
  try { await persist({ ...clone(workspace.value), activeEnvironment: id }) } catch (error) { notify(String(error)) }
}
function openImport() { modal.value = 'import'; importText.value = ''; importResult.value = undefined; importError.value = '' }
function previewImport() {
  importError.value = ''; importResult.value = undefined
  try { if (importText.value.length > 10 * 1024 * 1024) throw new Error('导入内容超过 10 MiB'); importResult.value = importMode.value === 'curl' ? importCurl(importText.value) : importMode.value === 'postman' ? importPostmanCollection(importText.value) : importOpenApi(importText.value) }
  catch (error) { importError.value = String(error) }
}
async function selectImportFile() {
  try {
    const path = await open({ multiple: false, filters: [{ name: 'API 定义', extensions: ['json', 'yaml', 'yml', 'txt'] }] })
    if (path) { importText.value = await invoke<string>('read_import', { path }); importResult.value = undefined }
  } catch (error) { importError.value = String(error) }
}
async function applyImport() {
  if (!importResult.value) return
  const next = clone(workspace.value)
  const imported = clone(importResult.value.requests)
  for (const request of imported) {
    const name = request.folder
    const id = next.folders.find(id => next.folderNames?.[id] === name && !next.folderParents?.[id]) ?? randomId()
    if (!next.folders.includes(id)) { next.folders.push(id); next.folderNames![id] = name }
    request.folder = id
  }
  if (importResult.value.globals?.length) next.globals.push(...clone(importResult.value.globals))
  next.requests.push(...imported)
  try { await persist(next); modal.value = ''; notify(`已导入 ${imported.length} 个请求`); openRequest(imported[0]!) } catch (error) { importError.value = String(error) }
}
async function exportBackup() {
  if (!desktop) return notify('请在 Mac 客户端导出备份')
  if (await ask('导出工作区备份', '导出已保存的集合、环境和脚本库。已标记敏感值、认证密码及常见敏感参数会清空。脚本源码、URL、描述及请求体可能包含密钥，请先检查。未保存的标签编辑不会导出。') === null) return
  try { const destination = await save({ defaultPath: 'smartapi-backup.json', filters: [{ name: 'JSON', extensions: ['json'] }] }); if (destination) { await invoke('export_workspace', { workspace: clone(workspace.value), destination }); notify('备份已导出（敏感值已清空）') } } catch (error) { notify(String(error)) }
}
async function exportDocumentation(format: DocumentationFormat) {
  if (!desktop) return notify('请在 Mac 客户端导出接口文档')
  const projectName = projects.value.find(project => project.id === projectId.value)?.name ?? 'smartapi'
  const extension = format === 'html' ? 'html' : 'md'
  try {
    const destination = await save({ defaultPath: `${projectName}-api-docs.${extension}`, filters: [{ name: format === 'html' ? 'HTML 文档' : 'Markdown 文档', extensions: [extension] }] })
    if (!destination) return
    const source = generateDocumentation(workspace.value, projectName, format)
    await invoke('export_documentation', { source, destination })
    notify(`${format === 'html' ? 'HTML' : 'Markdown'} 接口文档已导出`)
  } catch (error) { notify(String(error)) }
}
async function restoreBackup() {
  if (!desktop) return notify('请在 Mac 客户端恢复备份')
  if (tabs.value.some(tab => tab.running)) return notify('请先等待或取消正在发送的请求')
  try {
    const path = await open({ multiple: false, filters: [{ name: 'SmartAPI 备份', extensions: ['json'] }] })
    if (!path) return
    const next = parseBackup(await invoke<string>('read_import', { path }))
    if (await ask('替换当前项目配置？', `备份包含 ${next.requests.length} 个请求和 ${next.scriptLibrary?.length ?? 0} 个库脚本。当前项目的目录、环境、脚本库和未保存编辑将被替换，请先导出备份。其他项目及历史保留。密钥需重新填写，脚本默认禁用，请检查后启用。`, undefined, true) === null) return
    await persist(next); tabs.value = []; activeId.value = ''; modal.value = ''; notify('备份已恢复，请检查环境和认证值')
  } catch (error) { notify(String(error)) }
}
async function downloadResponse() {
  const response = current.value?.response
  if (!response) return
  const originProject = projectId.value
  try { const destination = await save({ defaultPath: response.binary ? 'response.bin' : 'response.txt' }); if (destination) { await invoke('download_response', { projectId: originProject, id: response.id, destination }); notify('原始响应已保存') } } catch (error) { notify(String(error)) }
}
async function copyResponse(text: string) { try { await navigator.clipboard.writeText(text); notify('内容已复制到剪贴板') } catch { notify('无法访问剪贴板，请手动选择复制') } }
async function generateCurl() {
  if (!current.value || generatingCurl.value) return
  if (!desktop) return notify('请在 Mac 客户端生成 cURL 脚本')
  generatingCurl.value = true
  const snapshot = { request: clone(current.value.request), workspace: executionSnapshot(workspace.value) }
  try { const source = await invoke<string>('generate_curl_script', snapshot); curlPreview.value = { ...snapshot, source }; modal.value = 'curl' }
  catch (error) { notify(String(error)) }
  finally { generatingCurl.value = false }
}
async function exportCurlScript() {
  const preview = curlPreview.value
  if (!preview) return
  try {
    const destination = await save({ defaultPath: 'request.sh', filters: [{ name: 'Shell 脚本', extensions: ['sh'] }] })
    if (!destination) return
    await invoke('save_curl_script', { request: clone(preview.request), workspace: clone(preview.workspace), destination })
    notify('已导出可执行脚本，可在终端运行')
  } catch (error) { notify(String(error)) }
}
function keydown(event: KeyboardEvent) {
  if (question.value) { if (event.key === 'Escape') answer(null); return }
  if (modal.value) return
  if ((event.metaKey || event.ctrlKey) && event.key === 'Enter') { event.preventDefault(); void sendRequest() }
  if ((event.metaKey || event.ctrlKey) && event.key.toLowerCase() === 's') { event.preventDefault(); void saveRequest() }
  if ((event.metaKey || event.ctrlKey) && event.key.toLowerCase() === 'n') { event.preventDefault(); addRequest() }
}
onMounted(async () => {
  document.addEventListener('keydown', keydown)
  const appearance = window.matchMedia('(prefers-color-scheme: dark)')
  systemDark.value = appearance.matches
  const updateAppearance = (event: MediaQueryListEvent) => { systemDark.value = event.matches }
  appearance.addEventListener?.('change', updateAppearance)
  removeAppearanceListener = () => appearance.removeEventListener?.('change', updateAppearance)
  try {
    if (desktop) {
      projects.value = await invoke<Project[]>('projects')
      projectId.value = startupProject(projects.value)
      const loaded = await invoke<Workspace | null>('load_workspace', { projectId: projectId.value }); if (loaded) workspace.value = normalizeWorkspace(loaded)
      rememberProject(projectId.value)
      tabs.value[0]!.request.folder = workspace.value.folders[0] ?? 'default-folder'
      tabs.value[0]!.request.timeout = workspace.value.defaultTimeout ?? 30
      tabs.value[0]!.request.redirects = workspace.value.defaultRedirects ?? true
      const remembered = startupRequest(projectId.value, workspace.value.requests)
      if (remembered) { tabs.value = [{ request: clone(remembered) }]; activeId.value = remembered.id }
      await restoreDrafts()
      await refreshHistory()
      removeCloseListener = await getCurrentWindow().onCloseRequested(async event => {
        if (libraryDraft.value || tabs.value.some(tab => dirty(tab) || tab.running) || [...projectSessions.values()].some(session => session.tabs.length > 0)) {
          event.preventDefault()
          if (await ask('退出 SmartAPI？', '未保存的编辑会先保存为本地草稿，正在进行的请求将被中断。', undefined, true) !== null) { await persistDrafts(); await getCurrentWindow().destroy() }
        }
      })
    }
    ready.value = true
  } catch (error) { fatal.value = String(error) }
})
onUnmounted(() => { document.removeEventListener('keydown', keydown); removeCloseListener?.(); removeAppearanceListener?.(); clearTimeout(toastTimer); clearTimeout(draftTimer) })
</script>

<template>
  <NConfigProvider :theme="uiTheme" :theme-overrides="uiThemeOverrides" :locale="zhCN" :date-locale="dateZhCN" inline-theme-disabled>
  <div class="app-shell" :class="{ 'sidebar-hidden': sidebarHidden }" :inert="switching" :style="{ '--sidebar-width': `${sidebarWidth}px` }">
    <aside class="rail">
      <div class="brand-mark"><img :src="appLogo" alt="SmartAPI" width="30" height="30"/></div>
      <button :aria-label="sidebarHidden ? '显示侧边栏' : '隐藏侧边栏'" :title="sidebarHidden ? '显示侧边栏' : '隐藏侧边栏'" @click="sidebarHidden = !sidebarHidden"><PanelLeft :size="20"/></button>
      <button :class="{ active: section === 'collection' }" title="接口集合" @click="section = 'collection'"><Layers :size="20"/></button>
      <button :class="{ active: section === 'history' }" title="请求历史" @click="section = 'history'"><History :size="20"/></button>
      <button title="环境管理" @click="openEnvironments"><Globe2 :size="20"/></button>
      <button title="脚本库" aria-label="脚本库" @click="openLibrary()"><Library :size="20"/></button>
      <div class="rail-spacer"></div>
      <button title="使用说明" @click="modal = 'help'"><CircleHelp :size="20"/></button>
      <button title="设置与备份" @click="modal = 'settings'"><Settings2 :size="20"/></button>
      <div class="avatar">本地</div>
    </aside>

    <aside class="sidebar">
      <header class="brand"><strong>SmartAPI<span> /</span></strong><span class="version">v0.4.6</span></header>
      <div class="workspace-label"><span class="workspace-icon"><Layers :size="14"/></span><div><strong>个人工作区</strong><small>LOCAL WORKSPACE</small></div><ShieldCheck :size="16" class="muted"/></div>
      <div class="project-selector"><NSelect aria-label="当前项目" :value="projectId" :options="projects.map(project => ({ label: project.name, value: project.id }))" filterable :disabled="switching || saving || tabs.some(tab => tab.running)" @update:value="switchProject"/><button class="icon-button" title="新建项目" :disabled="switching || saving || tabs.some(tab => tab.running)" @click="editProject(true)"><Plus :size="15"/></button><NDropdown trigger="click" :options="[{ label: '重命名项目', key: 'rename' }, { label: '删除项目', key: 'delete', disabled: projects.length <= 1 }]" @select="projectAction"><button class="icon-button" title="项目操作" aria-label="项目操作" :disabled="switching || saving || tabs.some(tab => tab.running)"><MoreHorizontal :size="15"/></button></NDropdown></div>
      <div class="sidebar-search"><NInput v-model:value="search" clearable placeholder="搜索接口或用例…" :input-props="{ 'aria-label': '搜索接口' }"><template #prefix><Search :size="14"/></template></NInput></div>
      <div class="sidebar-heading"><span>{{ section === 'collection' ? '接口集合' : '请求历史' }}</span><div><button v-if="section === 'collection'" class="icon-button" title="新建集合" @click="folderAction()"><FolderPlus :size="15"/></button><button v-else class="icon-button" title="清空历史" @click="clearHistory()"><Trash2 :size="14"/></button><button class="icon-button" title="新建请求" @click="addRequest()"><Plus :size="16"/></button></div></div>
      <div class="library">
        <template v-if="section === 'collection'">
          <div v-for="{ id: folder, depth } in visibleFolders" :key="folder" class="folder-group" :style="{ marginLeft: `${depth * 18}px` }">
            <div class="folder-heading"><button class="folder-name" :title="folderPath(workspace, folder)" @click="collapsed.includes(folder) ? collapsed = collapsed.filter(item => item !== folder) : collapsed.push(folder)"><ChevronRight v-if="collapsed.includes(folder)" :size="13"/><ChevronDown v-else :size="13"/><Folder :size="15"/><span>{{ workspace.folderNames?.[folder] ?? folder }}</span><small>{{ workspace.requests.filter(request => request.folder === folder).length }}</small></button><button class="icon-button folder-add" title="在此集合新建请求" :aria-label="`在 ${workspace.folderNames?.[folder] ?? folder} 新建请求`" @click="addRequest(folder)"><Plus :size="14"/></button><div class="folder-tools"><button class="icon-button" title="目录设置" @click="folderAction(folder)"><MoreHorizontal :size="14"/></button><button class="icon-button" title="删除集合" @click="deleteFolder(folder)"><Trash2 :size="12"/></button></div></div>
            <div v-if="search.trim() || !collapsed.includes(folder)" class="folder-requests">
              <div v-for="{ request, cases, total } in visibleRequests.filter(group => group.request.folder === folder)" :key="request.id" class="request-group">
                <div class="request-row" :class="{ selected: activeId === request.id }">
                  <button v-if="total" class="case-toggle icon-button" :aria-label="`${expandedRequests.includes(request.id) ? '折叠' : '展开'} ${request.name} 的用例`" :aria-expanded="!!search.trim() || expandedRequests.includes(request.id)" @click="toggleCases(request.id)"><ChevronDown v-if="search.trim() || expandedRequests.includes(request.id)" :size="13"/><ChevronRight v-else :size="13"/></button><span v-else class="case-toggle-spacer"/>
                  <button class="request-item" :title="request.name" @click="openRequest(request)"><span class="method" :class="request.method.toLowerCase()">{{ request.method }}</span><span>{{ request.name }}</span></button>
                  <small v-if="total" class="case-count" :title="`${total} 个用例`">{{ total }}</small>
                  <button class="icon-button add-case" title="新建请求用例" :aria-label="`为 ${request.name} 新建用例`" @click="addCase(request)"><Plus :size="13"/></button>
                </div>
                <div v-if="cases.length && (search.trim() || expandedRequests.includes(request.id))" class="case-list">
                  <button v-for="item in cases" :key="item.id" class="request-item case-item" :class="{ selected: activeId === item.id }" :title="item.name" @click="openRequest(item)"><FileJson :size="13"/><span>{{ caseLabel(item, request) }}</span></button>
                </div>
              </div>
            </div>
          </div>
          <button v-if="filteredRequests.length > requestLimit" class="text-button" @click="requestLimit += 100">加载更多（已显示 {{ requestLimit }} / {{ filteredRequests.length }}）</button>
          <div v-if="!workspace.requests.length" class="library-empty"><img :src="appLogo" alt="SmartAPI" width="36" height="36"/><p>让每一次请求<br/>都有迹可循。</p><span>创建请求，或导入已有接口。</span></div>
        </template>
        <template v-else>
          <div v-for="entry in historyEntries.filter(item => `${item.request.name} ${item.request.url}`.toLowerCase().includes(search.toLowerCase()))" :key="entry.id" class="history-item"><button @click="reuseHistory(entry)"><div><span class="method" :class="entry.request.method.toLowerCase()">{{ entry.request.method }}</span><strong>{{ entry.request.name }}</strong></div><small>{{ new Date(Number(entry.created)).toLocaleString() }} · {{ historyOutcome(entry) }}<span v-if="entry.error"> · {{ entry.error }}</span></small></button><button class="icon-button" title="删除记录" @click="clearHistory(entry.id)"><X :size="12"/></button></div>
          <p v-if="!historyEntries.length" class="empty-note">发送请求后，历史将显示在这里。</p>
          <button v-if="historyMore" class="text-button" @click="refreshHistory(true).catch(error => notify(String(error)))">加载更多</button>
        </template>
      </div>
      <button class="import-button" @click="openImport"><ArrowDownToLine :size="15"/> 导入接口 <span>OpenAPI / Postman / cURL</span></button>
      <footer class="sidebar-footer"><span class="status-dot"></span> 数据仅保存在本机 <LockKeyhole :size="11"/></footer>
      <SidebarResizer @resize="sidebarWidth = $event"/>
    </aside>

    <main class="main-panel">
      <header class="topbar"><div class="breadcrumb">{{ projects.find(project => project.id === projectId)?.name }} <span>/</span> <strong>{{ current ? folderPath(workspace, current.request.folder) : '开始使用' }}</strong></div><div class="environment-select"><span class="status-dot"></span><NSelect size="small" aria-label="当前环境" :value="workspace.activeEnvironment" :options="[{ label: '无环境', value: '' }, ...workspace.environments.map(env => ({ label: env.name, value: env.id }))]" filterable :disabled="saving" @update:value="switchEnvironment"/><button class="icon-button" title="管理环境变量" @click="openEnvironments"><Settings2 :size="14"/></button></div></header>
      <div v-if="!desktop" class="preview-banner">界面预览模式 · 启动 Mac 客户端后可发送请求、保存数据与访问钥匙串</div>
      <div v-if="fatal" class="fatal-banner">工作区加载失败，已禁止保存以保护原数据：{{ fatal }} <button @click="reload">重试</button></div>
      <div class="tabbar"><nav ref="tabStrip" class="tabs" aria-label="请求标签" @wheel="scrollTabs"><div v-for="tab in tabs" :key="tab.request.id" class="request-tab" :class="{ active: activeId === tab.request.id }"><button :title="tab.request.name" :aria-current="activeId === tab.request.id ? 'page' : undefined" @click="activeId = tab.request.id"><LoaderCircle v-if="tab.running" :size="12" class="spin"/><span v-else class="method" :class="tab.request.method.toLowerCase()">{{ tab.request.method }}</span><span>{{ tab.request.name }}</span><span v-if="dirty(tab)" class="dirty-dot" title="未保存"></span></button><button class="tab-close" title="关闭标签" @click="closeTab(tab)"><X :size="12"/></button></div></nav><button class="icon-button new-tab" title="新建请求 ⌘N" @click="addRequest()"><Plus :size="17"/></button></div>
      <template v-if="current">
        <NSplit class="request-response-split" direction="vertical" :size="responseCollapsed ? 'calc(100% - 40px)' : requestPaneSize" :disabled="responseCollapsed" :resize-trigger-size="responseCollapsed ? 0 : 6" :min="0.25" :max="0.85" @update:size="requestPaneSize = $event">
        <template #resize-trigger><div class="pane-divider horizontal" role="separator" aria-label="调整请求与响应高度" aria-orientation="horizontal" tabindex="0" title="拖动调整高度，双击恢复默认" @dblclick="requestPaneSize = 0.6" @keydown.up.prevent="requestPaneSize = Math.max(0.25, Number(requestPaneSize) - 0.02)" @keydown.down.prevent="requestPaneSize = Math.min(0.85, Number(requestPaneSize) + 0.02)"/></template>
        <template #1>
        <section class="request-editor" :class="{ 'script-layout': editorTab === 'scripts', 'response-collapsed': responseCollapsed }">
          <div class="request-heading"><div class="title-input"><FileJson :size="19"/><input v-model="current.request.name" aria-label="请求名称" placeholder="请求名称"/></div><div class="request-actions"><NSelect v-model:value="current.request.folder" size="small" filterable aria-label="所属集合" :options="[...workspace.folders.map(folder => ({ label: folderPath(workspace, folder), value: folder })), ...(!workspace.folders.includes(current.request.folder) ? [{ label: '默认集合', value: current.request.folder }] : [])]"/><button class="icon-button" title="复制为新请求" @click="openRequest({ ...clone(current.request), id: randomId(), name: current.request.name + ' 副本' })"><Copy :size="15"/></button><button class="icon-button" title="删除请求" :disabled="!!current.running" @click="deleteRequest"><Trash2 :size="15"/></button><NButton size="small" :disabled="!ready || !!fatal || saving" :loading="saving" @click="saveRequest"><template #icon><Check :size="14"/></template>保存 <kbd>⌘S</kbd></NButton></div></div>
          <div class="url-bar"><NSelect class="method-select" v-model:value="current.request.method" aria-label="HTTP 方法" :options="['GET', 'POST', 'PUT', 'PATCH', 'DELETE', 'HEAD', 'OPTIONS', 'TRACE'].map(value => ({ label: value, value }))"/><input v-model="current.request.url" aria-label="请求 URL" placeholder="https://api.example.com/v1/users 或 {{baseUrl}}/users" spellcheck="false" @keydown.enter="sendRequest"/><NButton v-if="current.running" type="error" secondary @click="cancel"><template #icon><Square :size="13"/></template>取消</NButton><NButton v-else type="primary" :disabled="!ready || !!fatal" @click="sendRequest"><template #icon><Send :size="15"/></template>发送 <kbd>⌘↵</kbd></NButton></div>
          <nav class="editor-tabs" aria-label="请求配置"><button v-for="item in [{ id: 'params', label: 'Params', count: current.request.query.filter(item => item.enabled && item.key).length }, { id: 'headers', label: 'Headers', count: current.request.headers.filter(item => item.enabled && item.key).length }, { id: 'body', label: 'Body', count: 0 }, { id: 'auth', label: 'Auth', count: 0 }, { id: 'scripts', label: '脚本', count: 0 }, { id: 'settings', label: '设置', count: 0 }]" :key="item.id" :class="{ active: editorTab === item.id }" @click="editorTab = item.id">{{ item.label }}<span v-if="item.count" class="count">{{ item.count }}</span><span v-if="item.id === 'body' && current.request.bodyKind !== 'none'" class="tiny-dot"></span><span v-if="item.id === 'auth' && current.request.auth.kind !== 'none'" class="tiny-dot"></span><span v-if="item.id === 'scripts' && current.request.scriptsEnabled" class="tiny-dot"></span></button><button class="curl-action" title="生成当前请求的可执行 cURL 脚本" :disabled="generatingCurl" @click="generateCurl"><Code2 :size="15"/> cURL</button></nav>
          <div class="editor-content" :class="{ 'body-content': editorTab === 'body' }">
            <ScriptEditor v-if="editorTab === 'scripts'" ref="scriptEditor" v-model="current.request" :workspace="workspace" @copy="copyResponse" @choose="openLibrary" @collect="step => openLibrary(undefined, step)"/>
            <template v-if="editorTab === 'params'"><div class="section-caption">Query Parameters <span v-pre>使用 {{变量名}} 引用环境变量</span></div><PairEditor v-model="current.request.query" secrets @error="notify"/></template>
            <template v-if="editorTab === 'headers'"><div class="section-caption">Request Headers <span>常见认证字段自动安全存储</span></div><PairEditor v-model="current.request.headers" secrets @error="notify"/></template>
            <template v-if="editorTab === 'body'">
              <div class="body-types"><NRadioGroup v-model:value="current.request.bodyKind" size="small" name="body-kind" aria-label="请求体类型"><NRadioButton v-for="kind in ['none', 'json', 'text', 'form', 'multipart']" :key="kind" :value="kind">{{ { none: '无', json: 'JSON', text: '文本', form: 'URL Encoded', multipart: 'Multipart' }[kind] }}</NRadioButton></NRadioGroup></div>
              <PayloadEditor v-if="['json', 'text'].includes(current.request.bodyKind)" :key="current.request.id" v-model="current.request.body" :kind="current.request.bodyKind"/>
              <PairEditor v-else-if="['form', 'multipart'].includes(current.request.bodyKind)" v-model="current.request.form" :files="current.request.bodyKind === 'multipart'" secrets @error="notify"/>
              <div v-else class="inline-empty">此请求不携带请求体。</div>
            </template>
            <div v-if="editorTab === 'auth'" class="auth-form">
              <label>认证方式<NSelect v-model:value="current.request.auth.kind" aria-label="认证方式" :options="[{ label: 'No Auth', value: 'none' }, { label: 'Bearer Token', value: 'bearer' }, { label: 'Basic Auth', value: 'basic' }, { label: 'API Key', value: 'apiKey' }]"/></label>
              <label v-if="current.request.auth.kind === 'bearer'">Token<NInput v-model:value="current.request.auth.token" type="password" placeholder="Token 或环境变量" :input-props="{ 'aria-label': 'Token' }"/></label>
              <template v-if="current.request.auth.kind === 'basic'"><label>用户名<NInput v-model:value="current.request.auth.username" :input-props="{ 'aria-label': '用户名' }"/></label><label>密码<NInput v-model:value="current.request.auth.password" type="password" :input-props="{ 'aria-label': '密码' }"/></label></template>
              <template v-if="current.request.auth.kind === 'apiKey'"><label>Key<NInput v-model:value="current.request.auth.key" :input-props="{ 'aria-label': 'API Key 名称' }"/></label><label>Value<NInput v-model:value="current.request.auth.value" type="password" :input-props="{ 'aria-label': 'API Key 值' }"/></label><label>位置<NSelect v-model:value="current.request.auth.location" aria-label="API Key 位置" :options="[{ label: 'Header', value: 'header' }, { label: 'Query', value: 'query' }]"/></label></template>
              <p class="hint"><ShieldCheck :size="14"/> Token、密码与 API Key 使用 macOS 钥匙串保存。请勿在 URL 或请求体中硬编码密钥。</p>
            </div>
            <div v-if="editorTab === 'settings'" class="auth-form"><label>超时（秒）<NInputNumber :value="current.request.timeout" :min="1" :max="300" :precision="0" :input-props="{ 'aria-label': '超时（秒）' }" @update:value="value => current && (current.request.timeout = value ?? 30)"/></label><label class="checkbox-label"><NSwitch v-model:value="current.request.redirects" size="small" aria-label="自动跟随重定向"/> 自动跟随重定向（最多 10 次）</label><label>接口说明<NInput v-model:value="current.request.description" type="textarea" :autosize="{ minRows: 3, maxRows: 6 }" :input-props="{ 'aria-label': '接口说明' }"/></label><p class="hint">TLS 证书严格校验 · 使用系统代理 · 不自动管理 Cookie · 暂不支持客户端证书与自定义 CA</p></div>
          </div>
        </section>
        </template>
        <template #2>
        <section class="response-panel" :class="{ collapsed: responseCollapsed }">
          <header class="response-heading"><div><button class="response-toggle" :aria-expanded="!responseCollapsed" aria-controls="response-content" :title="responseCollapsed ? '展开响应' : '折叠响应'" @click="current.responseCollapsed = !responseCollapsed"><ChevronRight v-if="responseCollapsed" :size="15"/><ChevronDown v-else :size="15"/><strong>响应</strong></button><LoaderCircle v-if="current.running" :size="14" class="spin"/></div><nav v-if="current.response && !responseCollapsed" class="response-tabs"><button :class="{ active: responseTab === 'body' }" @click="responseTab = 'body'">Body</button><button :class="{ active: responseTab === 'cookies' }" @click="responseTab = 'cookies'">Cookie <span>{{ current.response.headers.filter(([name]) => name.toLowerCase() === 'set-cookie').length }}</span></button><button :class="{ active: responseTab === 'headers' }" @click="responseTab = 'headers'">Headers <span>{{ current.response.headers.length }}</span></button><button :class="{ active: responseTab === 'scripts' }" @click="responseTab = 'scripts'">控制台 <span>{{ 1 + (current.response.scripts?.reduce((count, report) => count + report.logs.length + report.assertions.length + (report.error ? 1 : 0), 0) ?? 0) }}</span></button><button :class="{ active: responseTab === 'actual' }" @click="responseTab = 'actual'">实际请求</button></nav><div v-if="current.response" class="response-metrics"><span class="response-status" :class="{ bad: current.response.status >= 400 }"><span class="status-dot"></span>{{ current.response.status }}</span><span>{{ current.response.elapsed }} ms</span><span>{{ byteSize(current.response.size) }}</span><button class="icon-button" title="另存原始响应" @click="downloadResponse"><ArrowDownToLine :size="15"/></button></div><span v-else class="muted small">{{ current.running ? '正在连接并接收响应…' : current.error ? '请求未完成' : '等待发送请求' }}</span></header>
          <div id="response-content" v-show="!responseCollapsed" class="response-content">
          <div v-if="current.progress?.length && (!current.response || responseTab === 'scripts')" class="action-progress" :class="{ live: current.running && !current.response }">
            <strong>{{ current.running ? '正在执行' : '操作记录' }} · 最近 100 条 · 报文预览可能含敏感信息</strong>
            <details v-for="event in current.progress" :key="event.sequence">
              <summary>{{ event.phase === 'pre' ? '前置' : '后置' }} · {{ event.name }} <span v-if="event.attempt"> · 第 {{ event.attempt }} 次</span> · {{ event.elapsed }} ms <span v-if="event.status"> · HTTP {{ event.status }}</span> · {{ event.message }}</summary>
              <pre v-if="event.request">{{ event.request }}</pre><pre v-if="event.response">{{ event.response }}</pre>
            </details>
          </div>
          <div v-if="current.error" class="error-message" role="alert"><strong>请求未完成</strong><p>{{ current.error }}</p><small>取消或超时不代表服务端已停止处理；写操作请先核对服务端状态。</small></div>
          <template v-if="current.response">
            <ResponseDetails :key="current.response.id" :response="current.response" :tab="responseTab" @copy="copyResponse"/>
            <div v-if="responseTab === 'scripts'" class="response-scroll script-report"><p class="console-summary">HTTP {{ current.response.status }} · {{ current.response.elapsed }} ms · {{ byteSize(current.response.size) }}<span v-if="current.response.actualRequest"> · {{ current.response.actualRequest.method }} {{ current.response.actualRequest.url }}</span></p><p v-if="!current.response.scripts?.length" class="hint">本次未执行脚本，或正在查看历史（日志仅当前会话保留）。</p><section v-for="(report, reportIndex) in current.response.scripts" :key="reportIndex"><h3>{{ report.phase === 'pre' ? '前置执行' : '后置执行' }}<span v-if="report.name"> · {{ report.name }}</span></h3><p v-if="report.error" class="error-text">HTTP 已完成；脚本失败：{{ report.error }}。后续脚本已停止，请核对结果，不要直接重发写操作。</p><p v-for="(assertion, index) in report.assertions" :key="index" :class="assertion.passed ? 'assert-pass' : 'error-text'">{{ assertion.passed ? '✓' : '✕' }} {{ assertion.name }}</p><pre v-for="(log, index) in report.logs" :key="index">{{ log }}</pre><p v-if="!report.error && !report.assertions.length && !report.logs.length" class="hint">执行完成</p></section></div>
            <div v-if="responseTab === 'scripts' && current.response.scriptVariables?.length" class="extracted-variables"><span>提取 {{ current.response.scriptVariables.length }} 个变量 · 后置成功后自动保存到运行环境个人覆盖</span><button class="button" :disabled="saving || !!current.running" @click="applyScriptVariables()">保存到个人覆盖</button><div v-for="variable in current.response.scriptVariables" :key="variable.key" class="extracted-variable"><strong>{{ variable.key }}</strong><code>{{ variable.secret ? '[敏感值已隐藏]' : variable.value }}</code></div></div>
            <div v-if="responseTab === 'headers'" class="response-scroll"><table class="response-headers"><tbody><tr v-for="([key, value], index) in current.response.headers" :key="index"><th>{{ key }}</th><td>{{ value }}</td></tr></tbody></table></div>
            <template v-if="responseTab === 'body'">
              <div v-if="current.response.truncated" class="limit-banner">仅预览前 256 KiB，完整内容已缓存在本机。可另存原始响应。</div>
              <div v-if="current.response.binary" class="response-empty"><FileJson :size="32"/><h3>二进制响应</h3><p>{{ byteSize(current.response.size) }} · 请另存文件后查看</p><button class="button" @click="downloadResponse">另存原始响应</button></div>
              <PayloadViewer v-else :key="current.response.id" :source="current.response.preview" :truncated="current.response.truncated" :active="!responseCollapsed" @copy="copyResponse"/>
            </template>
          </template>
          <div v-else-if="!current.error && !current.progress?.length" class="response-empty"><div class="empty-orbit"><ArrowUpRight :size="32"/></div><h3>{{ current.running ? '请求正在路上' : '准备好，发出第一个请求' }}</h3><p>{{ current.running ? '响应流式接收，完成后将在这里展示。' : '输入接口地址，点击发送，在这里查看响应。' }}</p><div v-if="!current.running" class="shortcut"><kbd>⌘</kbd><kbd>↵</kbd><span>发送请求</span></div></div>
          </div>
        </section>
        </template>
        </NSplit>
      </template>
      <div v-else class="response-empty welcome"><img :src="appLogo" alt="SmartAPI" width="64" height="64"/><h2>少一点负担，多一点专注。</h2><p>你的本地 API 调试工作台。</p><button class="button send" @click="addRequest()"><Plus :size="16"/> 新建请求</button></div>
      <footer class="statusbar"><span><span class="status-dot"></span> {{ desktop ? '本地模式' : '界面预览' }}</span><span>{{ workspace.requests.length }} 个接口 <span class="status-divider">|</span> {{ tabs.length }} 个标签</span><span class="flex-spacer"></span><span>Rust 驱动 <span class="status-divider">·</span> 为专注而轻</span></footer>
    </main>
  </div>

  <NModal :show="!!modal" preset="card" class="workspace-modal" :class="{ 'environment-modal': modal === 'environment' }" :style="{ width: ['environment', 'import', 'curl', 'library'].includes(modal) ? '960px' : '560px' }" :title="{ library: '脚本库', curl: '生成 cURL 脚本', folder: '目录设置', environment: '环境与变量', import: '导入接口', settings: '设置与备份', help: '轻量，但不将就。' }[modal]" :mask-closable="false" :closable="!libraryDraft" :close-on-esc="!question && !libraryDraft" @update:show="value => { if (!value) modal = '' }">
    <ScriptLibrary v-if="modal === 'library'" v-model:draft="libraryDraft" :entries="workspace.scriptLibrary ?? []" :phase="libraryPhase" :saving="saving" :persist="saveLibrary" @choose="chooseScript" @close="modal = ''"/>
    <div v-if="modal === 'environment' && envId === 'global'" class="project-defaults"><label>新请求默认超时 <NInputNumber :value="envDraft.defaultTimeout" :min="1" :max="300" :precision="0" :input-props="{ 'aria-label': '项目默认超时' }" @update:value="value => envDraft.defaultTimeout = value ?? 30"/> 秒</label><label><NSwitch v-model:value="envDraft.defaultRedirects" size="small" aria-label="新请求默认跟随重定向"/> 新请求默认跟随重定向</label></div>
    <form v-if="modal === 'folder'" class="auth-form" @submit.prevent="saveFolder"><label>目录名称<NInput v-model:value="folderDraft.name" :maxlength="80" :input-props="{ required: true, 'aria-label': '目录名称' }"/></label><label>父目录<NSelect v-model:value="folderDraft.parent" filterable aria-label="父目录" :options="[{ label: '项目根目录', value: '' }, ...workspace.folders.filter(id => !descendants(workspace, folderDraft.id).includes(id)).map(id => ({ label: folderPath(workspace, id), value: id }))]"/></label><div v-if="folderDraft.id" class="backup-actions"><NButton :disabled="saving" @click="reorderFolder(-1)">同级上移</NButton><NButton :disabled="saving" @click="reorderFolder(1)">同级下移</NButton></div><footer><span class="hint">重命名和移动保留目录及请求标识。</span><NButton type="primary" attr-type="submit" :loading="saving">保存目录</NButton></footer></form>
    <template v-if="modal === 'environment'">
      <p class="modal-intro">变量优先级：项目默认 → 当前环境 → 个人覆盖 → 脚本临时变量。敏感值存储于钥匙串。</p>
      <div class="env-layout">
        <nav aria-label="环境列表">
          <NButton :type="envId === 'global' ? 'primary' : 'default'" :quaternary="envId !== 'global'" :secondary="envId === 'global'" @click="envId = 'global'">项目默认变量</NButton>
          <NButton v-for="env in envDraft.environments" :key="env.id" :title="env.name" :type="envId === env.id ? 'primary' : 'default'" :quaternary="envId !== env.id" :secondary="envId === env.id" @click="envId = env.id">{{ env.name }}</NButton>
          <NButton class="env-create" dashed @click="addEnvironment"><template #icon><Plus :size="14"/></template>新建环境</NButton>
        </nav>
        <div class="env-editor">
          <div v-if="envId !== 'global'" class="env-name"><NInput v-if="envDraft.environments.find(env => env.id === envId)" v-model:value="envDraft.environments.find(env => env.id === envId)!.name" :input-props="{ 'aria-label': '环境名称' }"/><NButton quaternary circle title="删除环境" aria-label="删除环境" @click="removeEnvironment"><template #icon><Trash2 :size="15"/></template></NButton></div>
          <NRadioGroup v-if="envId !== 'global'" v-model:value="envLayer" size="small" class="env-layer-tabs" aria-label="变量层级"><NRadioButton value="variables">环境值</NRadioButton><NRadioButton value="overrides">个人覆盖</NRadioButton></NRadioGroup>
          <PairEditor :key="`${envId}:${envLayer}`" :model-value="selectedEnv" secrets @update:model-value="value => { if (envId === 'global') envDraft.globals = value; else envDraft.environments.find(env => env.id === envId)![envLayer] = value }" @error="notify"/>
          <details class="variable-sources"><summary>变量生效来源（{{ variableSources.length }}）</summary><p v-for="item in variableSources" :key="item.key"><code>{{ item.key }}</code><span>{{ item.source }}</span></p></details>
        </div>
      </div>
      <footer><span class="hint">保存后生效，关闭不保存。</span><NButton type="primary" :loading="saving" @click="saveEnvironments">保存配置</NButton></footer>
    </template>
    <template v-if="modal === 'import'"><div class="import-types"><button :class="{ active: importMode === 'openapi' }" @click="importMode = 'openapi'; importResult = undefined">OpenAPI 3.0 / 3.1</button><button :class="{ active: importMode === 'postman' }" @click="importMode = 'postman'; importResult = undefined">Postman 2.0 / 2.1</button><button :class="{ active: importMode === 'curl' }" @click="importMode = 'curl'; importResult = undefined">cURL</button><div class="flex-spacer"></div><button class="text-button" :disabled="!desktop" @click="selectImportFile"><ArrowUpFromLine :size="14"/> 选择文件</button></div><textarea v-model="importText" class="import-editor" :placeholder="importMode === 'curl' ? `curl 'https://api.example.com/users'` : importMode === 'postman' ? '粘贴 Postman Collection JSON…' : '粘贴 OpenAPI JSON 或 YAML…'" aria-label="导入内容" spellcheck="false" @input="importResult = undefined"></textarea><p v-if="importError" class="error-text" role="alert">{{ importError }}</p><div v-if="importResult" class="import-report"><strong><Check :size="15"/> 可导入 {{ importResult.requests.length }} 个请求</strong><ul><li v-for="warning in importResult.warnings" :key="warning">{{ warning }}</li></ul><div class="import-summary"><span v-for="request in importResult.requests.slice(0, 8)" :key="request.id">{{ request.method }} {{ request.name }}</span><span v-if="importResult.requests.length > 8">… 以及其他 {{ importResult.requests.length - 8 }} 个请求</span></div></div><footer><span class="hint">不执行 shell 命令 · 最多 10 MiB · 导入前显示兼容报告</span><button v-if="!importResult" class="button send" @click="previewImport">解析预览</button><button v-else class="button send" :disabled="saving" @click="applyImport">确认导入</button></footer></template>
    <template v-if="modal === 'curl' && curlPreview"><p class="modal-intro">基于生成时的请求和环境配置，包含认证值。生成不会发送请求或执行前后置 JavaScript。</p><textarea class="import-editor" :value="curlPreview.source" readonly aria-label="cURL 脚本预览" spellcheck="false"/><footer><span class="hint">导出后可在终端运行 ./request.sh</span><button class="button" @click="copyResponse(curlPreview.source)">复制脚本</button><button class="button send" @click="exportCurlScript">导出 .sh</button></footer></template>
    <template v-if="modal === 'settings'"><div class="settings-card"><ShieldCheck :size="22"/><div><h3>本地优先，数据由你掌握</h3><p>接口与环境保存在 SQLite；敏感配置保存在 macOS 钥匙串。历史和响应缓存在本机，可能含服务端返回的敏感信息。</p></div></div><div class="settings-grid"><span>单次响应上限</span><strong>100 MiB</strong><span>响应预览上限</span><strong>256 KiB</strong><span>历史保留</span><strong>200 条 / 500 MiB</strong><span>并发请求</span><strong>最多 4 个</strong></div><div class="backup-actions"><button class="button" @click="exportBackup"><ArrowUpFromLine :size="16"/> 导出备份</button><button class="button" @click="restoreBackup"><ArrowDownToLine :size="16"/> 恢复备份</button></div><div class="documentation-actions"><strong><FileText :size="16"/> 生成接口文档</strong><span>按集合分组，包含参数说明、默认值、备注和请求体示例；认证值与敏感字段会隐藏。</span><div><button class="button" @click="exportDocumentation('html')">导出 HTML</button><button class="button" @click="exportDocumentation('markdown')">导出 Markdown</button></div></div><p class="hint">备份不含历史响应。敏感值默认清空；自由文本中的密钥需自行检查。恢复会替换当前集合与环境。</p></template>
    <template v-if="modal === 'help'"><p class="modal-intro">SmartAPI 是一个面向个人开发者的本地 API 客户端。</p><ol class="help-steps"><li>选择项目，新建请求或导入 OpenAPI / cURL。</li><li v-pre>在环境中配置 baseUrl、token 等变量，用 {{变量名}} 引用。</li><li>在「脚本」中填写前置和后置 JavaScript，勾选启用。</li><li>按 ⌘↵ 发送，查看响应与执行报告；提取变量可手动写回运行环境。</li><li>按 ⌘S 保存定义；在历史中复用请求和查看缓存响应。</li></ol><p class="hint">脚本提供 api.variables、api.request、api.response、api.test 和 console.log；仅支持同步执行，不兼容完整 Postman pm API。暂不包含 WebSocket、SSE、Mock、OAuth 授权流程或团队同步。</p><p class="hint">响应仅作为文本展示，不执行 HTML。截断或二进制响应不能由脚本读取为完整文本。</p></template>
  </NModal>
  <NModal :show="!!question" preset="card" class="workspace-modal confirm-modal" :title="question?.title" :mask-closable="false" @update:show="value => { if (!value) answer(null) }"><form v-if="question" @submit.prevent="answer(question.input ? question.value : 'yes')"><p>{{ question.description }}</p><NInput v-if="question.input" v-model:value="question.value" autofocus :input-props="{ 'aria-label': '名称' }"/><footer><NButton @click="answer(null)">取消</NButton><NButton :type="question.danger ? 'error' : 'primary'" :disabled="question.input && !question.value.trim()" attr-type="submit">确认</NButton></footer></form></NModal>
  <div v-if="toast" class="toast" role="status"><Check :size="16"/>{{ toast }}<button class="icon-button" title="关闭通知" @click="toast = ''"><X :size="14"/></button></div>
  </NConfigProvider>
</template>
