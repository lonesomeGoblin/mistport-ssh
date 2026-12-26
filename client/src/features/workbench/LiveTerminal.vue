<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, shallowRef, useTemplateRef, watch } from 'vue'
import { Terminal } from '@xterm/xterm'
import { FitAddon } from '@xterm/addon-fit'
import { SearchAddon, type ISearchResultChangeEvent } from '@xterm/addon-search'
import '@xterm/xterm/css/xterm.css'
import { bindTerminalInput } from './terminalInput'
import { encoder, maxInputBytes, pasteProblem, terminalText } from './terminalIO'

const props = defineProps<{
  terminalId: string
  visible: boolean
  searching: boolean
  stopped: boolean
}>()
const emit = defineEmits<{
  input: [bytes: Uint8Array]
  resize: [cols: number, rows: number]
  dismiss: []
  ready: []
  toast: [message: string]
}>()

const mount = useTemplateRef<HTMLDivElement>('mount')
const input = useTemplateRef<HTMLInputElement>('input')
const fit = new FitAddon()
const search = new SearchAddon()
let terminal: Terminal | undefined
let releaseInput: (() => void) | undefined
let observer: ResizeObserver | undefined
let frame = 0
let reported: { cols: number; rows: number } | undefined
const pending = new Set<(error: Error) => void>()

function write(bytes: Uint8Array): Promise<void> {
  return new Promise((resolve, reject) => {
    if (!terminal) {
      reject(new Error('终端已关闭'))
      return
    }
    pending.add(reject)
    try {
      terminal.write(bytes, () => {
        if (pending.delete(reject)) resolve()
      })
    } catch {
      pending.delete(reject)
      reject(new Error('终端输出失败'))
    }
  })
}

async function copy() {
  if (!terminal || !props.visible || !navigator.userActivation.isActive)
    throw new Error('未授权复制')
  await navigator.clipboard.writeText(terminalText(terminal.buffer.active))
}

function clear() {
  query.value = ''
  terminal?.clearSelection()
  terminal?.clear()
  if (props.visible && !props.stopped) terminal?.focus()
}

defineExpose({ write, copy, clear })

function send(bytes: Uint8Array) {
  if (!terminal || !props.visible || props.stopped || !bytes.length) return
  if (bytes.length > maxInputBytes) {
    emit('toast', '输入内容过长，请分段输入')
    return
  }
  emit('input', bytes)
}

// Consume the native event before either of xterm's paste listeners can use it.
function paste(event: ClipboardEvent) {
  if (!terminal || props.stopped || !props.visible) return
  if (
    !event.isTrusted ||
    event.target !== terminal.textarea ||
    document.activeElement !== event.target
  ) {
    emit('toast', '已阻止未经授权的粘贴')
    return
  }
  const text = event.clipboardData?.getData('text/plain')
  if (!text) return
  const problem = pasteProblem(text, terminal.modes.bracketedPasteMode)
  if (problem) emit('toast', problem)
  else terminal.paste(text)
}

// Only the checked paste path above may send clipboard text. Prevent synthesized
// key, composition and edit events from taking a different path through xterm.
function guardInput(event: Event) {
  const transfer =
    event instanceof InputEvent && /^(insertFromPaste|insertFromDrop)/.test(event.inputType)
  if (event.isTrusted && !transfer) return
  event.stopPropagation()
  event.preventDefault()
}

// The xterm block cursor has two discrete colors. Advancing its own keyframes
// at the two visible steps cuts idle rendering work in WebView2.
let stopBlink: (() => void) | undefined
function stepCursor(event: AnimationEvent) {
  const cursor = event.target
  if (
    !(cursor instanceof HTMLElement) ||
    !cursor.classList.contains('xterm-cursor-blink') ||
    !event.animationName.startsWith('blink_block_')
  )
    return
  const blink = cursor
    .getAnimations()
    .find((a) => a instanceof CSSAnimation && a.animationName === event.animationName)
  if (!blink || blink.playState !== 'running' || blink.effect?.getTiming().duration !== 1000) return

  stopBlink?.()
  blink.pause()
  blink.currentTime = 0
  const timer = window.setInterval(() => {
    if (!cursor.isConnected || blink.playState !== 'paused') return stop()
    blink.currentTime = blink.currentTime === 0 ? 500 : 0
  }, 500)
  const stop = () => {
    window.clearInterval(timer)
    blink.removeEventListener('cancel', stop)
    if (stopBlink === stop) stopBlink = undefined
  }
  blink.addEventListener('cancel', stop)
  stopBlink = stop
}

