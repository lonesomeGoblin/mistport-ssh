<script setup lang="ts">
import { onMounted, onBeforeUnmount, shallowRef, useTemplateRef } from 'vue'
import { authentication } from '../directory/hosts'
import type { Host } from '../../domain/types'
import type { Address } from '../../domain/liveSessions'
import { loginHost } from '../../gateways/login'
import type { Challenge } from '../../gateways/verification'
import TrustDialog from './TrustDialog.vue'
import { closePty } from '../../gateways/pty'

const props = defineProps<{ host: Host; jump?: Host }>()
const emit = defineEmits<{ close: []; connected: [address: Address]; toast: [message: string] }>()
const dialog = useTemplateRef<HTMLDialogElement>('dialog')
const pending = shallowRef(false)
const stopping = shallowRef(false)
const message = shallowRef('')
const challenge = shallowRef<Challenge>()
function accept() {
  if (stopping.value || !challenge.value?.challengeId) return
  challenge.value = undefined
  current?.accept()
}
let current: ReturnType<typeof loginHost> | undefined
let mounted = true
function cancel() {
  if (!current) {
    emit('close')
    return
  }
  challenge.value = undefined
  stopping.value = true
  current.cancel()
}
async function submit(manual: boolean) {
  if (pending.value || message.value) return
  pending.value = true
  try {
    current = loginHost(
      props.host,
      manual,
      props.jump
        ? {
            jump: props.jump,
            show(result) {
              if (mounted && !stopping.value) challenge.value = result
            },
          }
        : undefined,
    )
    const outcome = await current.done
    current = undefined
    if ('address' in outcome) {
      if (!mounted || stopping.value) {
        await closePty(outcome.address)
        if (mounted) emit('close')
      } else emit('connected', outcome.address)
    } else if (mounted) {
      if (outcome.message) message.value = outcome.message
      else emit('close')
    }
  } catch {
    if (mounted) message.value = '无法建立登录会话，请重试。'
    else emit('toast', '无法确认会话已关闭')
  } finally {
    challenge.value = undefined
    pending.value = false
  }
}
onMounted(() => dialog.value?.showModal())
onBeforeUnmount(() => {
  mounted = false
  current?.cancel()
  dialog.value?.close()
})
</script>
<template>
  <TrustDialog v-if="challenge" :prompt="challenge.prompt" @accept="accept" @cancel="cancel" />
  <dialog ref="dialog" aria-labelledby="login-title" @keydown.stop @cancel.prevent="cancel">
    <h2 id="login-title">
      {{
        message ? '登录未完成' : pending ? '正在连接' : jump ? '跳板机指纹已核验' : '主机指纹已核验'
      }}
    </h2>
    <dl>
      <template v-for="endpoint in jump ? [jump, host] : [host]" :key="endpoint.id">
        <dt>{{ endpoint.id === host.id ? '目标主机' : '跳板机' }}</dt>
        <dd>
          <code
            >{{ endpoint.user }}@{{
              endpoint.host.includes(':') ? '[' + endpoint.host + ']' : endpoint.host
            }}:{{ endpoint.port }}</code
          >
        </dd>
        <dt>认证方式</dt>
        <dd>{{ authentication[endpoint.auth] }}</dd>
      </template>
    </dl>
    <p v-if="message" role="alert">{{ message }}</p>
    <p v-else-if="pending" role="status">
      {{
        stopping
          ? '正在取消。如文件或凭据窗口仍打开，请将它关闭。'
          : '正在核对服务器身份并请求终端。'
      }}
    </p>
    <p v-else-if="jump">
      登录跳板机后，将通过它核验目标主机指纹。核验通过后才会登录目标主机。两端分别认证，不转发
      Agent，失败时不会直连。
    </p>
    <p v-else-if="host.auth === 'agent'">
      使用系统 SSH Agent 中唯一的 Ed25519 身份登录。不会转发 Agent。
    </p>
    <p v-else-if="host.auth === 'key' || host.auth === 'cert'">
      请在系统窗口选择本机 OpenSSH Ed25519 私钥{{
        host.auth === 'cert' ? '，再选择匹配的 OpenSSH 用户证书' : ''
      }}。加密私钥需输入口令，仅本次使用。
    </p>
    <p v-else>
      可使用本机已保存的密码。没有可用凭据时，系统会打开凭据窗口。只有勾选保存且登录成功后才会保存密码。
    </p>
    <footer>
      <button
        type="button"
        autofocus
        class="modal-btn"
        :disabled="pending && stopping"
        @click="cancel"
      >
        {{ pending ? '取消连接' : '返回连接中心' }}
      </button>
      <template v-if="!pending && !message">
        <button
          v-if="host.auth === 'password' || jump?.auth === 'password'"
          type="button"
          class="modal-btn"
          @click="submit(true)"
        >
          打开凭据窗口
        </button>
        <button type="button" class="modal-btn primary" @click="submit(false)">
          {{
            jump
              ? '通过跳板机登录'
              : host.auth === 'key' || host.auth === 'cert'
                ? '选择文件并登录'
                : '登录并打开终端'
          }}
        </button>
      </template>
    </footer>
  </dialog>
</template>
<style scoped>
dialog {
  margin: auto;
  width: min(530px, 100vw - 32px);
  max-height: calc(100vh - 32px);
  color: var(--text);
  border-radius: 16px;
  border: 1px solid var(--glass-border);
  background: linear-gradient(155deg, #182335f5, #101622f5);
  box-shadow: 0 14px 42px #0003;
  padding: 20px;
}
dialog::backdrop {
  background: rgb(0 0 0 / 48%);
}
h2 {
  margin: 0;
  font-size: 16px;
  font-weight: 600;
}
dl {
  display: grid;
  grid-template-columns: 76px minmax(0, 1fr);
  gap: 9px;
  margin: 16px 0;
}
dt {
  color: var(--muted);
  font-size: 12px;
}
dd {
  margin: 0;
  overflow-wrap: anywhere;
}
code {
  font: 12px var(--font-mono);
}
p {
  line-height: 1.7;
  color: var(--text-2);
}
[role='alert'] {
  color: var(--rose);
}
footer {
  display: flex;
  align-items: center;
  gap: 10px;
  flex-wrap: wrap;
  justify-content: flex-end;
  border-top: 1px solid var(--hairline);
  padding-top: 14px;
}
</style>
