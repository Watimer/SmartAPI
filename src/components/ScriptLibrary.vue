<script setup lang="ts">
import { computed, ref } from 'vue'
import { NButton, NInput, NPopconfirm } from 'naive-ui'
import { Code2, Library, Plus, Search } from 'lucide-vue-next'
import { validateScriptLibrary, type ScriptPhase } from '../scriptSteps'
import type { LibraryScript } from '../types'

const props = defineProps<{
  entries: LibraryScript[]
  phase?: ScriptPhase
  saving: boolean
  persist: (entries: LibraryScript[]) => Promise<void>
}>()
const emit = defineEmits<{ choose: [LibraryScript]; close: [] }>()
const draft = defineModel<LibraryScript>('draft')
const collecting = !!draft.value
const search = ref(''), selectedId = ref(''), error = ref('')
const filtered = computed(() => {
  const query = search.value.trim().toLowerCase()
  return props.entries.filter(entry => entry.name.toLowerCase().includes(query))
})
const selected = computed(() => filtered.value.find(entry => entry.id === selectedId.value) ?? filtered.value[0])

function edit(entry?: LibraryScript) {
  error.value = ''
  draft.value = entry ? { ...entry } : { id: '', name: '', source: '' }
}
function cancel() {
  draft.value = undefined
  error.value = ''
  if (collecting) emit('close')
}
async function save() {
  if (!draft.value || props.saving) return
  const { id, name, source } = draft.value
  const entry = { id: id || crypto.randomUUID(), name: name.trim(), source }
  const next = id ? props.entries.map(item => item.id === id ? entry : item) : [...props.entries, entry]
  try {
    validateScriptLibrary(next)
    await props.persist(next)
    search.value = ''
    selectedId.value = entry.id
    cancel()
  } catch (reason) { error.value = reason instanceof Error ? reason.message : String(reason) }
}
async function remove(entry: LibraryScript) {
  try {
    await props.persist(props.entries.filter(item => item.id !== entry.id))
    error.value = ''
  } catch (reason) { error.value = String(reason) }
}
</script>

<template>
  <div class="script-library">
    <nav aria-label="项目脚本库">
      <NInput v-model:value="search" :disabled="!!draft || saving" clearable size="small" placeholder="搜索脚本名称" :input-props="{ 'aria-label': '搜索脚本名称' }">
        <template #prefix><Search :size="14"/></template>
      </NInput>
      <div class="library-entries">
        <button v-for="entry in filtered" :key="entry.id" :disabled="!!draft || saving" :title="entry.name"
          :aria-pressed="(draft ? draft.id : selected?.id) === entry.id" @click="selectedId = entry.id">
          <Code2 :size="14"/><span>{{ entry.name }}</span>
        </button>
        <p v-if="!filtered.length" class="hint">{{ entries.length ? '没有匹配的脚本' : '当前项目暂无脚本' }}</p>
      </div>
      <NButton size="small" :disabled="!!draft || saving" @click="edit()"><template #icon><Plus :size="14"/></template>新建库脚本</NButton>
    </nav>
    <div v-if="draft" class="script-source">
      <div class="script-source-toolbar">
        <NInput v-model:value="draft.name" :disabled="saving" autofocus placeholder="脚本名称" :maxlength="80" :input-props="{ 'aria-label': '库脚本名称' }"/>
      </div>
      <textarea v-model="draft.source" :disabled="saving" aria-label="库脚本内容" placeholder="输入 JavaScript" spellcheck="false"/>
    </div>
    <div v-else-if="selected" class="script-source">
      <div class="script-source-toolbar">
        <strong :title="selected.name">{{ selected.name }}</strong>
        <NButton size="small" :disabled="saving" @click="edit(selected)">编辑</NButton>
        <NPopconfirm @positive-click="remove(selected)">
          <template #trigger><NButton size="small" type="error" text :disabled="saving">删除</NButton></template>
          删除此库脚本？已添加到接口的副本会保留。
        </NPopconfirm>
      </div>
      <textarea :key="selected.id" :value="selected.source" aria-label="库脚本预览" readonly spellcheck="false"/>
    </div>
    <div v-else class="library-placeholder">
      <Library :size="28"/>
      <p>{{ entries.length ? '换个名称搜索，或清空搜索条件。' : '新建库脚本，或在接口的脚本编辑器中点击“存入脚本库”。' }}</p>
    </div>
  </div>
  <p v-if="error" class="error-text" role="alert">{{ error }}</p>
  <footer v-if="draft">
    <span class="hint">脚本保存在当前项目中。请用变量引用密钥，避免写入源码。</span>
    <NButton :disabled="saving" @click="cancel">取消</NButton>
    <NButton type="primary" :loading="saving" :disabled="!draft.name.trim() || !draft.source.trim()" @click="save">保存到脚本库</NButton>
  </footer>
  <footer v-else>
    <span class="hint">接口使用独立副本，修改或删除库脚本不会影响已添加的脚本。</span>
    <NButton :disabled="saving" @click="emit('close')">关闭</NButton>
    <NButton v-if="phase" type="primary" :disabled="!selected || saving" @click="selected && emit('choose', selected)">
      {{ phase === 'preScripts' ? '添加到前置脚本' : '添加到后置脚本' }}
    </NButton>
  </footer>
</template>

<style scoped>
.script-library { display: grid; grid-template-columns: 230px minmax(0, 1fr); height: clamp(270px, 56vh, 550px); border: 1px solid var(--line); border-radius: 7px; overflow: hidden; }
nav { display: flex; flex-direction: column; min-height: 0; gap: 10px; padding: 12px; background: #f7f8fa; border-right: 1px solid var(--line); }
.library-entries { flex: 1; overflow: auto; }
.library-entries button { width: 100%; padding: 9px 8px; justify-content: flex-start; border-radius: 5px; }
.library-entries button:hover:not(:disabled) { background: #eef1f5; }
.library-entries button[aria-pressed=true] { background: #e5edf9; color: var(--accent); }
.library-entries span, strong { flex: 1; overflow: hidden; text-align: left; white-space: nowrap; text-overflow: ellipsis; }
.library-placeholder { display: grid; align-content: center; justify-items: center; gap: 12px; color: var(--muted); padding: 20px; font-size: 13px; }
textarea[readonly] { background: #fafbfc; }
.error-text { margin: 12px 0 0; }
</style>
