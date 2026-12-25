<script setup lang="ts">
import { computed, nextTick, onMounted, onUnmounted, shallowRef, useTemplateRef } from 'vue'
import MpTabs from '../../ui/MpTabs.vue'
import ModelForm from './ModelForm.vue'
import ProviderIcon from './ProviderIcon.vue'
import type { Model } from './models'

const props = defineProps<{ models: readonly Model[]; active: string }>()
const emit = defineEmits<{
  close: []
  select: [item: Model]
  save: [item: Model]
  remove: [id: string]
}>()
const demo = import.meta.env.MODE === 'fixture'
const tabs = [
  { value: 'all', label: '全部模型' },
  { value: 'local', label: '本地', accessibleName: '本地模型' },
  { value: 'api', label: 'API', accessibleName: 'API 模型' },
]
const filter = shallowRef('all')
const grid = useTemplateRef<HTMLDivElement>('grid')
const editing = shallowRef<Model | null>()
const deleting = shallowRef<Model>()
const providers = computed(() => new Set(props.models.map((model) => model.provider)).size)
const visible = computed(() =>
  props.models.filter((item) => filter.value === 'all' || item.providerType === filter.value),
)
async function save(item: Model) {
  const adding = editing.value === null
  emit('save', item)
  editing.value = undefined
  filter.value = 'all'
  await nextTick()
  if (adding && grid.value) grid.value.scrollTop = grid.value.scrollHeight
}
function remove() {
  if (!deleting.value) return
  emit('remove', deleting.value.id)
  deleting.value = undefined
}
function escape(event: KeyboardEvent) {
  if (event.key !== 'Escape' || event.isComposing) return
  event.stopPropagation()
  if (editing.value !== undefined) editing.value = undefined
  else if (deleting.value) deleting.value = undefined
  else emit('close')
}
onMounted(() => window.addEventListener('keydown', escape, true))
onUnmounted(() => window.removeEventListener('keydown', escape, true))
</script>

