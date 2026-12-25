<script setup lang="ts">
import { computed, onMounted, shallowRef, useTemplateRef } from 'vue'
import type { RemotePage } from '../../gateways/sftp'
import type { RemoteDrafts } from './remoteFiles'

const { workspaceId, drafts, path, page } = defineProps<{
  workspaceId: string
  drafts: RemoteDrafts
  path: string | null
  page?: RemotePage
}>()
const emit = defineEmits<{ close: []; open: [path: string]; discard: [path: string] }>()
const paths = computed(() => drafts.paths(workspaceId))
const selected = shallowRef(path && paths.value.includes(path) ? path : paths.value[0])
const draft = computed(() => drafts.get(workspaceId, selected.value))
const dialog = useTemplateRef<HTMLDialogElement>('dialog')
onMounted(() => dialog.value?.showModal())
</script>

<template>
  <Teleport to="body">
    <dialog
      ref="dialog"
      class="draft-dialog"
      aria-label="未保存的草稿"
      @cancel.prevent="emit('close')"
    >
      <div class="draft-body">
        <strong>未保存的草稿</strong>
        <p>草稿仅保存在本窗口内存中，退出应用后清除。可复制下方内容自行保留。</p>
        <select v-model="selected" aria-label="草稿路径">
          <option v-for="item in paths" :key="item" :value="item">{{ item }}</option>
        </select>
        <template v-if="draft">
          <label
            >本地草稿<textarea readonly spellcheck="false" autocomplete="off" :value="draft.text" />
          </label>
          <label
            >编辑前原文<textarea
              readonly
              spellcheck="false"
              autocomplete="off"
              :value="draft.original.text"
            />
          </label>
          <label
            v-if="
              page?.kind === 'text' &&
              page.path === selected &&
              page.revision !== draft.original.revision
            "
            >远端重读版本<textarea
              readonly
              spellcheck="false"
              autocomplete="off"
              :value="page.text"
            />
          </label>
        </template>
        <footer>
          <button class="ghost-btn" @click="emit('close')">关闭</button>
          <button class="ghost-btn discard" :disabled="!draft" @click="emit('discard', selected)">
            放弃草稿
          </button>
          <button class="conn-connect-btn" :disabled="!draft" @click="emit('open', selected)">
            重新打开
          </button>
        </footer>
      </div>
    </dialog>
  </Teleport>
</template>

<style scoped>
.draft-dialog {
  margin: auto;
  color: var(--text);
  background: #151c2b;
  border: 1px solid var(--glass-border);
  border-radius: 16px;
  padding: 18px;
  width: min(620px, 92vw);
  max-height: 90vh;
}
.draft-dialog::backdrop {
  background: rgba(0, 0, 0, 0.48);
}
.draft-body {
  display: grid;
  grid-template-columns: minmax(0, 1fr);
  gap: 12px;
}
.draft-body p,
.draft-body label {
  color: var(--text-2);
  font-size: 12px;
}
.draft-body textarea,
.draft-body select {
  display: block;
  margin-top: 4px;
  width: 100%;
  color: var(--text);
  background: #101521;
  border: 1px solid var(--glass-border);
  border-radius: 8px;
  font: 12px/1.5 var(--font-mono);
  padding: 8px;
}
.draft-body textarea {
  height: clamp(64px, 14vh, 200px);
  resize: vertical;
}
.draft-body footer {
  display: flex;
  justify-content: flex-end;
  gap: 8px;
}
.discard {
  color: var(--rose);
}
</style>
