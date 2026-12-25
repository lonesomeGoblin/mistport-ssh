<script setup lang="ts">
import type { Sample } from './metrics'
const {
  host,
  sample,
  status,
  busy,
  available = true,
} = defineProps<{
  host: string
  sample: Sample
  status?: string
  busy?: boolean
  available?: boolean
}>()
const emit = defineEmits<{ refresh: [] }>()
function points(values: number[], width = 120) {
  const step = width / Math.max(1, values.length - 1)
  return values.map((v, i) => i * step + ',' + v).join(' ')
}
</script>
<template>
  <section
    class="view view-monitor"
    data-view-panel="monitor"
    id="panel-monitor"
    role="tabpanel"
    aria-label="系统监控"
  >
    <div class="dash-head">
      <div class="dash-head-copy">
        <h2 class="dash-title">系统资源</h2>
        <p class="dash-subtitle">
          {{ host }} · {{ sample.system }} · {{ status ?? '上次采样 2 秒前' }}
        </p>
      </div>
      <div class="dash-tools">
        <span v-if="available" class="soft-badge"><span class="dot"></span>实时 · 2s</span
        ><span v-else class="soft-badge waiting" role="status">{{
          busy ? '采样中' : '不可用'
        }}</span>
        <button
          class="icon-btn"
          type="button"
          aria-label="立即刷新"
          :disabled="busy"
          data-tooltip="立即刷新"
          @click="emit('refresh')"
        >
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
          >
            <path d="M21 12a9 9 0 1 1-3-6.7L21 8" />
            <path d="M21 3v5h-5" />
          </svg>
        </button>
      </div>
    </div>
    <div class="metric-grid">
      <article
        v-for="metric in sample.metrics"
        :key="metric.id"
        class="metric-card"
        :style="{ '--mc': metric.color, '--v': metric.value ?? undefined }"
      >
        <div class="metric-top">
          <div class="metric-ring">
            <svg
              class="ic"
              width="22"
              height="22"
              viewBox="0 0 24 24"
              fill="none"
              stroke="currentColor"
              stroke-width="1.6"
              stroke-linecap="round"
              stroke-linejoin="round"
            >
              <template v-if="metric.id === 'cpu'">
                <rect x="6" y="6" width="12" height="12" rx="2" />
                <rect x="9.5" y="9.5" width="5" height="5" rx="1" />
                <path d="M9 3v3M15 3v3M9 18v3M15 18v3M3 9h3M3 15h3M18 9h3M18 15h3" />
              </template>
              <template v-else-if="metric.id === 'gpu'">
                <rect x="3" y="6.5" width="18" height="11" rx="2" />
                <circle cx="8" cy="12" r="1.8" />
                <circle cx="16" cy="12" r="1.8" />
                <path d="M7 6.5V4M12 6.5V4M17 6.5V4M7 17.5V20M12 17.5V20M17 17.5V20" />
              </template>
              <template v-else-if="metric.id === 'memory'">
                <rect x="3" y="7.5" width="18" height="9" rx="2" />
                <path d="M7 10.5h3M11 10.5h3M15 10.5h2M7 14h8M7 16.5V19M12 16.5V19M17 16.5V19" />
              </template>
              <template v-else>
                <rect x="4" y="5" width="16" height="14" rx="3" />
                <path d="M8 9h8M8 13h5" />
                <circle cx="16" cy="15" r="1" />
              </template>
            </svg>
          </div>
          <div class="metric-info">
            <div class="metric-title">{{ metric.title }}</div>
            <div class="metric-value">
              {{ metric.value ?? '不可用'
              }}<span v-if="metric.value !== null" class="metric-unit">%</span>
            </div>
            <div class="metric-sub">{{ metric.sub }}</div>
          </div>
        </div>
        <div class="metric-foot">
          <span class="mini-label">{{ metric.label }}</span>
          <svg
            v-if="metric.trend"
            class="spark"
            viewBox="0 0 120 32"
            preserveAspectRatio="none"
            aria-hidden="true"
          >
            <path
              :d="'M' + points(metric.trend) + ' L120 32 L0 32 Z'"
              fill="currentColor"
              opacity=".10"
            />
            <polyline
              :points="points(metric.trend)"
              fill="none"
              stroke="currentColor"
              stroke-width="1.6"
              stroke-linecap="round"
              stroke-linejoin="round"
              vector-effect="non-scaling-stroke"
            />
          </svg>
          <span v-else-if="metric.id === 'disk' && metric.value !== null" class="disk-track"
            ><span class="disk-fill" :style="{ width: metric.value + '%' }"></span
          ></span>
        </div>
      </article>
      <article class="metric-card network-card" style="--mc: #34d399">
        <div class="metric-top">
          <div class="metric-icon">
            <svg
              class="ic"
              width="22"
              height="22"
              viewBox="0 0 24 24"
              fill="none"
              stroke="currentColor"
              stroke-width="1.6"
              stroke-linecap="round"
              stroke-linejoin="round"
            >
              <path d="M8 15V5M8 5 5 8M8 5l3 3M16 9v10M16 19l-3-3M16 19l3-3" />
            </svg>
          </div>
          <div class="metric-info">
            <div class="metric-title">网络 · {{ sample.network.device }}</div>
            <div class="network-values">
              <span class="net-value down"
                >↓ {{ sample.network.download
                }}<small v-if="sample.network.downloadUnit" class="net-unit">{{
                  sample.network.downloadUnit
                }}</small></span
              >
              <span class="net-value up"
                >↑ {{ sample.network.upload
                }}<small v-if="sample.network.uploadUnit" class="net-unit">{{
                  sample.network.uploadUnit
                }}</small></span
              >
            </div>
            <div class="metric-sub">{{ sample.network.total }}</div>
          </div>
        </div>
        <div class="net-chart">
          <svg
            class="net-chart-svg"
            viewBox="0 0 240 48"
            preserveAspectRatio="none"
            aria-hidden="true"
          >
            <path
              v-if="sample.network.rx.length"
              :d="'M' + points(sample.network.rx, 240) + ' L240 48 L0 48 Z'"
              fill="#34D399"
              opacity=".10"
            />
            <polyline
              v-if="sample.network.tx.length"
              :points="points(sample.network.tx, 240)"
              fill="none"
              stroke="#FBBF24"
              stroke-width="1.4"
              stroke-linecap="round"
              stroke-linejoin="round"
              vector-effect="non-scaling-stroke"
              opacity=".9"
            />
            <polyline
              v-if="sample.network.rx.length"
              :points="points(sample.network.rx, 240)"
              fill="none"
              stroke="#34D399"
              stroke-width="1.6"
              stroke-linecap="round"
              stroke-linejoin="round"
              vector-effect="non-scaling-stroke"
            />
          </svg>
        </div>
      </article>
    </div>
    <div class="dash-lower">
      <section class="panel">
        <div class="panel-head">
          <span class="panel-title">TOP 进程</span><span class="panel-head-note">按 CPU 排序</span>
        </div>
        <table class="proc-table">
          <thead class="proc-thead">
            <tr class="proc-header-row">
              <th class="proc-th">PID</th>
              <th class="proc-th">进程</th>
              <th class="proc-th num">CPU</th>
              <th class="proc-th num">内存</th>
            </tr>
          </thead>
          <tbody class="proc-tbody">
            <tr v-if="!sample.processes.length" class="proc-row">
              <td colspan="4" class="proc-td">进程信息不可用</td>
            </tr>
            <tr v-for="proc in sample.processes" :key="proc.pid" class="proc-row">
              <td class="proc-td">{{ proc.pid }}</td>
              <td class="proc-td">
                <span class="proc-name"
                  ><span
                    class="proc-dot"
                    :style="{ color: proc.color, background: 'currentColor' }"
                  ></span
                  >{{ proc.name }}</span
                >
              </td>
              <td class="proc-td num">{{ proc.cpu }}%</td>
              <td class="proc-td num">{{ proc.memory }}</td>
            </tr>
          </tbody>
        </table>
      </section>
      <section class="panel">
        <div class="panel-head">
          <span class="panel-title">采集信息</span><span class="panel-head-note">只读</span>
        </div>
        <div class="info-list">
          <div
            v-for="(value, label) in {
              系统: sample.system,
              内核: sample.kernel,
              运行时长: sample.uptime,
              GPU: sample.gpu,
              采集方式: sample.source,
            }"
            :key="label"
            class="info-item"
          >
            <span class="info-label">{{ label }}</span><b
              class="info-value"
              :class="{ 'gpu-ok': label === 'GPU' && sample.gpu !== '不可用' }"
              >{{ value }}</b
            >
          </div>
        </div>
      </section>
    </div>
  </section>
</template>
<style scoped>
.soft-badge.waiting {
  color: var(--muted);
  background: transparent;
  border-color: var(--hairline);
}
</style>
