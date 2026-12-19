<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { NButton, NCheckbox, NDropdown, NInput, NRadioButton, NRadioGroup, NSplit, NSwitch } from 'naive-ui'
import { ArrowDown, ArrowUp, Library, Plus, Trash2, WandSparkles } from 'lucide-vue-next'
import type { ActionKind, ApiRequest, LibraryScript, ScriptStep, Workspace } from '../types'
import { actionNames, appendScript, formatScript, scriptSteps, setScriptSteps, type ScriptPhase } from '../scriptSteps'
import ActionEditor from './ActionEditor.vue'

defineProps<{ workspace: Workspace }>()
const options = [{ key: 'javascript', label: 'JavaScript 脚本' }, ...Object.entries(actionNames).map(([key, label]) => ({ key, label }))]

const emit = defineEmits<{ copy: [string]; choose: [ScriptPhase]; collect: [ScriptStep] }>()
const request = defineModel<ApiRequest>({ required: true })
const phase = ref<ScriptPhase>('preScripts'), selectedId = ref(''), error = ref(''), formatting = ref(false)
const listSize = ref<number | string>('230px')
function resizeList(event: KeyboardEvent, delta: number) {
  const width = (event.currentTarget as HTMLElement).closest('.script-workspace')!.clientWidth - 6
  const current = typeof listSize.value === 'number' ? listSize.value * width : parseFloat(listSize.value)
  listSize.value = `${Math.max(190, Math.min(width * 0.55, current + delta))}px`
}
const steps = computed(() => scriptSteps(request.value, phase.value))
const selected = computed(() => steps.value.find(step => step.id === selectedId.value) ?? steps.value[0])
const samples = {
  preScripts: "api.variables.set('requestTime', String(Date.now()));\napi.request.headers.push({ key: 'X-Request-Time', value: '{{requestTime}}', enabled: true });",
  postScripts: "api.test('HTTP 状态为 200', () => {\n    api.assert(api.response.status === 200);\n});",
}
watch(() => [request.value.id, phase.value, selected.value?.id], () => { error.value = '' })
function update(step: ScriptStep, changes: Partial<ScriptStep>) {
  setScriptSteps(request.value, phase.value, steps.value.map(item => item.id === step.id ? { ...item, ...changes } : item))
}
function add(template?: LibraryScript | ActionKind) {
  selectedId.value = appendScript(request.value, phase.value, template).id
}
defineExpose({ add })
function move(index: number, direction: number) {
  const next = [...steps.value], target = index + direction
  if (target < 0 || target >= next.length) return
  const [step] = next.splice(index, 1); next.splice(target, 0, step!)
  setScriptSteps(request.value, phase.value, next)
}
function remove(step: ScriptStep) {
  setScriptSteps(request.value, phase.value, steps.value.filter(item => item.id !== step.id))
}
async function formatSelected() {
  if (!selected.value || formatting.value) return
  const owner = request.value, targetPhase = phase.value, step = selected.value, source = step.source
  formatting.value = true; error.value = ''
  try {
    const formatted = await formatScript(source)
    const current = scriptSteps(owner, targetPhase)
    if (current.find(item => item.id === step.id)?.source !== source) return
    setScriptSteps(owner, targetPhase, current.map(item => item.id === step.id ? { ...item, source: formatted } : item))
  } catch (reason) {
    if (request.value === owner && phase.value === targetPhase && selected.value?.id === step.id) error.value = `格式化失败，原文已保留：${String(reason)}`
  } finally { formatting.value = false }
}
</script>

