<script setup lang="ts">
import { computed, nextTick, ref, watch } from 'vue'
import { Copy, Undo2, WandSparkles, WrapText } from 'lucide-vue-next'
import { formatJson, highlightJson, type PayloadMode } from '../payload'

const props = defineProps<{ modelValue: string; kind: string; label?: string }>()
const emit = defineEmits<{ 'update:modelValue': [string] }>()
const error = ref(''), previous = ref<{ before: string; after: string }>()
const gutter = ref<HTMLElement>()
const highlight = ref<HTMLElement>(), editor = ref<HTMLTextAreaElement>()
const draft = ref(''), mode = ref<PayloadMode>('pretty'), wrap = ref(false), copied = ref(false)
const json = computed(() => { if (props.kind === 'json') return true; try { JSON.parse(props.modelValue); return true } catch { return false } })
const lines = computed(() => draft.value.split('\n').length)
const tokens = computed(() => json.value ? highlightJson(draft.value) : [{ value: draft.value, kind: 'plain' }])
const lineNumbers = computed(() => Array.from({ length: Math.min(lines.value, 10000) }, (_, index) => index + 1).join('\n'))
function present(source: string) {
  error.value = ''; copied.value = false
  if (!source.trim() || !json.value || mode.value === 'raw') { draft.value = source; return }
  try {
    draft.value = formatJson(source, mode.value)
  } catch (reason) { draft.value = source; error.value = (reason as Error).message }
}
function selectMode(value: PayloadMode) { mode.value = value; present(props.modelValue); void nextTick(syncScroll) }
function formatBody() {
  try {
    const before = props.modelValue, after = formatJson(before, 'pretty')
    mode.value = 'pretty'; error.value = ''; copied.value = false; draft.value = after
    if (before !== after) { previous.value = { before, after }; emit('update:modelValue', after) }
    void nextTick(syncScroll)
  } catch (reason) { error.value = (reason as Error).message }
}
function edit(event: Event) {
  error.value = ''; copied.value = false
  const after = (event.target as HTMLTextAreaElement).value
  previous.value = { before: props.modelValue, after }
  draft.value = after; emit('update:modelValue', after)
  void nextTick(syncScroll)
}
function syncScroll() {
  if (!editor.value) return
  if (gutter.value) gutter.value.scrollTop = editor.value.scrollTop
  if (highlight.value) { highlight.value.scrollTop = editor.value.scrollTop; highlight.value.scrollLeft = editor.value.scrollLeft }
}
function undo() { if (previous.value) { const before = previous.value.before; present(before); emit('update:modelValue', before) }; previous.value = undefined }
async function copy() {
  try { await navigator.clipboard.writeText(draft.value); copied.value = true }
  catch { error.value = '复制失败，请选中文本后使用 ⌘C 复制。' }
}
watch(() => props.modelValue, value => { if (value !== draft.value) { present(value); previous.value = undefined; void nextTick(syncScroll) } }, { immediate: true })
watch(() => props.kind, () => { present(props.modelValue); void nextTick(syncScroll) })
watch(wrap, () => void nextTick(syncScroll))
</script>

<template>
  <div class="payload-editor">
    <div class="payload-toolbar">
      <span class="code-language">{{ json ? 'JSON' : 'TEXT' }}</span>
      <div v-if="json" class="segmented-control" aria-label="请求报文显示方式">
        <button v-for="option in ([['pretty', '美化'], ['raw', '原文'], ['compact', '紧凑']] as const)" :key="option[0]" :class="{ active: mode === option[0] }" :aria-pressed="mode === option[0]" @click="selectMode(option[0])">{{ option[1] }}</button>
      </div>
      <span class="payload-meta">{{ lines }} 行</span>
      <span class="flex-spacer"></span>
      <button class="payload-format" aria-label="格式化请求报文" title="格式化 JSON 请求正文（4 空格），保存请求后持久化" :disabled="!modelValue.trim()" @click="formatBody"><WandSparkles :size="14"/>格式化</button>
      <button class="icon-button" title="撤销上次编辑" :disabled="!previous || modelValue !== previous.after" @click="undo"><Undo2 :size="14"/></button>
      <button class="icon-button" title="自动换行" :class="{ selected: wrap }" :aria-pressed="wrap" @click="wrap = !wrap"><WrapText :size="15"/></button>
      <button class="code-action" @click="copy"><Copy :size="13"/> {{ copied ? '已复制' : '复制' }}</button>
    </div>
    <div v-if="error" class="payload-error" role="alert">{{ error }}</div>
    <div class="code-surface editable" :class="{ 'editor-wrapped': wrap }">
      <pre v-if="!wrap" ref="gutter" class="line-gutter" aria-hidden="true">{{ lineNumbers }}</pre>
      <div class="highlight-editor">
        <pre ref="highlight" class="editor-highlight" aria-hidden="true"><code><span v-for="(token, index) in tokens" :key="index" :class="`syntax-${token.kind}`">{{ token.value }}</span>{{ '\n' }}</code></pre>
        <textarea ref="editor" :value="draft" class="code-editor" :aria-label="label ?? '请求体'" placeholder="在这里输入请求报文…" spellcheck="false" :wrap="wrap ? 'soft' : 'off'" @input="edit" @scroll="syncScroll"></textarea>
      </div>
    </div>
  </div>
</template>
