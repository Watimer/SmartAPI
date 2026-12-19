<script setup lang="ts">
import { computed, ref } from 'vue'
import { Copy, WandSparkles, WrapText } from 'lucide-vue-next'
import { formatJson, highlightJson, type PayloadMode } from '../payload'

const props = withDefaults(defineProps<{ source: string; truncated: boolean; active?: boolean }>(), { active: true })
const emit = defineEmits<{ copy: [string] }>()
const mode = ref<PayloadMode>('pretty'), wrap = ref(false), search = ref('')
const presentation = computed(() => {
  if (!props.active) return { text: '', error: '' }
  if (!props.source || props.truncated || mode.value === 'raw') return { text: props.source, error: '' }
  try { return { text: formatJson(props.source, mode.value), error: '' } }
  catch { return { text: props.source, error: '此报文不是可格式化的 JSON，已保留原文。' } }
})
const json = computed(() => { if (!props.active || props.truncated) return false; try { JSON.parse(props.source); return true } catch { return false } })
const tokens = computed(() => !props.active ? [] : json.value ? highlightJson(presentation.value.text) : [{ value: presentation.value.text, kind: 'plain' }])
const lineNumbers = computed(() => Array.from({ length: Math.min(presentation.value.text.split('\n').length, 10000) }, (_, index) => index + 1).join('\n'))
const searchCount = computed(() => {
  const query = search.value.trim().toLocaleLowerCase()
  const source = presentation.value.text.toLocaleLowerCase()
  if (!query) return 0
  let count = 0, offset = 0
  while ((offset = source.indexOf(query, offset)) >= 0) { count++; offset += query.length }
  return count
})
function findNext() {
  const query = search.value.trim()
  if (!query) return
  const finder = (window as Window & { find?: (text: string, caseSensitive?: boolean, backwards?: boolean, wrapAround?: boolean) => boolean }).find
  finder?.(query, false, false, true)
}
</script>

<template>
  <div class="payload-viewer">
    <div class="payload-toolbar">
      <span class="code-language">{{ json ? 'JSON' : 'TEXT' }}</span>
      <div class="segmented-control" aria-label="响应报文显示方式">
        <button :class="{ active: mode === 'pretty' && !truncated }" :aria-pressed="mode === 'pretty' && !truncated" :disabled="truncated" @click="mode = 'pretty'">美化</button>
        <button :class="{ active: mode === 'raw' || truncated }" :aria-pressed="mode === 'raw' || truncated" @click="mode = 'raw'">原文</button>
        <button :class="{ active: mode === 'compact' && !truncated }" :aria-pressed="mode === 'compact' && !truncated" :disabled="truncated" @click="mode = 'compact'">紧凑</button>
      </div>
      <span class="flex-spacer"></span>
      <button class="payload-format" aria-label="格式化响应报文" :title="truncated ? '响应已截断，不能格式化' : '格式化 JSON 响应显示与复制内容（4 空格），保留原始响应'" :disabled="truncated || !source.trim()" @click="mode = 'pretty'"><WandSparkles :size="14"/>格式化</button>
      <button class="icon-button" :class="{ selected: wrap }" :aria-pressed="wrap" title="自动换行" @click="wrap = !wrap"><WrapText :size="15"/></button>
      <div class="payload-search"><input v-model="search" aria-label="搜索响应内容" placeholder="搜索" @keydown.enter.prevent="findNext"/><span v-if="search">{{ searchCount }} 处</span></div>
      <button class="code-action" @click="emit('copy', presentation.text)"><Copy :size="13"/> 复制</button>
    </div>
    <div v-if="presentation.error" class="payload-notice">{{ presentation.error }}</div>
    <div class="code-surface readonly" :class="{ wrapped: wrap }">
      <pre v-if="!wrap" class="line-gutter" aria-hidden="true">{{ lineNumbers }}</pre>
      <pre class="response-code" aria-label="响应报文"><code><span v-for="(token, index) in tokens" :key="index" :class="`syntax-${token.kind}`">{{ token.value }}</span>{{ source ? '' : '（响应体为空）' }}</code></pre>
    </div>
  </div>
</template>
