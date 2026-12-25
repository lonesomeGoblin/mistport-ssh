<script setup lang="ts">
import { computed, nextTick, onMounted, shallowRef, useTemplateRef } from 'vue'
import type { Entry } from './workspace'
import { highlight, language } from './highlight'

const { entry, remote } = defineProps<{
  entry: Entry
  remote?: { writing: boolean; blocked: boolean }
}>()
const emit = defineEmits<{ edit: [value: string]; save: []; revert: [] }>()
const input = useTemplateRef<HTMLTextAreaElement>('input')
const cursor = shallowRef(0)
onMounted(() => input.value?.setSelectionRange(0, 0))
const left = shallowRef(0)
const top = shallowRef(0)
const text = computed(() => (entry.draft ?? entry.saved ?? '').replace(/\r\n?/g, '\n'))
const dirty = computed(() => entry.draft !== undefined)
const parts = computed(() => highlight(text.value))
const numbers = computed(() =>
  text.value
    .split('\n')
    .map((_, i) => i + 1)
    .join('\n'),
)
const position = computed(() => {
  const before = text.value.slice(0, cursor.value)
  return '行 ' + before.split('\n').length + '，列 ' + (before.length - before.lastIndexOf('\n'))
})
function caret() {
  cursor.value = input.value?.selectionEnd ?? 0
}
function edit() {
  if (input.value) emit('edit', input.value.value)
  caret()
}
function shortcut(event: KeyboardEvent) {
  if (
    !remote ||
    event.isComposing ||
    !(event.ctrlKey || event.metaKey) ||
    event.key.toLowerCase() !== 's'
  )
    return
  event.preventDefault()
  if (dirty.value && !remote.writing && !remote.blocked) emit('save')
}
function insertSpaces() {
  const source = input.value
  if (!source) return
  source.setRangeText('  ', source.selectionStart, source.selectionEnd, 'end')
  edit()
}
function scroll() {
  left.value = input.value?.scrollLeft ?? 0
  top.value = input.value?.scrollTop ?? 0
}
async function reset() {
  emit('revert')
  await nextTick()
  const source = input.value
  if (!source) return
  source.focus()
  source.setSelectionRange(0, 0)
  source.scrollTo(0, 0)
  caret()
}
</script>
<template>
  <section class="code-editor" @keydown="shortcut">
    <div class="edit-head">
      <span id="editName">{{ entry.name }}</span>
      <span id="editState" role="status" :class="{ pending: dirty }">{{
        remote?.writing ? '保存中' : dirty ? '未保存' : entry.modified ? '已保存' : '可编辑'
      }}</span>
      <button class="ghost-btn" id="editReset" :disabled="!dirty || remote?.writing" @click="reset">
        撤销修改
      </button>
      <button
        class="conn-connect-btn"
        id="editSave"
        :data-tooltip="remote ? '保存至远端 · Ctrl S' : '保存至本次预览 · Ctrl S'"
        :disabled="!dirty || remote?.writing || remote?.blocked"
        @click="emit('save')"
      >
        保存
      </button>
    </div>
    <div class="edit-canvas">
      <div class="gutter" aria-hidden="true">
        <pre :style="{ transform: 'translateY(' + -top + 'px)' }">{{ numbers }}</pre>
      </div>
      <div class="source-wrap">
        <pre
          id="codeMirror"
          aria-hidden="true"
          :style="{ transform: 'translate(' + -left + 'px,' + -top + 'px)' }"
        ><span v-for="(part,i) in parts" :key="i" :class="part.kind">{{part.text}}</span>{{'\n'}}</pre>
        <textarea
          ref="input"
          id="fileSource"
          spellcheck="false"
          autocomplete="off"
          autocapitalize="off"
          wrap="off"
          :aria-label="'编辑 ' + entry.name"
          :value="text"
          @input="edit"
          @scroll="scroll"
          @keyup="caret"
          @click="caret"
          @select="caret"
          @selectionchange="caret"
          @keydown.tab.exact.prevent="insertSpaces"
        ></textarea>
      </div>
    </div>
    <div class="file-statusbar">
      <span id="codeCursor">{{ position }}</span><span id="codeLanguage">{{
        language(entry.path)
      }}</span
      ><span>{{ remote ? 'UTF-8 · SFTP' : 'UTF-8 · 仅本次预览' }}</span>
    </div>
  </section>
</template>
