<script setup lang="ts">
import { Plus, Trash2, FileUp, LockKeyhole, Code2 } from 'lucide-vue-next'
import { ref } from 'vue'
import { NButton, NCheckbox, NInput, NSelect } from 'naive-ui'
import { open } from '@tauri-apps/plugin-dialog'
import { pair, type Pair } from '../types'
import PayloadEditor from './PayloadEditor.vue'
import { parseParameters } from '../parameters'

const props = defineProps<{ modelValue: Pair[]; files?: boolean; secrets?: boolean }>()
const emit = defineEmits<{ 'update:modelValue': [Pair[]]; error: [string] }>()
const bulk = ref(false), draft = ref(''), error = ref(''), expanded = ref<number>()
function editBulk() { draft.value = JSON.stringify(props.modelValue, null, 4); error.value = ''; bulk.value = true }
function applyBulk() {
  try { const values = parseParameters(draft.value); emit('update:modelValue', values); bulk.value = false; expanded.value = undefined }
  catch (reason) { error.value = String(reason) }
}
function update(index: number, key: keyof Pair, value: string | boolean) {
  emit('update:modelValue', props.modelValue.map((entry, position) => position === index ? { ...entry, [key]: value } : entry))
}
async function choose(index: number) {
  try { const path = await open({ multiple: false, directory: false }); if (path) update(index, 'value', path) }
  catch (error) { emit('error', String(error)) }
}
</script>

<template>
  <div class="pairs">
    <div class="parameter-toolbar"><span class="hint">保留重复参数、顺序、启用状态及参数说明</span><NButton v-if="!bulk" text type="primary" size="small" @click="editBulk"><template #icon><Code2 :size="14"/></template>JSON 批量编辑 / 格式化</NButton><template v-else><NButton size="small" @click="bulk = false">取消编辑</NButton><NButton size="small" type="primary" @click="applyBulk">应用参数</NButton></template></div>
    <template v-if="bulk"><PayloadEditor v-model="draft" kind="json" label="参数 JSON"/><p v-if="error" class="error-text" role="alert">{{ error }}</p><p class="hint">编辑完整参数数组（含敏感值）。格式化后点击“应用参数”生效，取消不会修改原参数。</p></template>
    <template v-else>
    <div class="pair-label"><span></span><span>KEY</span><span>VALUE</span><span>中文名称</span><span>默认值</span><span>备注</span><span></span></div>
    <template v-for="(entry, index) in modelValue" :key="index"><div class="pair-entry"><div class="pair-row">
      <NCheckbox :checked="entry.enabled" :aria-label="`启用参数 ${index + 1}`" @update:checked="value => update(index, 'enabled', value)"/>
      <NInput :value="entry.key" size="small" :bordered="false" placeholder="参数名" :input-props="{ 'aria-label': `参数名 ${index + 1}` }" @update:value="value => update(index, 'key', value)"/>
      <div class="pair-value"><NInput :value="entry.value" size="small" :bordered="false" :type="entry.secret ? 'password' : 'text'" :placeholder="entry.file ? '选择本地文件' : '参数值或 {{variable}}'" :input-props="{ 'aria-label': `参数值 ${index + 1}` }" @update:value="value => update(index, 'value', value)"/><button v-if="files && entry.file" class="icon-button" title="选择文件" @click="choose(index)"><FileUp :size="14"/></button></div>
      <NInput class="pair-meta-input" :value="entry.name ?? ''" size="small" :bordered="false" placeholder="中文名称" :input-props="{ 'aria-label': `中文名称 ${index + 1}` }" @update:value="value => update(index, 'name', value)"/>
      <NInput class="pair-meta-input" :value="entry.defaultValue ?? ''" size="small" :bordered="false" placeholder="默认值" :input-props="{ 'aria-label': `默认值 ${index + 1}` }" @update:value="value => update(index, 'defaultValue', value)"/>
      <NInput class="pair-meta-input" :value="entry.description ?? ''" size="small" :bordered="false" placeholder="备注信息" :input-props="{ 'aria-label': `备注信息 ${index + 1}` }" @update:value="value => update(index, 'description', value)"/>
      <div class="pair-actions">
        <button v-if="!entry.file" class="icon-button" title="格式化参数值" @click="expanded = expanded === index ? undefined : index"><Code2 :size="13"/></button>
        <button v-if="secrets" class="icon-button" :class="{ selected: entry.secret }" :title="entry.secret ? '敏感值：存储于钥匙串，导出时移除' : '标记为敏感值'" :aria-pressed="!!entry.secret" @click="update(index, 'secret', !entry.secret)"><LockKeyhole :size="13"/></button>
        <NSelect v-if="files" size="small" :value="entry.file ? 'file' : 'text'" aria-label="字段类型" :options="[{ label: '文本', value: 'text' }, { label: '文件', value: 'file' }]" @update:value="value => update(index, 'file', value === 'file')"/>
        <button class="icon-button" title="删除参数" @click="emit('update:modelValue', modelValue.filter((_, position) => position !== index))"><Trash2 :size="13"/></button>
      </div>
    </div></div>
    <div v-if="expanded === index && !entry.file" class="parameter-value-editor"><PayloadEditor :model-value="entry.value" kind="text" :label="`参数值报文 ${index + 1}`" @update:model-value="value => update(index, 'value', value)"/><p class="hint">参数值编辑：JSON 支持格式化、原文、紧凑显示和撤销编辑；非 JSON 内容保持原文。</p></div></template>
    <NButton class="add-row" size="small" quaternary type="primary" @click="emit('update:modelValue', [...modelValue, pair()])"><template #icon><Plus :size="14"/></template>添加一行</NButton>
    </template>
  </div>
</template>
