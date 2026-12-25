<script setup lang="ts">
import { computed, nextTick, shallowRef, useTemplateRef, watch } from 'vue'

const props = defineProps<{
  id: string
  label: string
  options: readonly { label: string; value: string }[]
  minWidth?: number
}>()
const value = defineModel<string>({ required: true })
const selected = computed(() => props.options.find((option) => option.value === value.value))
const trigger = useTemplateRef<HTMLButtonElement>('trigger')
const menu = useTemplateRef<HTMLDivElement>('menu')
const expanded = shallowRef(false)

function close(restoreFocus = true) {
  expanded.value = false
  if (restoreFocus) trigger.value?.focus({ preventScroll: true })
}

function choose(next: string) {
  value.value = next
  close()
}

function items() {
  return Array.from(menu.value?.querySelectorAll('button') ?? [])
}

async function open(last = false) {
  if (expanded.value || !props.options.length || !trigger.value) return
  const rect = trigger.value.getBoundingClientRect()
  expanded.value = true
  await nextTick()
  const panel = menu.value
  if (!panel) return
  const width = Math.min(Math.max(rect.width, props.minWidth ?? 0), window.innerWidth - 16)
  panel.style.width = width + 'px'
  panel.style.left = Math.max(8, Math.min(rect.left, window.innerWidth - width - 8)) + 'px'
  const height = Math.min(panel.scrollHeight, 260)
  const below = rect.bottom + 6
  const flip = below + height > window.innerHeight - 8
  const top = flip ? Math.max(8, rect.top - height - 6) : below
  panel.style.top = top + 'px'
  panel.style.maxHeight = Math.min(260, window.innerHeight - top - 8) + 'px'
  const buttons = items()
  const active = last ? buttons.at(-1) : buttons.find((button) => button.ariaSelected === 'true')
  const target = active ?? buttons[0]
  target?.focus({ preventScroll: true })
  target?.scrollIntoView({ block: 'nearest' })
}

function navigate(event: KeyboardEvent) {
  if (event.isComposing) return
  if (event.key === 'Tab') {
    close()
    return
  }
  if (event.key === 'Escape') {
    event.preventDefault()
    event.stopPropagation()
    close()
    return
  }
  const buttons = items()
  const index = buttons.findIndex((button) => button === document.activeElement)
  const positions = new Map([
    ['ArrowDown', Math.min(index + 1, buttons.length - 1)],
    ['ArrowUp', Math.max(index - 1, 0)],
    ['Home', 0],
    ['End', buttons.length - 1],
  ])
  const next = positions.get(event.key)
  if (next === undefined) return
  event.preventDefault()
  event.stopPropagation()
  buttons[next]?.focus()
}

watch(expanded, (active, _, onCleanup) => {
  if (!active) return
  const controller = new AbortController()
  const options = { signal: controller.signal, capture: true }
  function outside(event: Event) {
    const target = event.target
    if (
      target instanceof Node &&
      !trigger.value?.contains(target) &&
      !menu.value?.contains(target)
    ) {
      close(false)
    }
  }
  const anchor = trigger.value?.getBoundingClientRect()
  function onScroll(event: Event) {
    const target = event.target
    if (!(target instanceof Node) || menu.value?.contains(target)) return
    // Tab can scroll the trigger into view before opening, but deliver the scroll event later.
    if (trigger.value && anchor && target.contains(trigger.value)) {
      const rect = trigger.value.getBoundingClientRect()
      if (rect.x === anchor.x && rect.y === anchor.y) return
    }
    close(menu.value?.contains(document.activeElement))
  }
  document.addEventListener('pointerdown', outside, options)
  document.addEventListener('focusin', outside, options)
  document.addEventListener('scroll', onScroll, options)
  window.addEventListener('resize', () => close(), options)
  onCleanup(() => controller.abort())
})
</script>

<template>
  <div class="n-select" :class="{ open: expanded }" :data-select-id="id">
    <button
      :id="id"
      ref="trigger"
      class="n-select-trigger"
      type="button"
      :aria-label="label"
      aria-haspopup="listbox"
      :aria-expanded="expanded"
      :aria-controls="expanded ? id + '-options' : undefined"
      :disabled="!options.length"
      @click="expanded ? close() : open()"
      @keydown.down.prevent.stop="open()"
      @keydown.up.prevent.stop="open(true)"
    >
      <span class="n-select-value">{{ selected?.label }}</span>
      <svg
        class="n-select-chevron"
        width="14"
        height="14"
        viewBox="0 0 24 24"
        fill="none"
        stroke="currentColor"
        stroke-width="1.8"
        stroke-linecap="round"
        stroke-linejoin="round"
        aria-hidden="true"
      >
        <path d="m6 9 6 6 6-6" />
      </svg>
    </button>
    <Teleport to="body">
      <div
        v-if="expanded"
        :id="id + '-options'"
        ref="menu"
        class="n-select-menu"
        :data-select-id="id"
        role="listbox"
        :aria-label="label + '选项'"
        @keydown="navigate"
      >
        <button
          v-for="option in options"
          :key="option.value"
          class="n-select-option"
          :class="{ selected: value === option.value }"
          :aria-selected="value === option.value"
          type="button"
          role="option"
          tabindex="-1"
          @click="choose(option.value)"
        >
          <span class="n-select-option-label">{{ option.label }}</span>
          <svg
            class="n-select-check"
            width="14"
            height="14"
            viewBox="0 0 24 24"
            fill="none"
            stroke="currentColor"
            stroke-width="2"
            stroke-linecap="round"
            stroke-linejoin="round"
            aria-hidden="true"
          >
            <path d="m5 12.5 4.5 4.5L19 7" />
          </svg>
        </button>
      </div>
    </Teleport>
  </div>
</template>