<template>
  <Teleport to="body">
    <div
      class="modal model-modal open"
      id="modelsModal"
      :inert="editing !== undefined || !!deleting"
      @click.self="emit('close')"
    >
      <div class="model-shell" role="dialog" aria-modal="true" aria-labelledby="modelManagerTitle">
        <div class="model-head">
          <div class="model-head-title">
            <span class="model-head-ic"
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
                <path d="M9 3v3M15 3v3M9 18v3M15 18v3M3 9h3M3 15h3M18 9h3M18 15h3" /></svg
            ></span>
            <div class="model-head-copy">
              <div class="model-title" id="modelManagerTitle">模型管理</div>
              <div class="model-sub" id="modelManagerSub">
                {{ models.length }} 个模型 · {{ providers }} 个提供方 ·
                {{ demo ? '本机优先' : '仅本次窗口' }}
              </div>
            </div>
          </div>
          <button
            class="icon-btn"
            id="closeModels"
            aria-label="关闭模型管理"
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
        <div class="model-toolbar">
          <MpTabs id="modelFilterTabs" v-model="filter" :options="tabs" aria-label="模型筛选">
            <template #icon="{ value }">
              <svg
                v-if="value === 'all'"
                class="ic"
                width="14"
                height="14"
                viewBox="0 0 24 24"
                fill="none"
                stroke="currentColor"
                stroke-width="1.7"
                stroke-linecap="round"
                stroke-linejoin="round"
              >
                <path d="m12 3 9 5-9 5-9-5 9-5Z" />
                <path d="m3 13 9 5 9-5" />
              </svg>
              <svg
                v-else-if="value === 'local'"
                class="ic"
                width="14"
                height="14"
                viewBox="0 0 24 24"
                fill="none"
                stroke="currentColor"
                stroke-width="1.7"
                stroke-linecap="round"
                stroke-linejoin="round"
              >
                <rect x="7" y="7" width="10" height="10" rx="2" />
                <path d="M9 3v3M15 3v3M9 18v3M15 18v3M3 9h3M3 15h3M18 9h3M18 15h3" />
              </svg>
              <svg
                v-else
                class="ic"
                width="14"
                height="14"
                viewBox="0 0 24 24"
                fill="none"
                stroke="currentColor"
                stroke-width="1.7"
                stroke-linecap="round"
                stroke-linejoin="round"
              >
                <path d="M7 18h10a4 4 0 0 0 .5-7.97A5.5 5.5 0 0 0 6.8 9.6 4.2 4.2 0 0 0 7 18Z" />
              </svg>
            </template>
          </MpTabs>
          <span class="model-toolbar-spacer"></span>
          <button class="conn-new-btn" id="addModelBtn" @click="editing = null">
            <svg
              class="ic"
              width="14"
              height="14"
              viewBox="0 0 24 24"
              fill="none"
              stroke="currentColor"
              stroke-width="1.9"
              stroke-linecap="round"
            >
              <path d="M12 5v14M5 12h14" />
            </svg>
            添加模型
          </button>
        </div>
        <div class="model-grid" id="modelGrid" ref="grid">
          <div v-if="!visible.length" class="model-empty">
            <b>没有符合条件的模型</b><span>切换筛选条件或添加新的模型</span>
          </div>
          <article
            v-for="item in visible"
            :key="item.id"
            class="model-card"
            :class="{ active: item.id === active }"
            :data-model-id="item.id"
          >
            <div class="model-card-head">
              <span class="model-card-ic" :class="{ api: item.providerType === 'api' }"
                ><ProviderIcon :type="item.providerType"
              /></span>
              <div class="model-card-title">
                <div class="model-card-name">{{ item.name }}</div>
                <div class="model-card-provider">{{ item.provider }} · {{ item.endpoint }}</div>
              </div>
              <span v-if="item.id === active" class="saved-tag"
                ><span class="dot"></span>当前使用</span
              >
            </div>
            <div class="model-card-tags">
              <span class="model-tag" v-for="tag in item.tags" :key="tag">{{ tag }}</span>
            </div>
            <div class="model-card-meta">
              <span class="model-meta-item">上下文 {{ item.context }}</span
              ><span class="model-meta-item">{{
                item.providerType === 'api' ? '远程 API' : '占用 ' + item.size
              }}</span>
            </div>
            <div class="model-card-foot">
              <span class="model-status" :class="{ idle: item.idle }"
                ><span class="dot"></span
                ><span class="model-status-label">{{ item.status }}</span></span
              >
              <div class="model-card-actions">
                <button
                  v-if="item.id !== active"
                  class="conn-connect-btn"
                  data-model-action="use"
                  @click="emit('select', item)"
                >
                  切换使用
                </button>
                <button
                  class="conn-icon-btn"
                  data-model-action="edit"
                  data-tooltip="编辑模型"
                  aria-label="编辑模型"
                  @click="editing = item"
                >
                  <svg
                    class="ic"
                    width="13"
                    height="13"
                    viewBox="0 0 24 24"
                    fill="none"
                    stroke="currentColor"
                    stroke-width="1.8"
                    stroke-linecap="round"
                    stroke-linejoin="round"
                  >
                    <path d="M4 20h4l10.5-10.5a2.1 2.1 0 0 0-3-3L5 17v3Z" />
                    <path d="m13.5 6.5 4 4" />
                  </svg>
                </button>
                <button
                  class="conn-icon-btn danger"
                  data-model-action="delete"
                  data-tooltip="删除模型"
                  aria-label="删除模型"
                  @click="deleting = item"
                >
                  <svg
                    class="ic"
                    width="13"
                    height="13"
                    viewBox="0 0 24 24"
                    fill="none"
                    stroke="currentColor"
                    stroke-width="1.8"
                    stroke-linecap="round"
                    stroke-linejoin="round"
                  >
                    <path d="M4 7h16M9 7V4.5h6V7M6.5 7l1 12.5h9L17.5 7M10 11v5M14 11v5" />
                  </svg>
                </button>
              </div>
            </div>
          </article>
        </div>
        <div class="model-foot">
          <span class="model-foot-note"
            ><svg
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
              <path d="M12 3 5 6v5.5c0 4.2 2.8 7.8 7 9 4.2-1.2 7-4.8 7-9V6Z" />
              <path d="m9 12 2 2 4-4" />
            </svg>
            {{
              demo ? '模型配置与密钥仅保存在本机' : '模型配置仅在当前窗口生效，发送前需逐次授权'
            }}</span
          >
          <button class="modal-btn" id="closeModelsFooter" @click="emit('close')">关闭</button>
        </div>
      </div>
    </div>
    <ModelForm
      v-if="editing !== undefined"
      :item="editing"
      :models="models"
      @close="editing = undefined"
      @save="save"
    />
    <div v-if="deleting" class="modal add-model-modal open" @click.self="deleting = undefined">
      <div class="add-model-form-card" role="dialog" aria-modal="true" aria-label="删除模型">
        <div class="add-model-form-body">确认从当前窗口移除模型「{{ deleting.name }}」？</div>
        <div class="add-model-form-foot">
          <button class="modal-btn" @click="deleting = undefined">取消</button>
          <button class="modal-btn primary" @click="remove">删除</button>
        </div>
      </div>
    </div>
  </Teleport>
</template>
