<script setup lang="ts">
import { nextTick, onMounted, onUnmounted, shallowRef, useTemplateRef } from 'vue'
const message = shallowRef('')
const hint = shallowRef('')
const tip = useTemplateRef('tip')
let delay: number | undefined
let hideMessage: number | undefined
function notify(text: string) {
  clearTimeout(hideMessage)
  message.value = text
  hideMessage = window.setTimeout(() => (message.value = ''), 2100)
}
defineExpose({ notify })
function hide() {
  clearTimeout(delay)
  hint.value = ''
}
function show(event: Event) {
  const target =
    event.target instanceof Element ? event.target.closest<HTMLElement>('[data-tooltip]') : null
  if (!target?.dataset.tooltip || (event.type === 'focusin' && !target.matches(':focus-visible')))
    return
  hide()
  delay = window.setTimeout(
    async () => {
      if (!target.isConnected || !target.offsetWidth || document.querySelector('.ctx-menu.open'))
        return
      hint.value = target.dataset.tooltip ?? ''
      await nextTick()
      if (!tip.value) return
      const r = target.getBoundingClientRect(),
        t = tip.value.getBoundingClientRect()
      const left = Math.max(8, Math.min(r.left + (r.width - t.width) / 2, innerWidth - t.width - 8))
      const top =
        r.bottom + 8 + t.height > innerHeight - 8 ? Math.max(8, r.top - t.height - 8) : r.bottom + 8
      Object.assign(tip.value.style, { left: left + 'px', top: top + 'px' })
    },
    event.type === 'focusin' ? 0 : 140,
  )
}
function dialog() {
  return [
    ...document.querySelectorAll<HTMLElement>('[role="dialog"][aria-modal="true"], .drawer.open'),
  ]
    .filter((d) => d.offsetWidth && !d.inert && d.ariaHidden !== 'true')
    .at(-1)
}
function cycle(event: KeyboardEvent) {
  hide()
  if (
    event.key !== 'Tab' ||
    event.defaultPrevented ||
    document.activeElement?.closest('.n-select-menu')
  )
    return
  const current = dialog()
  if (!current) return
  const items = [
    ...current.querySelectorAll<HTMLElement>('button,select,input,textarea,a[href],[tabindex]'),
  ].filter(
    (el) =>
      el.tabIndex >= 0 && !el.matches(':disabled') && el.offsetWidth && !el.closest('[inert]'),
  )
  const edge = event.shiftKey ? items[0] : items.at(-1)
  if (!current.contains(document.activeElement) || document.activeElement === edge) {
    event.preventDefault()
    const next = event.shiftKey ? items.at(-1) : items[0]
    next?.focus()
  }
}
// Keep each opener until its own layer closes, including nested model and crop dialogs.
const layers: { element: HTMLElement; opener: HTMLElement | null }[] = []
function syncLayers() {
  const current = dialog()
  let restore: HTMLElement | null = null
  while (layers.length) {
    const top = layers.at(-1)
    if (!top || (top.element.isConnected && top.element.ariaHidden !== 'true')) break
    restore = layers.pop()?.opener ?? null
  }
  if (restore?.isConnected && (!current || current.contains(restore)))
    restore.focus({ preventScroll: true })
  if (!current || layers.some((layer) => layer.element === current)) return
  const focused = document.activeElement
  const opener = focused instanceof HTMLElement && !current.contains(focused) ? focused : null
  layers.push({ element: current, opener })
  if (!current.contains(focused)) {
    // Capture the opener before a nested form moves focus into its first field.
    const initial = current.querySelector<HTMLElement>('[data-initial-focus]')
    if (!initial) current.tabIndex = -1
    const target = initial ?? current
    target.focus({ preventScroll: true })
  }
}
const observer = new MutationObserver(syncLayers)
const listeners = new AbortController()
onMounted(() => {
  observer.observe(document.body, {
    subtree: true,
    childList: true,
    attributeFilter: ['aria-hidden', 'inert'],
  })
  const options = { signal: listeners.signal, capture: true }
  for (const name of ['focusin', 'pointerover']) document.addEventListener(name, show, options)
  for (const name of ['focusout', 'pointerout', 'pointerdown', 'scroll', 'click'])
    document.addEventListener(name, hide, options)
  window.addEventListener('resize', hide, options)
  document.addEventListener('keydown', cycle, options)
})
onUnmounted(() => {
  observer.disconnect()
  listeners.abort()
  hide()
  clearTimeout(hideMessage)
})
</script>
<template>
  <div class="toast" :class="{ show: message }" role="status" aria-live="polite">
    <span class="toast-text">{{ message }}</span>
  </div>
  <div ref="tip" class="n-tooltip" :class="{ show: hint }" role="tooltip" :aria-hidden="!hint">
    {{ hint }}
  </div>
</template>
