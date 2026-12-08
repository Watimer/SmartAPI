<script setup lang="ts">
import { computed } from 'vue'
import { Copy } from 'lucide-vue-next'
const props = defineProps<{ source: string; disabled?: boolean }>()
const emit = defineEmits<{ copy: [string] }>()
const lines = computed(() => props.source.split('\n').map(line => line.split(/("(?:\\.|[^"\\])*"|'[^']*'|--[\w-]+)/g).filter(Boolean).map(value => ({ value, kind: value.startsWith('"') || value.startsWith("'") ? 'literal' : value.startsWith('--') ? 'option' : 'plain' }))))
</script>

<template>
  <div class="request-code-viewer">
    <button class="icon-button snippet-copy" title="复制请求代码" :disabled="disabled" @click="emit('copy', source)"><Copy :size="15"/></button>
    <div class="snippet-scroll" tabindex="0" aria-label="请求代码预览"><div v-for="(line, index) in lines" :key="index" class="snippet-line"><span class="snippet-number" aria-hidden="true">{{ index + 1 }}</span><code><span v-for="(token, tokenIndex) in line" :key="tokenIndex" :class="`snippet-${token.kind}`">{{ token.value }}</span>{{ line.length ? '' : '\n' }}</code></div></div>
  </div>
</template>
