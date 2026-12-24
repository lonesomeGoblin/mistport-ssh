<script setup lang="ts">
import { onBeforeUnmount, onMounted, shallowRef, useTemplateRef } from 'vue'

interface MenuOption {
  action: string
  label: string
  danger?: boolean
  separator?: boolean
}
const { name, kind, items, x, y, anchor } = defineProps<{
  name: string
  kind: string
  items: MenuOption[]
  x: number
  y: number
  anchor: HTMLElement
}>()
const emit = defineEmits<{ select: [action: string]; dismiss: [] }>()
const menu = useTemplateRef<HTMLElement>('menu')
const left = shallowRef(0)
const top = shallowRef(0)
const icons: Record<string, string> = {
  search: 'M17.5 11a6.5 6.5 0 1 1-13 0a6.5 6.5 0 0 1 13 0M20 20l-3.6-3.6',
  copy: 'M9 11q0-2 2-2h7q2 0 2 2v7q0 2-2 2h-7q-2 0-2-2zM5 15V6a2 2 0 0 1 2-2h8',
  download: 'M12 3v12M7 10l5 5 5-5M5 20h14',
  upload: 'M12 16V4M7.5 8.5 12 4l4.5 4.5M4.5 20h15',
  create:
    'M3.5 7.5A2.5 2.5 0 0 1 6 5h3.6l2 2.2H18a2.5 2.5 0 0 1 2.5 2.5v6.8A2.5 2.5 0 0 1 18 19H6a2.5 2.5 0 0 1-2.5-2.5ZM12 11v6M9 14h6',
  refresh: 'M21 12a9 9 0 1 1-3-6.7L21 8M21 3v5h-5',
  rename: 'M4 20h4l10.5-10.5a2.1 2.1 0 0 0-3-3L5 17v3Zm9.5-13.5 4 4',
  remove: 'M4 7h16M9 7V4.5h6V7M6.5 7l1 12.5h9L17.5 7M10 11v5M14 11v5',
}
function align() {
  if (!menu.value) return
  left.value = Math.max(
    8,
    Math.min(
      kind === '终端' ? x - menu.value.offsetWidth : x,
      innerWidth - menu.value.offsetWidth - 8,
    ),
  )
  top.value = Math.max(8, Math.min(y, innerHeight - menu.value.offsetHeight - 8))
}
function outside(event: PointerEvent) {
  if (
    event.target instanceof Node &&
    !menu.value?.contains(event.target) &&
    (kind !== '终端' || !anchor.contains(event.target))
  )
    emit('dismiss')
}
function key(event: KeyboardEvent) {
  if (event.key === 'Escape' || event.key === 'Tab') {
    emit('dismiss')
    anchor.focus({ preventScroll: true })
    if (event.key === 'Escape') {
      event.preventDefault()
      event.stopPropagation()
    }
    return
  }
  const buttons = Array.from(menu.value?.querySelectorAll('button') ?? [])
  const index = buttons.findIndex((button) => button === document.activeElement)
  const delta = event.key === 'ArrowDown' ? 1 : event.key === 'ArrowUp' ? -1 : 0
  if (!delta) return
  event.preventDefault()
  buttons[(index + delta + buttons.length) % buttons.length]?.focus()
}
onMounted(() => {
  align()
  menu.value?.querySelector('button')?.focus({ preventScroll: true })
  window.addEventListener('resize', align)
  document.addEventListener('pointerdown', outside)
})
onBeforeUnmount(() => {
  window.removeEventListener('resize', align)
  document.removeEventListener('pointerdown', outside)
})
</script>
<template>
  <Teleport to="body">
    <div
      ref="menu"
      class="ctx-menu open"
      :id="kind === '终端' ? 'sessionMoreMenu' : 'fileContextMenu'"
      role="menu"
      :style="{ left: left + 'px', top: top + 'px' }"
      @keydown="key"
      @contextmenu.prevent
    >
      <div class="ctx-head">
        <span class="ctx-name">{{ name }}</span><span class="ctx-kind">{{ kind }}</span>
      </div>
      <template v-for="item in items" :key="item.action">
        <div v-if="item.separator" class="ctx-sep" role="separator"></div>
        <button
          class="ctx-item"
          :class="{ danger: item.danger }"
          type="button"
          role="menuitem"
          @click="emit('select', item.action)"
        >
          <span class="ctx-icon"
            ><svg
              class="ctx-icon-svg"
              width="15"
              height="15"
              viewBox="0 0 24 24"
              fill="none"
              stroke="currentColor"
              stroke-width="1.7"
              stroke-linecap="round"
              stroke-linejoin="round"
            >
              <path :d="icons[item.action]" /></svg
          ></span>
          <span class="ctx-item-label">{{ item.label }}</span><span
            v-if="item.action === 'search'"
            class="ctx-shortcut"
            >Ctrl F</span
          >
        </button>
      </template>
    </div>
  </Teleport>
</template>
