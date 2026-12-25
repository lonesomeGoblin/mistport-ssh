<script setup lang="ts">
import { onMounted, reactive, shallowRef, useTemplateRef } from 'vue'
import { createModel, validateModel, type Model, type ModelForm } from './models'

const props = defineProps<{ models: readonly Model[]; item: Model | null }>()
const emit = defineEmits<{ close: []; save: [model: Model] }>()
const { item } = props
const demo = import.meta.env.MODE === 'fixture'
const error = shallowRef('')
const name = useTemplateRef<HTMLInputElement>('name')
const fields = reactive<ModelForm>({
  providerType: item?.providerType ?? 'local',
  name: item?.name ?? '',
  context: item?.context ?? '32K',
  tags: item?.tags.join(', ') ?? '',
  provider: item?.providerType === 'api' ? item.provider : '',
  endpoint:
    item?.providerType === 'api' ? 'https://' + item.endpoint.replace(/^https:\/\//i, '') : '',
})
function save() {
  error.value = validateModel(fields, props.models, item?.id)
  if (error.value) return
  emit('save', createModel(fields, item?.id ?? crypto.randomUUID()))
}
onMounted(() => name.value?.focus())
</script>

<template>
  <div class="modal add-model-modal open" id="addModelModal" @click.self="emit('close')">
    <form
      class="add-model-form-card"
      role="dialog"
      aria-modal="true"
      aria-labelledby="addModelTitle"
      @submit.prevent="save"
    >
      <div class="add-model-form-head">
        <span class="add-model-form-icon"
          ><svg
            class="ic"
            width="17"
            height="17"
            viewBox="0 0 24 24"
            fill="none"
            stroke="currentColor"
            stroke-width="1.7"
            stroke-linecap="round"
            stroke-linejoin="round"
          >
            <rect x="7" y="7" width="10" height="10" rx="2" />
            <path d="M9 3v3M15 3v3M9 18v3M15 18v3M3 9h3M3 15h3M18 9h3M18 15h3M20 4v4M18 6h4" /></svg
        ></span>
        <div class="add-model-head-copy">
          <div class="add-model-title" id="addModelTitle">{{ item ? '编辑模型' : '添加模型' }}</div>
          <div class="add-model-sub">配置本地模型或 API 提供商，配置仅在当前窗口生效</div>
        </div>
        <button
          class="icon-btn"
          type="button"
          id="closeAddModel"
          aria-label="关闭模型表单"
          @click="emit('close')"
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
          >
            <path d="M6 6l12 12M18 6 6 18" />
          </svg>
        </button>
      </div>
      <div class="add-model-form-body">
        <section class="add-model-section">
          <div class="add-model-section-title">模型来源</div>
          <div class="model-source-switch" role="group" aria-label="模型来源">
            <button
              class="model-source-btn"
              :class="{ active: fields.providerType === 'local' }"
              :aria-pressed="fields.providerType === 'local'"
              type="button"
              @click="fields.providerType = 'local'"
            >
              本地模型
            </button>
            <button
              class="model-source-btn"
              :class="{ active: fields.providerType === 'api' }"
              :aria-pressed="fields.providerType === 'api'"
              type="button"
              @click="fields.providerType = 'api'"
            >
              API 提供商
            </button>
          </div>
        </section>
        <section class="add-model-section">
          <div class="add-model-section-title">基本信息</div>
          <div class="form-grid">
            <label class="fld full"
              ><span class="field-label">模型名称</span
              ><input
                class="field-input"
                ref="name"
                v-model="fields.name"
                id="newModelName"
                placeholder="例如 llama3.1:8b"
                maxlength="128"
                autocomplete="off"
            /></label>
            <label class="fld"
              ><span class="field-label">上下文窗口</span
              ><input
                class="field-input"
                v-model="fields.context"
                id="newModelContext"
                placeholder="例如 32K"
                maxlength="16"
                autocomplete="off"
            /></label>
            <label class="fld"
              ><span class="field-label">标签</span
              ><input
                class="field-input"
                v-model="fields.tags"
                id="newModelTags"
                placeholder="例如 代码, 推理"
                maxlength="128"
                autocomplete="off"
            /></label>
          </div>
        </section>
        <section
          v-if="fields.providerType === 'api'"
          class="add-model-section"
          id="addModelApiSection"
        >
          <div class="add-model-section-title">API 配置</div>
          <div class="form-grid">
            <label class="fld"
              ><span class="field-label">提供商名称</span
              ><input
                class="field-input"
                id="newModelProvider"
                v-model="fields.provider"
                placeholder="例如 DeepSeek"
                maxlength="64"
                autocomplete="off"
            /></label>
            <label v-if="demo" class="fld"
              ><span class="field-label">API Key</span
              ><input class="field-input" disabled placeholder="凭据库尚未接入"
            /></label>
            <p v-else class="add-model-source-note">
              仅支持兼容 OpenAI 的 HTTPS 基址。授权发送后，通过 Windows 提供 API 密钥。
            </p>
            <label class="fld full"
              ><span class="field-label">{{ demo ? '接口地址' : '接口基址' }}</span
              ><input
                class="field-input"
                v-model="fields.endpoint"
                id="newModelEndpoint"
                placeholder="https://api.example.com/v1"
                maxlength="512"
                autocomplete="off"
            /></label>
          </div>
        </section>
        <div v-else class="add-model-source-note" id="addModelLocalNote">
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
            <circle cx="12" cy="12" r="9" />
            <path d="M12 11v5M12 8h.01" /></svg
          ><span class="add-model-source-note-text">{{
            demo
              ? '当前仅预览本地模型配置，不连接 Ollama 服务。'
              : '仅连接本机 Ollama（127.0.0.1:11434）。请填写已安装的对话模型名称。'
          }}</span>
        </div>
        <p v-if="error" role="alert">{{ error }}</p>
      </div>
      <div class="add-model-form-foot">
        <span class="add-model-foot-note">配置仅在当前窗口生效</span>
        <div class="add-model-form-actions">
          <button class="modal-btn" id="cancelAddModel" type="button" @click="emit('close')">
            取消
          </button>
          <button class="modal-btn primary" id="saveAddModel" type="submit">
            {{ item ? '保存' : '添加模型' }}
          </button>
        </div>
      </div>
    </form>
  </div>
</template>
