<script setup lang="ts">
import { computed, nextTick, shallowRef, useTemplateRef, watch } from 'vue'
import type { Model } from './models'
import ProviderIcon from './ProviderIcon.vue'

const props = defineProps<{ model?: Model; models: readonly Model[]; visible: boolean }>()
const emit = defineEmits<{ select: [model: Model]; manage: [] }>()
const demo = import.meta.env.MODE === 'fixture'
const trigger = useTemplateRef<HTMLButtonElement>('trigger')
const menu = useTemplateRef<HTMLDivElement>('menu')
const expanded = shallowRef(false)
const groups = computed(() =>
  [
    { name: '本地模型', models: props.models.filter((item) => item.providerType === 'local') },
    { name: 'API 模型', models: props.models.filter((item) => item.providerType === 'api') },
  ].filter((group) => group.models.length),
)
function close(restore = true) {
  expanded.value = false
  if (restore) trigger.value?.focus({ preventScroll: true })
}
function select(item: Model) {
  close()
  emit('select', item)
}
function manage() {
  close()
  emit('manage')
}
async function open() {
  if (expanded.value) {
    close()
    return
  }
  if (!trigger.value) return
  const rect = trigger.value.getBoundingClientRect()
  expanded.value = true
  await nextTick()
  const element = menu.value
  if (!element) return
  const width = Math.min(286, window.innerWidth - 16)
  element.style.width = width + 'px'
  element.style.left = Math.max(8, Math.min(rect.left, window.innerWidth - width - 8)) + 'px'
  const height = element.offsetHeight
  const above = rect.top - height - 8
  element.style.top =
    Math.max(8, above < 8 ? Math.min(rect.bottom + 8, window.innerHeight - height - 8) : above) +
    'px'
  const active =
    element.querySelector<HTMLButtonElement>('button.active') ?? element.querySelector('button')
  active?.focus({ preventScroll: true })
  active?.scrollIntoView({ block: 'nearest' })
}
function navigate(event: KeyboardEvent) {
  if (!menu.value || event.isComposing) return
  if (event.key === 'Escape') {
    event.stopPropagation()
    close()
    return
  }
  if (event.key === 'Tab') {
    close()
    return
  }
  const items = [...menu.value.querySelectorAll('button')]
  const index = items.findIndex((item) => item === event.target)
  const next = new Map([
    ['Home', 0],
    ['End', items.length - 1],
    ['ArrowDown', (index + 1) % items.length],
    ['ArrowUp', (index + items.length - 1) % items.length],
  ]).get(event.key)
  if (next === undefined) return
  event.preventDefault()
  event.stopPropagation()
  items[next]?.focus()
}
watch(
  () => props.visible,
  (visible) => {
    if (!visible) close(false)
  },
)
watch(expanded, (active, _, cleanup) => {
  if (!active) return
  const controller = new AbortController()
  const options = { capture: true, signal: controller.signal }
  function outside(event: Event) {
    const target = event.target
    if (target instanceof Node && !menu.value?.contains(target) && !trigger.value?.contains(target))
      close(false)
  }
  document.addEventListener('pointerdown', outside, options)
  document.addEventListener('focusin', outside, options)
  document.addEventListener('scroll', outside, options)
  window.addEventListener('resize', () => close(), options)
  cleanup(() => controller.abort())
})
</script>

<template>
  <button
    class="model-pill"
    id="modelPill"
    ref="trigger"
    :class="{ api: model?.providerType === 'api' }"
    aria-haspopup="listbox"
    :aria-expanded="expanded"
    :data-tooltip="model ? '当前模型：' + model.name + '，点击切换' : '切换模型'"
    @click="open"
    @keydown.down.prevent.stop="open"
  >
    <span class="dot"></span>
    <span class="model-pill-label" id="modelPillLabel">{{
      model ? model.provider + ' · ' + model.name : '选择模型'
    }}</span>
    <svg
      class="ic"
      width="11"
      height="11"
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      stroke-width="1.8"
      stroke-linecap="round"
      stroke-linejoin="round"
    >
      <path d="m7 10 5 5 5-5" />
    </svg>
  </button>
  <Teleport to="body">
    <div
      v-if="expanded"
      ref="menu"
      class="model-switch-menu"
      id="modelSwitchMenu"
      @keydown="navigate"
    >
      <div class="model-switch-head">
        <span class="model-switch-title">切换模型</span>
        <span class="model-switch-sub" id="modelSwitchSub"
          >{{ models.length }} {{ demo ? '个可用' : '个已配置' }}</span
        >
      </div>
      <div class="model-switch-list" id="modelSwitchList" role="listbox" aria-label="切换模型">
        <template v-for="group in groups" :key="group.name">
          <div class="model-switch-section">{{ group.name }}</div>
          <button
            v-for="item in group.models"
            :key="item.id"
            class="model-switch-item"
            :class="{ active: item.id === model?.id }"
            :data-model-id="item.id"
            role="option"
            :aria-selected="item.id === model?.id"
            @click="select(item)"
          >
            <span class="model-switch-icon" :class="{ api: item.providerType === 'api' }"
              ><ProviderIcon :type="item.providerType"
            /></span>
            <span class="model-switch-info"
              ><span class="model-switch-name">{{ item.name }}</span
              ><span class="model-switch-meta"
                >{{ item.provider }} · {{ item.providerType === 'api' ? 'API' : '本地' }}</span
              ></span
            >
            <svg
              class="model-switch-check"
              width="14"
              height="14"
              viewBox="0 0 24 24"
              fill="none"
              stroke="currentColor"
              stroke-width="2"
              stroke-linecap="round"
              stroke-linejoin="round"
            >
              <path d="m5 12.5 4.5 4.5L19 7" />
            </svg>
          </button>
        </template>
      </div>
      <div class="model-switch-foot">
        <button class="text-btn" id="openModelManagerFromSwitcher" @click="manage">
          管理模型…
        </button>
      </div>
    </div>
  </Teleport>
</template>
