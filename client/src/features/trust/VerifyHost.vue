<script setup lang="ts">
import { computed, onMounted, onBeforeUnmount, shallowRef, useTemplateRef } from 'vue'
import type { Host } from '../../domain/types'
import type { Challenge, verifyHost } from '../../gateways/verification'
import TrustDialog from './TrustDialog.vue'

const props = defineProps<{ host: Host; jump?: Host; verify: typeof verifyHost }>()
const endpoint = computed(() => props.jump ?? props.host)
const emit = defineEmits<{ verified: []; finish: [message?: string] }>()
const dialog = useTemplateRef<HTMLDialogElement>('progress')
const challenge = shallowRef<Challenge>()
const saving = shallowRef(false)
let current: ReturnType<typeof verifyHost> | undefined
let active = true

function accept() {
  if (!challenge.value?.challengeId || saving.value) return
  saving.value = true
  current?.accept()
}
function cancel() {
  if (!saving.value) current?.cancel()
}

onMounted(async () => {
  dialog.value?.showModal()
  try {
    current = props.verify(
      props.host,
      (result) => {
        if (!active) return
        dialog.value?.close()
        challenge.value = result
      },
      props.jump,
    )
    const message = await current.done
    if (!active) return
    if (current.verified) emit('verified')
    else emit('finish', message)
  } catch {
    if (active) emit('finish', '无法启动主机核验')
  }
})
onBeforeUnmount(() => {
  active = false
  current?.cancel()
  dialog.value?.close()
})
</script>

<template>
  <TrustDialog
    v-if="challenge"
    :key="challenge.challengeId ?? 'blocked'"
    :prompt="challenge.prompt"
    @cancel="cancel"
    @accept="accept"
  />
  <dialog
    v-else
    ref="progress"
    aria-labelledby="verification-heading"
    @cancel.prevent="cancel"
    @keydown.stop
  >
    <h2 id="verification-heading">正在核验{{ jump ? '跳板机' : '目标主机' }}身份</h2>
    <code
      >{{ endpoint.host.includes(':') ? '[' + endpoint.host + ']' : endpoint.host }}:{{
        endpoint.port
      }}</code
    >
    <p>仅核对 SSH 主机指纹，不发送登录信息。</p>
    <button autofocus type="button" class="modal-btn" @click="cancel">取消核验</button>
  </dialog>
</template>

<style scoped>
dialog {
  margin: auto;
  width: min(460px, 100vw - 32px);
  padding: 20px;
  color: var(--text);
  border-radius: 16px;
  border: 1px solid var(--glass-border);
  background: linear-gradient(155deg, #182335f5, #101622f5);
  box-shadow: 0 14px 42px #0003;
}
dialog::backdrop {
  background: rgb(0 0 0 / 48%);
}
h2 {
  font-size: 16px;
  margin: 0 0 14px;
}
code {
  font: 12px var(--font-mono);
  overflow-wrap: anywhere;
}
p {
  color: var(--text-2);
}
button {
  display: block;
  margin-left: auto;
}
</style>
