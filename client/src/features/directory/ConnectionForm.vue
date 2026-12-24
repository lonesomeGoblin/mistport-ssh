<script setup lang="ts">
import { computed, onMounted, reactive, useTemplateRef } from 'vue'
import { authMethods as methods, type Host } from '../../domain/types'
import MpSelect from '../../ui/MpSelect.vue'
import { authentication, groups, jumpChoices, validateHost } from './hosts'

const props = defineProps<{ host: Host; hosts: Host[]; fixture: boolean; saving: boolean }>()
const emit = defineEmits<{
  cancel: []
  save: [host: Host, connect: boolean]
  toast: [message: string]
}>()
const card = useTemplateRef<HTMLDivElement>('card')
const nameField = useTemplateRef<HTMLInputElement>('nameField')
const draft = reactive({ ...props.host })
const options = (values: string[]) => values.map((value) => ({ label: value, value }))
const groupOptions = options(groups)
const jumps = computed(() => [
  { label: '无', value: '' },
  ...jumpChoices(props.hosts, draft.id).map((host) => ({ label: host.name, value: host.id })),
])
const keys = computed(() =>
  options([...new Set(props.hosts.map((host) => host.key).filter(Boolean))]),
)
if (!draft.key) draft.key = keys.value[0]?.value ?? ''

function moveAuth(event: KeyboardEvent) {
  const index = methods.indexOf(draft.auth)
  const target = new Map([
    ['ArrowLeft', (index + methods.length - 1) % methods.length],
    ['ArrowRight', (index + 1) % methods.length],
    ['Home', 0],
    ['End', methods.length - 1],
  ]).get(event.key)
  if (target === undefined) return
  event.preventDefault()
  const method = methods[target]
  if (method) draft.auth = method
  card.value?.querySelectorAll<HTMLButtonElement>('[role=tab]')[target]?.focus()
}

function save(connect: boolean) {
  if (props.saving) return
  const result = validateHost(draft, props.hosts, props.fixture ? 'sample' : 'native')
  if (!result.valid) {
    emit('toast', result.message)
    card.value?.querySelector<HTMLElement>('#' + result.field)?.focus()
    return
  }
  emit('save', result.host, connect)
}

onMounted(() => nameField.value?.focus({ preventScroll: true }))
</script>

