<script setup lang="ts">
import { onMounted, shallowRef, useTemplateRef } from 'vue'
import { fileName } from './workspace'
const { kind, path, remote } = defineProps<{
  kind: 'create' | 'rename' | 'remove' | 'mkdir' | 'discard'
  path: string
  remote?: boolean
}>()
const emit = defineEmits<{ cancel: []; confirm: [name: string] }>()
const name = shallowRef(kind === 'rename' ? fileName(path) : '')
const dialog = useTemplateRef<HTMLDialogElement>('dialog')
const label = {
  create: remote ? '新建文件' : '新建目录',
  mkdir: '新建目录',
  rename: '重命名',
  remove: '删除',
  discard: '放弃草稿',
}[kind]
const destructive = kind === 'remove' || kind === 'discard'
const question = remote
  ? {
      create: '在此远程目录新建空文件，不覆盖已有文件。',
      mkdir: '在此远程目录新建文件夹。',
      rename: '确认重命名以下远程路径？不会替换已有文件。',
      remove: '确认永久删除以下远程文件或空目录？此操作无法撤销。',
      discard: '放弃本地草稿？此操作无法撤销，不会修改远端。',
    }[kind]
  : kind === 'remove'
    ? '从本次预览移除以下路径及其所有内容？'
    : '本次预览'
onMounted(() => {
  dialog.value?.showModal()
  dialog.value?.querySelector('input')?.select()
})
</script>
<template>
  <Teleport to="body">
    <dialog ref="dialog" aria-labelledby="operationLabel" @cancel.prevent="emit('cancel')">
      <form @submit.prevent="emit('confirm', name)">
        <strong id="operationLabel">{{ label }}</strong>
        <p>
          {{ question }} <bdi class="target">{{ path }}</bdi>
        </p>
        <input
          v-if="!destructive"
          v-model="name"
          aria-label="名称"
          autofocus
          required
          maxlength="255"
          autocomplete="off"
        />
        <div>
          <button class="ghost-btn" type="button" @click="emit('cancel')">取消</button>
          <button :class="destructive ? 'danger ghost-btn' : 'conn-connect-btn'" type="submit">
            {{ label }}
          </button>
        </div>
      </form>
    </dialog>
  </Teleport>
</template>
<style scoped>
.target {
  white-space: break-spaces;
}
dialog {
  margin: auto;
  color: var(--text);
  background: #151c2b;
  border: 1px solid var(--glass-border);
  border-radius: 16px;
  padding: 18px;
  width: min(380px, 92vw);
}
dialog::backdrop {
  background: rgba(0, 0, 0, 0.48);
}
form {
  display: grid;
  gap: 14px;
}
form p {
  color: var(--text-2);
  overflow-wrap: anywhere;
}
form input {
  background: rgba(0, 0, 0, 0.3);
  color: var(--text);
  border: 1px solid var(--glass-border);
  border-radius: 8px;
  padding: 8px;
  width: 100%;
}
form div {
  display: flex;
  justify-content: flex-end;
  gap: 8px;
}
.danger {
  color: var(--rose);
}
</style>
