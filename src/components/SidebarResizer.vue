<script setup lang="ts">
import { onMounted, onUnmounted, ref } from 'vue'
const emit = defineEmits<{ resize: [width: number] }>()
const width = ref(260), dragging = ref(false)
let startX = 0, startWidth = 260
const maximum = () => Math.max(200, Math.min(520, window.innerWidth - 620))
function update(value: number) {
  width.value = Math.round(Math.max(200, Math.min(maximum(), value)))
  emit('resize', width.value)
}
function remember() { try { localStorage.setItem('apitool.sidebarWidth', String(width.value)) } catch {} }
function start(event: PointerEvent) {
  if (event.button !== 0) return
  event.preventDefault(); startX = event.clientX; startWidth = width.value; dragging.value = true
  ;(event.currentTarget as HTMLElement).setPointerCapture(event.pointerId)
}
function finish() { dragging.value = false; remember() }
function reset() { update(260); remember() }
function keydown(event: KeyboardEvent) {
  const value = { ArrowLeft: width.value - 10, ArrowRight: width.value + 10, Home: 200, End: maximum() }[event.key]
  if (value === undefined) return
  event.preventDefault(); update(value); remember()
}
function fit() { update(width.value) }
onMounted(() => {
  try { const saved = Number(localStorage.getItem('apitool.sidebarWidth')); if (saved >= 200 && Number.isFinite(saved)) width.value = saved } catch {}
  fit(); window.addEventListener('resize', fit)
})
onUnmounted(() => window.removeEventListener('resize', fit))
</script>

<template>
  <div class="sidebar-resizer" :class="{ dragging }" role="separator" tabindex="0" aria-label="调整接口列表宽度" aria-orientation="vertical" :aria-valuenow="width" :aria-valuemin="200" :aria-valuemax="maximum()" title="拖动调整宽度，双击恢复默认；方向键微调" @pointerdown="start" @pointermove="dragging && update(startWidth + $event.clientX - startX)" @pointerup="finish" @pointercancel="finish" @lostpointercapture="dragging = false" @dblclick="reset" @keydown="keydown"/>
</template>

<style scoped>
.sidebar-resizer { position: absolute; right: -4px; top: 0; bottom: 0; width: 8px; z-index: 5; cursor: col-resize; touch-action: none; user-select: none; outline: none; }
.sidebar-resizer::after { content: ''; position: absolute; left: 3px; top: 0; bottom: 0; width: 2px; transition: background .15s; }
.sidebar-resizer:hover::after, .sidebar-resizer:focus-visible::after, .sidebar-resizer.dragging::after { background: #007aff; }
</style>
