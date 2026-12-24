<script setup lang="ts">
import { onMounted, onUnmounted, shallowRef, useTemplateRef, watchPostEffect } from 'vue'

interface Option {
  value: string
  label: string
  icon?: string
  accessibleName?: string
}
const { options } = defineProps<{ options: readonly Option[] }>()
const model = defineModel<string>({ required: true })
defineSlots<{ icon?(props: { value: string }): unknown }>()
const group = useTemplateRef<HTMLDivElement>('group')
const indicator = shallowRef<{ width: string; transform: string; opacity: number }>()
function measure() {
  const root = group.value
  const active = root?.querySelector<HTMLElement>('[aria-selected=true]')
  if (!root || !active) return
  const rect = active.getBoundingClientRect()
  if (!rect.width) return
  const offset = rect.left - root.getBoundingClientRect().left - root.clientLeft
  indicator.value = {
    width: rect.width + 'px',
    transform: 'translateX(' + offset + 'px)',
    opacity: 1,
  }
}
const resize = new ResizeObserver(measure)
onMounted(() => {
  if (group.value) resize.observe(group.value)
})
onUnmounted(() => resize.disconnect())
watchPostEffect(() => {
  if (model.value && options.length) measure()
})
function navigate(event: KeyboardEvent, index: number) {
  const count = options.length
  const keys: Record<string, number> = {
    ArrowLeft: (index + count - 1) % count,
    ArrowRight: (index + 1) % count,
    Home: 0,
    End: count - 1,
  }
  const target = keys[event.key]
  if (target === undefined) return
  event.preventDefault()
  event.stopPropagation()
  group.value?.querySelectorAll('button')[target]?.focus()
  model.value = options[target].value
}
</script>
<template>
  <div ref="group" class="ui-tabs" role="tablist">
    <span class="ui-tabs-indicator" aria-hidden="true" :style="indicator"></span>
    <button
      v-for="(item, i) in options"
      :key="item.value"
      class="ui-tab"
      :class="{ active: model === item.value, 'view-btn': $attrs.id === 'viewTabs' }"
      type="button"
      role="tab"
      :aria-selected="model === item.value"
      :tabindex="model === item.value ? 0 : -1"
      :aria-label="item.accessibleName ?? item.label"
      :data-tooltip="item.accessibleName ?? item.label"
      :data-view="['terminal', 'monitor', 'files'].includes(item.value) ? item.value : undefined"
      :aria-controls="$attrs.id === 'viewTabs' ? 'panel-' + item.value : undefined"
      @click="model = item.value"
      @keydown="navigate($event, i)"
    >
      <slot name="icon" :value="item.value">
        <svg
          v-if="item.icon"
          class="ic"
          width="14"
          height="14"
          viewBox="0 0 24 24"
          stroke="currentColor"
          stroke-width="1.7"
          stroke-linecap="round"
          stroke-linejoin="round"
          fill="none"
        >
          <path :d="item.icon" />
        </svg>
      </slot>
      <span class="ui-tab-label">{{ item.label }}</span>
    </button>
  </div>
</template>
