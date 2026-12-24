<script setup lang="ts">
import { onMounted, shallowRef, useTemplateRef } from 'vue'
import { fileName } from './workspace'
const { kind, path } = defineProps<{ kind: 'create' | 'rename' | 'remove'; path: string }>()
const emit = defineEmits<{ cancel: []; confirm: [name: string] }>()
const name = shallowRef(kind === 'rename' ? fileName(path) : '')
const dialog = useTemplateRef<HTMLDialogElement>('dialog')
const label = { create: '新建目录', rename: '重命名', remove: '删除' }[kind]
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
          {{ kind === 'remove' ? '从本次预览移除以下路径及其所有内容？' : '本次预览' }} {{ path }}
        </p>
        <input
          v-if="kind !== 'remove'"
          v-model="name"
          aria-label="名称"
          autofocus
          required
          maxlength="255"
          autocomplete="off"
        />
        <div>
          <button class="ghost-btn" type="button" @click="emit('cancel')">取消</button>
          <button
            :class="kind === 'remove' ? 'danger ghost-btn' : 'conn-connect-btn'"
            type="submit"
          >
            {{ label }}
          </button>
        </div>
      </form>
    </dialog>
  </Teleport>
</template>
<style scoped>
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