<template>
  <div class="script-editor">
    <div class="script-toolbar">
      <NRadioGroup v-model:value="phase" size="small" aria-label="脚本阶段"><NRadioButton value="preScripts">前置执行</NRadioButton><NRadioButton value="postScripts">后置执行</NRadioButton></NRadioGroup>
      <label><NSwitch v-model:value="request.scriptsEnabled" size="small" aria-label="发送时执行前后置操作"/> 发送时执行</label>
      <span class="flex-spacer"/>
      <NButton size="small" :disabled="steps.length >= 20" @click="emit('choose', phase)"><template #icon><Library :size="14"/></template>从脚本库选择</NButton>
      <NDropdown trigger="click" :options="options" :disabled="steps.length >= 20" @select="key => add(key === 'javascript' ? undefined : key)">
        <NButton size="small" :disabled="steps.length >= 20"><template #icon><Plus :size="14"/></template>新增操作</NButton>
      </NDropdown>
    </div>
    <NSplit class="script-workspace" v-model:size="listSize" min="190px" :max="0.55" :resize-trigger-size="6">
      <template #resize-trigger><div class="pane-divider vertical" role="separator" aria-label="调整脚本列表宽度" aria-orientation="vertical" tabindex="0" title="拖动调整宽度，双击恢复默认；方向键微调" @dblclick="listSize = '230px'" @keydown.left.prevent="resizeList($event, -10)" @keydown.right.prevent="resizeList($event, 10)"/></template>
      <template #1>
      <div class="script-step-list" aria-label="脚本执行顺序">
        <div v-for="(step, index) in steps" :key="step.id" class="script-step" :class="{ active: selected?.id === step.id }">
          <NCheckbox :checked="step.enabled" :disabled="step.kind === 'shell'" :aria-label="`启用操作 ${index + 1}`" @update:checked="value => update(step, { enabled: value })"/>
          <button class="script-step-title" :title="step.name" :aria-pressed="selected?.id === step.id" @click="selectedId = step.id"><small>{{ index + 1 }}</small><span>{{ step.name || '未命名脚本' }}</span></button>
          <button class="icon-button" title="上移脚本" :disabled="index === 0" @click="move(index, -1)"><ArrowUp :size="12"/></button>
          <button class="icon-button" title="下移脚本" :disabled="index === steps.length - 1" @click="move(index, 1)"><ArrowDown :size="12"/></button>
          <button class="icon-button" title="删除脚本" @click="remove(step)"><Trash2 :size="12"/></button>
        </div>
        <p v-if="!steps.length" class="hint">点击“新增操作”添加脚本、接口调用、轮询或等待。</p>
      </div>
      </template>
      <template #2>
      <ActionEditor v-if="selected?.action" :key="selected.id" :step="selected" :workspace="workspace" :owner="request.id"/>
      <div v-else-if="selected" class="script-source">
        <div class="script-source-toolbar">
          <NInput :value="selected.name" size="small" placeholder="脚本名称" :maxlength="80" :input-props="{ 'aria-label': '脚本名称' }" @update:value="value => selected && update(selected, { name: value })"/>
          <NButton v-if="!selected.source" size="small" text @click="update(selected, { source: samples[phase] })">插入示例</NButton>
          <NButton v-if="selected.kind === 'javascript'" size="small" text :disabled="!selected.source.trim()" @click="emit('collect', selected)">存入脚本库</NButton>
          <NButton size="small" :loading="formatting" :disabled="!selected.source || selected.kind !== 'javascript'" @click="formatSelected"><template #icon><WandSparkles :size="14"/></template>格式化</NButton>
          <NButton size="small" text :disabled="!selected.source" @click="emit('copy', selected.source)">复制</NButton>
        </div>
        <p v-if="selected.kind === 'shell'" class="hint">旧 Shell 脚本已禁用。改写后可<NButton text type="primary" @click="update(selected, { kind: 'javascript', enabled: false })">确认为 JavaScript</NButton>。</p>
        <textarea :value="selected.source" :aria-label="phase === 'preScripts' ? '前置脚本' : '后置脚本'" spellcheck="false" placeholder="JavaScript · api.variables / api.request / api.response / api.test" @input="update(selected, { source: ($event.target as HTMLTextAreaElement).value })"/>
        <p v-if="error" class="error-text" role="alert">{{ error }}</p>
      </div>
      </template>
    </NSplit>
    <p class="hint">按顺序执行勾选项，共享 api.variables。每阶段最多 20 项，单个脚本上限 1 秒 / 16 MiB。失败时停止，前置失败不发送主请求。</p>
  </div>
</template>