function fitToView() {
  if (frame || !props.visible) return
  frame = requestAnimationFrame(() => {
    frame = 0
    if (!terminal || !props.visible || !mount.value?.clientWidth || !mount.value.clientHeight)
      return
    const size = fit.proposeDimensions()
    if (!size || !Number.isInteger(size.cols) || !Number.isInteger(size.rows)) return
    const cols = Math.min(size.cols, 512)
    const rows = Math.min(size.rows, 256)
    if (cols !== terminal.cols || rows !== terminal.rows) terminal.resize(cols, rows)
    if (props.stopped || (reported?.cols === cols && reported.rows === rows)) return
    reported = { cols, rows }
    emit('resize', cols, rows)
  })
}

const query = shallowRef('')
const results = shallowRef<ISearchResultChangeEvent>()
const counter = computed(() => {
  if (!query.value) return '0/0'
  if (!results.value?.resultCount) return '无结果'
  const { resultIndex, resultCount } = results.value
  return resultIndex < 0 ? resultCount + '+' : resultIndex + 1 + '/' + resultCount
})
const decorations = {
  matchBackground: '#5c4824',
  matchOverviewRuler: '#fbbf24',
  activeMatchBackground: '#355bad',
  activeMatchColorOverviewRuler: '#5b8cff',
}

function find(direction: number) {
  if (!query.value || !terminal) return
  if (direction < 0) search.findPrevious(query.value, { decorations })
  else search.findNext(query.value, { decorations, incremental: direction === 0 })
}

watch(query, (text) => {
  if (text) find(0)
  else {
    results.value = undefined
    search.clearDecorations()
    terminal?.clearSelection()
  }
})

function syncView() {
  if (!terminal) return
  terminal.options.disableStdin = props.stopped || !props.visible
  if (!props.visible || !props.searching) query.value = ''
  if (props.stopped || !props.visible) terminal.blur()
  if (!props.visible) return
  fitToView()
  if (props.searching) input.value?.focus({ preventScroll: true })
  else if (!props.stopped) terminal.focus()
}
watch([() => props.visible, () => props.searching, () => props.stopped], syncView, {
  flush: 'post',
})

onMounted(() => {
  const host = mount.value
  if (!host) return
  const term = new Terminal({
    // Search decorations require the proposed registerDecoration API in xterm 6.
    allowProposedApi: true,
    disableStdin: props.stopped || !props.visible,
    allowTransparency: true,
    scrollback: 3000,
    fontFamily: getComputedStyle(host).fontFamily,
    fontSize: 12,
    lineHeight: 1.64,
    cursorBlink: true,
    cursorInactiveStyle: 'none',
    logLevel: 'off',
    linkHandler: { activate: () => {} },
    theme: {
      background: '#00000000',
      foreground: '#d3dceb',
      cursor: '#80a5ff',
      selectionBackground: '#5b8cff60',
      red: '#fb7185',
      yellow: '#fbbf24',
      green: '#4ade80',
      blue: '#5b8cff',
      cyan: '#7dd3fc',
    },
  })
  terminal = term
  // Intercept complete sequences in the streaming parser, including split OSC frames.
  for (const code of [0, 1, 2, 8, 52]) term.parser.registerOscHandler(code, () => true)
  term.loadAddon(fit)
  term.loadAddon(search)
  term.open(host)
  releaseInput = bindTerminalInput(term, (message) => emit('toast', message))
  term.attachCustomKeyEventHandler((event) => {
    if (props.stopped || !props.visible) return false
    if (event.altKey || !(event.ctrlKey || event.metaKey)) return true
    return !['f', 'k', 'v'].includes(event.key.toLowerCase())
  })
  term.onData((text) => send(encoder.encode(text)))
  term.onBinary((data) => send(Uint8Array.from(data, (char) => char.charCodeAt(0))))
  search.onDidChangeResults((update) => (results.value = update))
  observer = new ResizeObserver(fitToView)
  observer.observe(host)
  syncView()
  emit('ready')
})

