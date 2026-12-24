<script setup lang="ts">
import type { Host } from '../../domain/types'
import { all, favorites, recent } from './hosts'
import { starPath } from './icons'

defineProps<{
  count: number
  filters: { name: string; count: number }[]
  scope: string
  connected: Host[]
}>()
const emit = defineEmits<{ changeScope: [name: string]; enter: [id: string]; settings: [] }>()
</script>

<template>
  <aside class="glass-panel dir-rail" aria-label="主机目录">
    <div class="dir-title">
      主机目录<span class="count-pill" id="hostCount">{{ count }}</span>
    </div>
    <div class="sidebar-scroll">
      <div id="dirGroups">
        <template v-for="(filter, index) in filters" :key="filter.name">
          <div v-if="index === 3" class="section-head">主机分组</div>
          <button
            class="conn-group"
            :class="{ active: scope === filter.name }"
            :aria-pressed="scope === filter.name"
            :data-scope="filter.name"
            @click="emit('changeScope', filter.name)"
          >
            <svg
              v-if="filter.name === favorites || filter.name === recent"
              class="ic"
              width="15"
              height="15"
              viewBox="0 0 24 24"
              fill="none"
              stroke="currentColor"
              stroke-width="1.65"
              stroke-linejoin="round"
              stroke-linecap="round"
              aria-hidden="true"
            >
              <path
                :d="
                  filter.name === favorites
                    ? starPath
                    : 'M22 12a10 10 0 1 1-20 0 10 10 0 0 1 20 0M12 6v6l4 2'
                "
              />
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
              aria-hidden="true"
            >
              <template v-if="filter.name === all">
                <path d="m12 3 9 5-9 5-9-5 9-5Z" />
                <path d="m3 13 9 5 9-5" />
              </template>
              <path
                v-else
                d="M3.5 7.5A2.5 2.5 0 0 1 6 5h3.6l2 2.2H18a2.5 2.5 0 0 1 2.5 2.5v6.8A2.5 2.5 0 0 1 18 19H6a2.5 2.5 0 0 1-2.5-2.5Z"
              />
            </svg>
            {{ filter.name }}<span class="conn-group-count">{{ filter.count }}</span>
          </button>
        </template>
      </div>
      <div class="section-head">当前连接</div>
      <div id="liveHosts">
        <button
          v-for="host in connected"
          :key="host.id"
          class="host"
          :data-open="host.id"
          @click="emit('enter', host.id)"
        >
          <span class="dot"></span><span class="host-name">{{ host.name }}</span>
        </button>
        <span v-if="!connected.length" class="dir-empty">暂无活动连接</span>
      </div>
    </div>
    <div class="sidebar-bottom">
      <button class="side-btn" id="dirSettings" @click="emit('settings')">
        <svg
          class="ic"
          width="15"
          height="15"
          viewBox="0 0 24 24"
          fill="none"
          stroke="currentColor"
          stroke-width="1.7"
          stroke-linecap="round"
          aria-hidden="true"
        >
          <path
            d="M12 2a10 10 0 1 0 0 20c3 0 2-2.6 1.5-3.4-.8-1.6.2-3.1 2.1-3.1H17c3 0 5-2.2 5-5C22 5.9 17 2 12 2Z"
          />
          <circle cx="7" cy="12" r=".8" />
          <circle cx="10" cy="7.8" r=".8" />
          <circle cx="15.5" cy="8" r=".8" />
        </svg>
        外观设置
      </button>
    </div>
  </aside>
</template>
