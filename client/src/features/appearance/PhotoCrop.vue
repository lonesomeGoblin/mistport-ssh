<script setup lang="ts">
import { computed, onMounted, onUnmounted, reactive, shallowRef, useTemplateRef } from 'vue'

const props = defineProps<{ file: File }>()
const emit = defineEmits<{ close: []; apply: [data: string]; notify: [message: string] }>()
const stage = useTemplateRef<HTMLDivElement>('stage')
const image = useTemplateRef<HTMLImageElement>('image')
const source = URL.createObjectURL(props.file)
const zoom = shallowRef(1)
const view = reactive({ width: 0, height: 0, imageWidth: 0, imageHeight: 0 })
const pan = reactive({ x: 0, y: 0 })
const drag = shallowRef<{ id: number; startX: number; startY: number }>()
const scale = computed(
  () => zoom.value * Math.max(view.width / view.imageWidth, view.height / view.imageHeight),
)
const ready = computed(
  () => view.width > 0 && view.imageWidth > 0 && view.height > 0 && view.imageHeight > 0,
)
const placement = computed(() => {
  if (!ready.value) return { x: 0, y: 0 }
  const x = (view.width - view.imageWidth * scale.value) / 2
  const y = (view.height - view.imageHeight * scale.value) / 2
  return { x: x + Math.max(x, Math.min(-x, pan.x)), y: y + Math.max(y, Math.min(-y, pan.y)) }
})
const style = computed(() =>
  ready.value
    ? {
        width: view.imageWidth + 'px',
        height: view.imageHeight + 'px',
        transform:
          'translate(' +
          placement.value.x +
          'px,' +
          placement.value.y +
          'px) scale(' +
          scale.value +
          ')',
      }
    : { visibility: 'hidden' as const },
)

function measure() {
  if (!stage.value || !image.value) return
  Object.assign(view, {
    width: stage.value.clientWidth,
    height: stage.value.clientHeight,
    imageWidth: image.value.naturalWidth,
    imageHeight: image.value.naturalHeight,
  })
}
function start(event: PointerEvent) {
  if (!stage.value || !event.isPrimary || event.button !== 0 || !ready.value) return
  stage.value.setPointerCapture(event.pointerId)
  const centerX = (view.width - view.imageWidth * scale.value) / 2
  const centerY = (view.height - view.imageHeight * scale.value) / 2
  drag.value = {
    id: event.pointerId,
    startX: event.clientX - placement.value.x + centerX,
    startY: event.clientY - placement.value.y + centerY,
  }
}
function move(event: PointerEvent) {
  if (drag.value?.id !== event.pointerId) return
  pan.x = event.clientX - drag.value.startX
  pan.y = event.clientY - drag.value.startY
}
function cancelDrag() {
  drag.value = undefined
}
function changeZoom(value: number) {
  const next = Math.min(3, Math.max(1, value))
  if (ready.value) {
    const ratio = next / zoom.value
    pan.x = (placement.value.x - (view.width - view.imageWidth * scale.value) / 2) * ratio
    pan.y = (placement.value.y - (view.height - view.imageHeight * scale.value) / 2) * ratio
  }
  zoom.value = next
}
function zoomInput(event: Event) {
  if (event.target instanceof HTMLInputElement) changeZoom(event.target.valueAsNumber)
}
function fail() {
  emit('notify', '无法解析该图片')
  emit('close')
}
function apply() {
  if (!ready.value || !image.value) return
  const canvas = document.createElement('canvas')
  canvas.width = 1600
  canvas.height = 900
  const ctx = canvas.getContext('2d')
  if (!ctx) {
    emit('notify', '无法生成裁剪结果')
    return
  }
  ctx.fillStyle = '#0b0e14'
  ctx.fillRect(0, 0, 1600, 900)
  const { x, y } = placement.value
  ctx.drawImage(
    image.value,
    -x / scale.value,
    -y / scale.value,
    view.width / scale.value,
    view.height / scale.value,
    0,
    0,
    1600,
    900,
  )
  emit('apply', canvas.toDataURL('image/jpeg', 0.85))
}
const observer = new ResizeObserver(measure)
onMounted(() => {
  if (stage.value) observer.observe(stage.value)
  window.addEventListener('blur', cancelDrag)
})
onUnmounted(() => {
  observer.disconnect()
  window.removeEventListener('blur', cancelDrag)
  URL.revokeObjectURL(source)
})
</script>

<template>
  <div id="cropModal" class="modal open" @click.self="emit('close')">
    <div class="crop-card" role="dialog" aria-modal="true" aria-labelledby="cropTitle">
      <div class="crop-head">
        <div class="crop-head-copy">
          <div class="drawer-eyebrow">背景图片</div>
          <div class="crop-title" id="cropTitle">裁剪背景</div>
          <div class="crop-sub">拖动图片调整位置，滚轮或滑块缩放 · 裁剪为 16:9</div>
        </div>
        <button class="icon-btn" id="closeCrop" aria-label="关闭裁剪" @click="emit('close')">
          <svg
            class="ic"
            width="15"
            height="15"
            viewBox="0 0 24 24"
            fill="none"
            stroke="currentColor"
            stroke-width="1.8"
            stroke-linecap="round"
          >
            <path d="M6 6l12 12M18 6 6 18" />
          </svg>
        </button>
      </div>
      <div
        class="crop-stage"
        :class="{ dragging: drag }"
        id="cropStage"
        ref="stage"
        @pointerdown="start"
        @pointermove="move"
        @lostpointercapture="cancelDrag"
        @wheel.prevent="changeZoom(zoom + ($event.deltaY > 0 ? -0.08 : 0.08))"
      >
        <img
          id="cropImg"
          class="crop-image"
          ref="image"
          :src="source"
          :style="style"
          alt="待裁剪的背景图片"
          draggable="false"
          @load="measure"
          @error="fail"
        />
        <div class="crop-guides" aria-hidden="true"></div>
      </div>
      <div class="crop-toolbar">
        <span class="crop-toolbar-label">缩放</span>
        <input
          class="crop-zoom-input"
          type="range"
          id="cropZoom"
          min="1"
          max="3"
          step="0.01"
          :value="zoom"
          aria-label="裁剪缩放"
          @input="zoomInput"
        />
        <span class="field-val" id="cropZoomVal">{{ zoom.toFixed(1) }}×</span>
      </div>
      <div class="crop-foot">
        <span class="crop-hint">裁剪区域内的画面会作为应用背景，仅保存在本机</span>
        <div class="crop-actions">
          <button class="modal-btn" id="cancelCrop" @click="emit('close')">取消</button>
          <button class="modal-btn primary" id="applyCrop" :disabled="!ready" @click="apply">
            应用为背景
          </button>
        </div>
      </div>
    </div>
  </div>
</template>