onBeforeUnmount(() => {
  stopBlink?.()
  observer?.disconnect()
  cancelAnimationFrame(frame)
  for (const reject of pending) reject(new Error('终端已关闭'))
  pending.clear()
  releaseInput?.()
  terminal?.dispose()
  terminal = undefined
})
</script>
<template>
  <section
    class="view view-terminal"
    :class="{ active: visible }"
    :data-terminal-id="terminalId"
    :inert="!visible"
    data-view-panel="terminal"
    :id="visible ? 'panel-terminal' : undefined"
    role="tabpanel"
    aria-label="终端"
  >
    <div class="term-findbar" :id="visible ? 'termFindbar' : undefined" :hidden="!searching">
      <svg
        class="ic"
        width="13"
        height="13"
        viewBox="0 0 24 24"
        fill="none"
        stroke="currentColor"
        stroke-width="1.7"
        stroke-linecap="round"
        stroke-linejoin="round"
      >
        <circle cx="11" cy="11" r="6.5" />
        <path d="m20 20-3.6-3.6" />
      </svg>
      <input
        ref="input"
        class="term-find-input"
        :id="visible ? 'termFindInput' : undefined"
        v-model="query"
        maxlength="256"
        autocomplete="off"
        type="text"
        placeholder="查找终端输出…"
        aria-label="查找终端输出"
        @keydown.enter.prevent="!$event.isComposing && find($event.shiftKey ? -1 : 1)"
      />
      <span class="term-find-count" :id="visible ? 'termFindCount' : undefined" role="status">{{
        counter
      }}</span>
      <button
        v-for="nav in [
          { label: '上一个匹配', step: -1 },
          { label: '下一个匹配', step: 1 },
        ]"
        :key="nav.step"
        class="term-find-btn"
        type="button"
        :aria-label="nav.label"
        :data-tooltip="nav.label"
        :disabled="!results?.resultCount"
        @click="find(nav.step)"
      >
        <svg
          class="ic"
          width="12"
          height="12"
          viewBox="0 0 24 24"
          fill="none"
          stroke="currentColor"
          stroke-width="1.9"
          stroke-linecap="round"
          stroke-linejoin="round"
        >
          <path :d="nav.step === -1 ? 'm6 14 6-6 6 6' : 'm6 10 6 6 6-6'" />
        </svg>
      </button>
      <button
        class="term-find-btn"
        :id="visible ? 'termFindClose' : undefined"
        type="button"
        aria-label="关闭搜索"
        data-tooltip="关闭"
        @click="emit('dismiss')"
      >
        <svg
          class="ic"
          width="12"
          height="12"
          viewBox="0 0 24 24"
          fill="none"
          stroke="currentColor"
          stroke-width="1.9"
          stroke-linecap="round"
        >
          <path d="M6 6l12 12M18 6 6 18" />
        </svg>
      </button>
    </div>
    <div class="terminal live-terminal" role="log" aria-label="终端输出" aria-live="off">
      <div
        ref="mount"
        class="term-mount"
        @animationstart="stepCursor"
        @keydown.capture="guardInput"
        @keypress.capture="guardInput"
        @keyup.capture="guardInput"
        @beforeinput.capture="guardInput"
        @input.capture="guardInput"
        @compositionstart.capture="guardInput"
        @compositionupdate.capture="guardInput"
        @compositionend.capture="guardInput"
        @paste.capture.stop.prevent="paste"
        @copy.capture.stop.prevent
        @cut.capture.stop.prevent
        @dragover.capture.stop.prevent
        @drop.capture.stop.prevent
      ></div>
    </div>
  </section>
</template>

<style scoped>
.live-terminal {
  overflow: hidden;
  isolation: isolate;
}
.term-mount {
  height: 100%;
}
/* xterm also assigns .terminal to its root. Apply MP-1 padding and background only once. */
.term-mount :deep(.xterm) {
  padding: 0;
  overflow: hidden;
  background: transparent;
  line-height: normal;
}
.term-findbar {
  max-width: calc(100% - 24px);
}
.term-find-input {
  min-width: 0;
}
</style>
