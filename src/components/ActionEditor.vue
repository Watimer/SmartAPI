<script setup lang="ts">
import { computed } from 'vue'
import { NCheckbox, NInput, NInputNumber, NRadioButton, NRadioGroup, NSelect } from 'naive-ui'
import { actionNames, operators } from '../scriptSteps'
import { folderPath } from '../folders'
import type { ActionKind, ScriptStep, Workspace } from '../types'

const props = defineProps<{ step: ScriptStep; workspace: Workspace; owner: string }>()
const action = computed(() => props.step.action!)
const poll = computed(() => action.value.poll)
const placeholder = computed(() => `{{${poll.value?.taskVariable}}}`)
const options = computed(() => props.workspace.requests.filter(item => item.id !== props.owner).map(item => ({
  value: item.id, label: `${item.method} · ${folderPath(props.workspace, item.folder)} / ${item.name} · ${item.url}`,
})))
const rules = { success: '成功', failure: '失败', pending: '继续轮询' } as const
const comparisons = Object.entries(operators).map(([value, label]) => ({ value, label }))
const timings = [
  { key: 'intervalMs', label: '轮询间隔 (ms)', min: 100, max: 3600000 },
  { key: 'timeout', label: '单次超时 (秒)', min: 1, max: 300 },
  { key: 'totalTimeout', label: '总超时 (秒)', min: 1, max: 3600 },
  { key: 'retries', label: '连续异常重试次数', min: 0, max: 10 },
] as const
</script>

<template>
  <div class="action-config">
    <div class="action-title">
      <strong>{{ actionNames[step.kind as ActionKind] }}</strong>
      <NInput v-model:value="step.name" size="small" placeholder="操作名称" :maxlength="80" :input-props="{ 'aria-label': '操作名称' }"/>
    </div>
    <template v-if="step.kind !== 'wait'">
      <label>目标接口
        <NSelect v-model:value="action.targetId" size="small" filterable :options="options" :fallback-option="false" placeholder="选择当前项目已保存的接口" aria-label="目标接口"/>
      </label>
      <p v-if="!options.length" class="hint">请先在当前项目中保存另一个接口。</p>
      <p v-else-if="action.targetId && !options.some(item => item.value === action.targetId)" class="error-text">目标接口已失效，请重新选择。</p>
      <p class="hint">使用目标接口已保存的配置，跳过其前后置操作。后续脚本可用 pm.response 读取结果。</p>
    </template>
    <div v-if="step.kind !== 'call'" class="timings">
      <label>{{ poll ? '首次等待' : '等待时间' }} (ms)
        <NInputNumber size="small" :value="action.delayMs" :min="0" :max="3600000" :precision="0" @update:value="value => action.delayMs = value ?? 0"/>
      </label>
      <template v-if="poll">
        <label v-for="item in timings" :key="item.key">{{ item.label }}
          <NInputNumber size="small" :value="poll[item.key]" :min="item.min" :max="item.max" :precision="0" @update:value="value => poll && (poll[item.key] = value ?? item.min)"/>
        </label>
      </template>
    </div>
    <template v-if="poll">
      <p class="warning">轮询会重复发送目标请求，请仅选择可安全重复调用的查询接口。取消轮询不会取消远端任务。</p>
      <NCheckbox v-model:checked="poll.matchTask">校验本次任务编号</NCheckbox>
      <div v-if="poll.matchTask" class="task-fields">
        <label>本次脚本写入的变量名<NInput v-model:value="poll.taskVariable" size="small" placeholder="taskCode"/></label>
        <label>查询响应中的编号路径<NInput v-model:value="poll.taskPath" size="small" placeholder="$.data.taskCode"/></label>
        <p class="hint">请在前一步校验下发结果并写入变量，目标请求中引用 {{ placeholder }}。</p>
      </div>
      <NRadioGroup v-model:value="poll.mode" size="small" aria-label="轮询判断方式">
        <NRadioButton value="rules">条件判断</NRadioButton><NRadioButton value="javascript">JavaScript 判断</NRadioButton>
      </NRadioGroup>
      <template v-if="poll.mode === 'rules'">
        <div v-for="(label, key) in rules" :key="key" class="rule">
          <span>{{ label }}</span>
          <NInput v-model:value="poll[key].path" size="small" placeholder="$.data.status" :input-props="{ 'aria-label': label + '字段路径' }"/>
          <NSelect v-model:value="poll[key].operator" size="small" :options="comparisons" :aria-label="label + '运算符'"/>
          <NInput v-if="poll[key].operator !== 'exists'" v-model:value="poll[key].value" size="small" placeholder="期望值" :input-props="{ 'aria-label': label + '期望值' }"/>
        </div>
        <label>结果说明路径（可选）<NInput v-model:value="poll.messagePath" size="small" placeholder="$.data.message"/></label>
        <p class="hint">支持 $.data.items[0].status 等路径。依次判断失败、成功、继续轮询，未匹配时停止。</p>
      </template>
      <template v-else>
        <p class="hint">每轮调用一次 api.poll.success、api.poll.fail 或 api.poll.retry，参数为结果说明。</p>
        <textarea v-model="step.source" aria-label="轮询判断脚本" spellcheck="false"/>
      </template>
    </template>
  </div>
</template>

<style scoped>
.action-config { display: grid; align-content: start; gap: 12px; padding: 14px; height: 100%; overflow: auto; font-size: 12px; grid-template-columns: minmax(0, 1fr); }
.action-title { display: flex; align-items: center; gap: 12px; }
.action-title strong { white-space: nowrap; }
.action-config label { display: grid; gap: 5px; min-width: 0; }
.action-config p { margin: 0; line-height: 1.6; }
.timings, .task-fields { display: grid; gap: 10px; grid-template-columns: repeat(auto-fit, minmax(130px, 1fr)); }
.task-fields p { grid-column: 1 / -1; }
.warning { background: #fff7e6; color: #885207; padding: 7px 10px; border-radius: 6px; }
.rule { display: grid; grid-template-columns: 54px minmax(100px, 1.4fr) 94px minmax(80px, 1fr); gap: 6px; align-items: center; }
.action-config textarea { min-height: 180px; }
</style>
