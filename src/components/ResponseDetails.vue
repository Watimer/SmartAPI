<script setup lang="ts">
import { computed, ref } from 'vue'
import type { ResponseData } from '../types'
import { cookies, requestCode, validateResponse } from '../response'
import { Copy } from 'lucide-vue-next'
import { formatJson } from '../payload'
import RequestCodeViewer from './RequestCodeViewer.vue'
const props = defineProps<{ response: ResponseData; tab: string }>()
const emit = defineEmits<{ copy: [string] }>()
const enabled = ref(false), expected = ref(200), language = ref('Shell')
const cookieRows = computed(() => cookies(props.response.headers))
const passed = computed(() => validateResponse(props.response, expected.value))
const code = computed(() => props.response.actualRequest ? requestCode(props.response.actualRequest, language.value) : '')
const prettyBody = ref(false)
const contentType = computed(() => props.response.actualRequest?.headers.find(([name]) => name.toLowerCase() === 'content-type')?.[1] ?? '')
const body = computed(() => {
  const raw = props.response.actualRequest?.body ?? ''
  if (!prettyBody.value) return raw
  try { return formatJson(raw, 'pretty') } catch { return raw }
})
const jsonBody = computed(() => { try { formatJson(props.response.actualRequest?.body ?? '', 'pretty'); return true } catch { return false } })
const variant = computed(() => ({ Shell: 'cURL', JavaScript: 'Fetch', Python: 'urllib3', HTTP: 'HTTP/1.1' })[language.value])
</script>

<template>
  <Teleport to=".response-heading"><div class="response-validation" title="校验期望状态码与本次脚本断言"><label><input v-model="enabled" type="checkbox"/> 校验响应</label><template v-if="enabled"><input v-model.number="expected" type="number" min="100" max="599" aria-label="期望状态码"/><span :class="passed ? 'assert-pass' : 'error-text'">{{ passed ? '✓ 通过' : '✕ 未通过' }}</span></template></div></Teleport>
  <div v-if="tab === 'cookies'" class="response-scroll response-detail">
    <p class="hint">本次最终响应的 Set-Cookie；仅展示，不自动保存或随下次请求发送。</p>
    <p v-if="!cookieRows.length" class="hint">响应未返回 Cookie。</p>
    <table v-else class="detail-table"><thead><tr><th>名称</th><th>值</th><th>Domain / Path</th><th>过期与安全属性</th></tr></thead><tbody><tr v-for="(cookie, index) in cookieRows" :key="index"><td>{{ cookie.name }}</td><td>{{ cookie.value }}</td><td>{{ cookie.attributes.domain || '当前主机' }}<br/>{{ cookie.attributes.path || '未指定' }}</td><td>{{ Object.entries(cookie.attributes).filter(([key]) => !['domain', 'path'].includes(key)).map(([key, value]) => `${key}=${value}`).join('; ') || '—' }}</td></tr></tbody></table>
  </div>
  <div v-if="tab === 'actual'" class="response-scroll response-detail actual-detail">
    <template v-if="response.actualRequest">
      <h4 class="actual-section-heading">请求 URL:</h4>
      <div class="actual-url"><strong :class="response.actualRequest.method.toLowerCase()">{{ response.actualRequest.method }}</strong><code>{{ response.actualRequest.url }}</code><button class="icon-button" title="复制请求 URL" @click="emit('copy', response.actualRequest!.url)"><Copy :size="15"/></button></div>
      <p v-if="response.actualRequest.finalUrl !== response.actualRequest.url" class="hint">最终响应地址：{{ response.actualRequest.finalUrl }}</p>
      <h4 class="actual-section-heading">Header:</h4>
      <table class="detail-table actual-headers"><thead><tr><th>名称</th><th>值</th></tr></thead><tbody><tr v-for="([name, value], index) in response.actualRequest.headers" :key="index"><td>{{ name }}</td><td>{{ value }}</td></tr><tr v-if="!response.actualRequest.headers.length"><td colspan="2" class="hint">无显式请求头</td></tr></tbody></table>
      <h4 class="actual-section-heading actual-body-heading">Body <span v-if="contentType" class="content-type-badge">{{ contentType }}</span><span class="flex-spacer"></span><button v-if="jsonBody" class="text-button" :aria-pressed="prettyBody" @click="prettyBody = !prettyBody">{{ prettyBody ? '原文' : '格式化' }}</button><button v-if="response.actualRequest.body !== null" class="icon-button" title="复制实际请求正文" @click="emit('copy', body)"><Copy :size="15"/></button></h4><p v-if="response.actualRequest.bodyUnavailable" class="hint">流式上传或超过 256 KiB 的请求体不保留完整正文。</p><pre v-else-if="response.actualRequest.body !== null" class="actual-body" aria-label="实际请求正文">{{ body || '（请求体为空）' }}</pre><p v-else class="hint">无请求体</p>
      <h4 class="actual-section-heading">请求代码</h4><section class="request-code-card"><nav class="request-code-languages" aria-label="请求代码语言"><button v-for="item in ['Shell', 'JavaScript', 'Python', 'HTTP']" :key="item" :class="{ active: language === item }" :aria-pressed="language === item" @click="language = item">{{ item }}</button></nav><div class="request-code-variants"><span>{{ variant }}</span></div><RequestCodeViewer :source="code" :disabled="response.actualRequest.bodyUnavailable" @copy="emit('copy', $event)"/></section>
      <details class="actual-notes"><summary>快照与代码说明</summary><p>前置脚本与变量解析后的首跳请求快照，仅本次会话保留。Header 为发送前构建值，不包含传输层随后补充的默认头；不是逐跳抓包。</p><p>代码包含实际认证值；各语言的代理、重定向和自动请求头行为可能不同。Python 依赖 urllib3。</p></details>
    </template>
    <p v-else class="hint">该历史记录没有实际请求快照。重新发送后可查看；不会用当前编辑内容替代历史请求。</p>
  </div>
</template>
