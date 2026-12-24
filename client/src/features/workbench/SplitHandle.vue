<script setup lang="ts">
import { onBeforeUnmount, onMounted, shallowRef } from 'vue'

const { side, min, max, width } = defineProps<{
  side: 'tree' | 'ai'
  min: number
  max: number
  width: number
}>()
const emit = defineEmits<{ resize: [width: number]; reset: [] }>()
const drag = shallowRef<{ id: number; x: number; width: number; element: HTMLElement }>()
const direction = side === 'tree' ? 1 : -1

function start(event: PointerEvent) {
  if (event.button !== 0 || drag.value || !(event.currentTarget instanceof HTMLElement)) return
  event.preventDefault()
  event.currentTarget.setPointerCapture(event.pointerId)
  drag.value = { id: event.pointerId, x: event.clientX, width, element: event.currentTarget }
  document.body.classList.add('resizing')
}
function resize(requested: number) {
  emit('resize', Math.max(min, Math.min(max, Math.round(requested))))
}
function move(event: PointerEvent) {
  const capture = drag.value
  if (capture && capture.id === event.pointerId)
    resize(capture.width + (event.clientX - capture.x) * direction)
}
function finish(event?: Event) {
  const capture = drag.value
  if (!capture || (event instanceof PointerEvent && event.pointerId !== capture.id)) return
  drag.value = undefined
  document.body.classList.remove('resizing')
  if (capture.element.hasPointerCapture(capture.id))
    capture.element.releasePointerCapture(capture.id)
}
onMounted(() => window.addEventListener('blur', finish))
onBeforeUnmount(() => {
  finish()
  window.removeEventListener('blur', finish)
})
</script>
<template>
  <div
    class="resizer"
    :id="side + 'Resizer'"
    :class="{ dragging: !!drag }"
    role="separator"
    aria-orientation="vertical"
    tabindex="0"
    :aria-label="side === 'tree' ? '调整文件树宽度' : '调整中间面板与 AI 助手面板宽度'"
    :data-tooltip="
      side === 'tree'
        ? '拖动调整文件树宽度，双击恢复默认'
        : '拖动调整中间面板与 AI 助手宽度，双击恢复默认'
    "
    :aria-valuemin="min"
    :aria-valuemax="max"
    :aria-valuenow="width"
    @pointerdown="start"
    @pointermove="move"
    @pointerup="finish"
    @pointercancel="finish"
    @lostpointercapture="finish"
    @dblclick="emit('reset')"
    @keydown.left.prevent="resize(width - 16 * direction)"
    @keydown.right.prevent="resize(width + 16 * direction)"
  />
</template>
