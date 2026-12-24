<script setup lang="ts">
import { computed, nextTick, shallowRef, useTemplateRef, watch } from 'vue'
import { findRuns, type Run } from './terminal'
const { runs, searching } = defineProps<{ runs: Run[]; searching: boolean }>()
const emit = defineEmits<{ dismiss: [] }>()
const query = shallowRef('')
const index = shallowRef(0)
const input = useTemplateRef<HTMLInputElement>('input')
const output = useTemplateRef<HTMLElement>('output')
const matches = computed(() => findRuns(runs, query.value))
const counter = computed(() =>
  matches.value.count
    ? index.value + 1 + '/' + matches.value.count
    : query.value
      ? '无结果'
      : '0/0',
)
function step(delta: number) {
  if (matches.value.count)
    index.value = (index.value + delta + matches.value.count) % matches.value.count
}
watch(
  () => searching,
  async (open) => {
    if (!open) {
      query.value = ''
      return
    }
    await nextTick()
    input.value?.focus()
    input.value?.select()
  },
)
watch(matches, () => {
  index.value = 0
})
watch(
  [matches, index],
  () =>
    output.value
      ?.querySelector('.current')
      ?.scrollIntoView({ block: 'nearest', inline: 'nearest' }),
  { flush: 'post' },
)
</script>
<template>
  <section
    class="view view-terminal"
    data-view-panel="terminal"
    id="panel-terminal"
    role="tabpanel"
    aria-label="终端"
  >
    <div class="term-findbar" id="termFindbar" :hidden="!searching">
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
        id="termFindInput"
        v-model="query"
        type="text"
        placeholder="查找终端输出…"
        aria-label="查找终端输出"
        @keydown.enter.prevent="step($event.shiftKey ? -1 : 1)"
      />
      <span class="term-find-count" id="termFindCount" role="status">{{ counter }}</span>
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
        :disabled="!matches.count"
        @click="step(nav.step)"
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
        id="termFindClose"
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
    <div class="terminal" role="log" aria-label="终端输出" ref="output">
      <div class="term-body">
        <span
          v-for="(part, i) in matches.pieces"
          :key="i"
          :class="[part.style, { 'term-find-hit': part.match >= 0, current: part.match === index }]"
          >{{ part.text }}</span><span class="cursor"></span>
      </div>
    </div>
  </section>
</template>