<template>
  <Teleport to="body">
    <div
      class="modal form-modal open"
      id="connectionFormModal"
      @click.self="emit('cancel')"
      @keydown.esc.stop.prevent="emit('cancel')"
    >
      <div
        class="conn-form-card"
        role="dialog"
        aria-modal="true"
        :aria-busy="saving"
        aria-labelledby="connFormTitle"
        ref="card"
      >
        <div class="conn-form-head">
          <div class="conn-form-head-copy">
            <div class="conn-title" id="connFormTitle">{{ host.id ? '编辑连接' : '新建 SSH' }}</div>
            <div class="conn-sub">
              {{
                fixture
                  ? '凭据仅保存在本机，不会上传云端'
                  : '登录前核对指纹，密码仅通过系统窗口输入'
              }}
            </div>
          </div>
          <button
            class="icon-btn"
            id="closeConnectionForm"
            :disabled="saving"
            type="button"
            aria-label="关闭连接表单"
            @click="emit('cancel')"
          >
            <svg
              class="ic"
              width="15"
              height="15"
              viewBox="0 0 24 24"
              fill="none"
              stroke="currentColor"
              stroke-width="1.8"
              stroke-linecap="round"
              aria-hidden="true"
            >
              <path d="M6 6l12 12M18 6 6 18" />
            </svg>
          </button>
        </div>
        <div class="conn-form-body" :inert="saving">
          <section class="form-section">
            <div class="form-section-title">基本信息</div>
            <div class="form-grid indent">
              <label class="fld full"
                ><span class="field-label">连接名称</span>
                <input
                  class="field-input"
                  id="connName"
                  ref="nameField"
                  v-model="draft.name"
                  type="text"
                  :placeholder="fixture && hosts[0] ? '例如 ' + hosts[0].name : '连接名称'"
                  autocomplete="off"
                />
              </label>
              <label class="fld"
                ><span class="field-label">主机地址</span>
                <input
                  class="field-input"
                  id="connHost"
                  v-model="draft.host"
                  type="text"
                  :placeholder="fixture && hosts[0] ? hosts[0].host : '主机名或 IP 地址'"
                  autocomplete="off"
                />
              </label>
              <label class="fld"
                ><span class="field-label">端口</span>
                <input
                  class="field-input"
                  id="connPort"
                  v-model="draft.port"
                  type="text"
                  inputmode="numeric"
                  autocomplete="off"
                />
              </label>
              <label class="fld"
                ><span class="field-label">用户名</span>
                <input
                  class="field-input"
                  id="connUser"
                  v-model="draft.user"
                  type="text"
                  placeholder="deploy"
                  autocomplete="off"
                />
              </label>
              <div class="fld">
                <span class="field-label">分组</span>
                <MpSelect
                  id="connGroup"
                  v-model="draft.group"
                  label="分组"
                  :options="groupOptions"
                />
              </div>
            </div>
          </section>
          <section class="form-section">
            <div class="form-section-title">认证方式</div>
            <div class="auth-tabs" role="tablist" aria-label="认证方式" @keydown="moveAuth">
              <button
                v-for="method in methods"
                :key="method"
                class="auth-tab"
                :class="{ active: draft.auth === method }"
                :aria-selected="draft.auth === method"
                :tabindex="draft.auth === method ? 0 : -1"
                type="button"
                role="tab"
                :data-auth="method"
                @click="draft.auth = method"
              >
                {{ authentication[method] }}
              </button>
            </div>
            <div class="auth-panel" :data-auth-panel="draft.auth">
              <div v-if="draft.auth === 'password'" class="form-grid">
                <label class="fld full"
                  ><span class="field-label">密码</span>
                  <input
                    class="field-input"
                    id="connPassword"
                    type="password"
                    readonly
                    :placeholder="fixture ? '仅保存在本机系统钥匙串' : '核验指纹后在系统窗口中输入'"
                    autocomplete="off"
                  />
                </label>
              </div>
              <div v-else-if="draft.auth === 'agent'" class="auth-note">
                <svg
                  class="ic"
                  width="14"
                  height="14"
                  viewBox="0 0 24 24"
                  fill="none"
                  stroke="currentColor"
                  stroke-width="1.7"
                  stroke-linecap="round"
                  stroke-linejoin="round"
                  aria-hidden="true"
                >
                  <circle cx="8" cy="15" r="4" />
                  <path d="m11 12 8-8M16 7l2 2M14 9l2 2" />
                </svg>
                <span class="auth-note-text"
                  >使用本机 SSH Agent 中已加载的密钥，无需在此保存私钥或口令。</span
                >
              </div>
              <div v-else-if="!fixture" class="auth-note">
                <span class="auth-note-text">
                  登录时通过系统窗口选择 OpenSSH Ed25519 私钥{{
                    draft.auth === 'cert' ? '和匹配的用户证书' : ''
                  }}。每次连接单独选择，不保存文件路径或私钥口令。
                </span>
              </div>
              <div v-else class="form-grid">
                <label v-if="draft.auth === 'cert'" class="fld"
                  ><span class="field-label">证书文件</span>
                  <input
                    class="field-input"
                    id="connCert"
                    v-model="draft.cert"
                    type="text"
                    placeholder="证书文件路径"
                    autocomplete="off"
                  />
                </label>
                <div class="fld">
                  <span class="field-label">私钥文件</span>
                  <MpSelect
                    :id="draft.auth === 'key' ? 'connKey' : 'connCertKey'"
                    v-model="draft.key"
                    label="私钥文件"
                    :options="keys"
                  />
                </div>
                <label v-if="draft.auth === 'key'" class="fld"
                  ><span class="field-label">私钥口令</span>
                  <input
                    class="field-input"
                    id="connKeyPass"
                    type="password"
                    readonly
                    placeholder="如无口令可留空"
                    autocomplete="off"
                  />
                </label>
              </div>
            </div>
          </section>
          <section class="form-section">
            <div class="form-section-title">高级</div>
            <div class="form-grid indent">
              <div class="fld">
                <span class="field-label">跳板机</span>
                <MpSelect id="connJump" v-model="draft.jump" label="跳板机" :options="jumps" />
              </div>
              <label class="fld"
                ><span class="field-label">标签</span>
                <input
                  class="field-input"
                  id="connTags"
                  v-model="draft.tags"
                  type="text"
                  placeholder="例如 web, nginx"
                  autocomplete="off"
                />
              </label>
            </div>
          </section>
        </div>
        <div class="conn-form-foot">
          <span class="form-foot-note">{{
            saving ? '正在保存…' : fixture ? '凭据仅保存在本机' : '仅保存连接配置'
          }}</span>
          <div class="form-foot-actions">
            <button
              class="modal-btn"
              id="cancelConnectionForm"
              :disabled="saving"
              type="button"
              @click="emit('cancel')"
            >
              取消
            </button>
            <button
              class="modal-btn"
              id="saveConnection"
              type="button"
              :disabled="saving"
              @click="save(false)"
            >
              保存
            </button>
            <button
              class="modal-btn primary"
              id="saveAndConnect"
              type="button"
              :disabled="saving"
              @click="save(true)"
            >
              {{ fixture ? '保存并连接' : '保存并核验指纹' }}
            </button>
          </div>
        </div>
      </div>
    </div>
  </Teleport>
</template>
