<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, shallowRef, useTemplateRef, watch } from 'vue'
import type { TrustPrompt } from './trust'

const props = defineProps<{ prompt: TrustPrompt }>()
const emit = defineEmits<{ accept: []; cancel: [] }>()
const dialog = useTemplateRef<HTMLDialogElement>('dialog')
const dismiss = useTemplateRef<HTMLButtonElement>('dismiss')
const checked = shallowRef(false)
let answered = false
const role = computed(() => (props.prompt.role === 'jump' ? '跳板机' : '目标主机'))
const address = computed(() => {
  const { host, port } = props.prompt
  return (host.includes(':') ? '[' + host + ']' : host) + ':' + port
})
const route = computed(() =>
  props.prompt.viaJump ? '本机 → 已核验的跳板机 → 目标主机' : '本机 → ' + role.value,
)

function cancel() {
  if (answered) return
  answered = true
  emit('cancel')
}

function accept() {
  if (answered || !checked.value || props.prompt.previous !== null) return
  answered = true
  emit('accept')
}

// A new challenge always needs a separate decision, even for the same endpoint.
watch(
  () => props.prompt,
  () => {
    checked.value = false
    answered = false
    dismiss.value?.focus({ preventScroll: true })
    dialog.value?.scrollTo(0, 0)
  },
  { deep: true },
)

onMounted(() => dialog.value?.showModal())
onBeforeUnmount(() => dialog.value?.close())
</script>

<template>
  <Teleport to="body">
    <dialog
      ref="dialog"
      aria-labelledby="trust-title"
      aria-describedby="trust-description"
      :class="{ blocked: prompt.previous }"
      @cancel.prevent="cancel"
      @keydown.stop
    >
      <h2 id="trust-title">
        <svg viewBox="0 0 24 24" aria-hidden="true">
          <path d="M12 2 4 5v6q0 7 8 11 8-4 8-11V5Z" />
          <path v-if="prompt.previous" d="M12 7v5m0 4v.1" />
          <path v-else d="m8 12 3 3 5-6" />
        </svg>
        {{ prompt.previous ? role + '指纹已变更，连接已阻止' : '核对' + role + '指纹' }}
      </h2>
      <p v-if="!prompt.previous" id="trust-description">
        这是首次连接。请通过可信渠道向管理员核对以下指纹，确认一致后再继续。
      </p>
      <dl>
        <dt>{{ role }}</dt>
        <dd>
          <code>{{ address }}</code>
        </dd>
        <template v-if="!prompt.previous">
          <dt>连接路径</dt>
          <dd>{{ route }}</dd>
        </template>
        <dt>密钥算法</dt>
        <dd>
          <code>{{ prompt.algorithm }}</code>
        </dd>
      </dl>
      <div class="fingerprint">
        <template v-if="prompt.previous">
          <small>上次信任</small>
          <code>{{ prompt.previous.fingerprint }}</code>
          <small class="received">本次收到</small>
        </template>
        <small v-else>主机指纹</small>
        <code>{{ prompt.fingerprint }}</code>
      </div>
      <p v-if="prompt.previous" id="trust-description">
        密钥可能已轮换，也可能连接到了另一台主机。请联系管理员核实。已保存的指纹未更改，尚未向{{
          role
        }}发送认证信息。
      </p>
      <label v-else>
        <input v-model="checked" type="checkbox" autocomplete="off" />
        <span>我已通过可信渠道核对完整指纹</span>
      </label>
      <footer>
        <button ref="dismiss" type="button" autofocus @click="cancel">
          {{ prompt.previous ? '返回连接中心' : '取消' }}
        </button>
        <button
          v-if="!prompt.previous"
          type="button"
          class="accept"
          :disabled="!checked"
          @click="accept"
        >
          信任并继续
        </button>
      </footer>
    </dialog>
  </Teleport>
</template>

<style scoped>
dialog {
  width: min(530px, 100vw - 32px);
  max-height: calc(100vh - 32px);
  margin: auto;
  border-radius: 16px;
  border: 1px solid var(--glass-border);
  box-shadow: 0 14px 42px #0003;
  background: linear-gradient(155deg, #182335f5, #101622f5);
  color: var(--text);
  padding: 20px;
}
dialog[open] {
  display: flex;
  flex-direction: column;
  gap: 14px;
}
dialog::backdrop {
  background: rgba(0, 0, 0, 0.48);
}
h2,
label,
footer {
  display: flex;
  align-items: center;
  gap: 10px;
  flex-wrap: wrap;
}
h2 {
  font-size: 16px;
  font-weight: 600;
  margin: 0;
}
svg {
  width: 21px;
  height: 21px;
  color: var(--accent);
  stroke: currentColor;
  fill: none;
  stroke-width: 1.7;
  stroke-linecap: round;
  stroke-linejoin: round;
}
.blocked svg,
.received {
  color: var(--rose);
}
p {
  margin: 0;
  line-height: 1.7;
  color: var(--text-2);
}
dl {
  display: grid;
  grid-template-columns: 76px minmax(0, 1fr);
  gap: 9px;
  margin: 0;
}
dt,
small {
  color: var(--muted);
  font-size: 12px;
}
dd {
  margin: 0;
  overflow-wrap: anywhere;
}
code {
  font-family: var(--font-mono);
  font-size: 12px;
  font-variant-ligatures: none;
  overflow-wrap: anywhere;
  user-select: text;
}
.fingerprint {
  padding: 11px 12px;
  background: #07090e88;
  border: 1px solid var(--hairline);
  border-radius: 9px;
  display: grid;
  gap: 6px;
}
label,
input {
  cursor: pointer;
}
label span {
  flex: 1;
  min-width: 128px;
}
input {
  width: 14px;
  height: 14px;
  margin: 0;
  accent-color: var(--accent);
}
input:not(:checked) {
  appearance: none;
  border: 1px solid var(--muted);
  border-radius: 4px;
}
footer {
  margin-top: auto;
  border-top: 1px solid var(--hairline);
  padding-top: 14px;
  justify-content: flex-end;
}
button {
  font-size: 12px;
  padding: 7px 12px;
  border-radius: 8px;
  border: 1px solid var(--hairline);
  color: var(--text-2);
}
button:disabled {
  opacity: 0.54;
  background: #263653;
  color: #bed1ff;
  cursor: not-allowed;
}
.accept:enabled {
  background: var(--accent);
  color: #07090e;
  font-weight: 600;
  border-color: transparent;
}
button:enabled:hover {
  border-color: var(--muted);
}
@media (max-width: 890px) {
  dialog {
    padding: 16px;
  }
  dl {
    grid-template-columns: 58px minmax(0, 1fr);
  }
}
</style>
