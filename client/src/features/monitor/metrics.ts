import type { Reading } from '../../gateways/monitor'
export interface Metric {
  id: 'cpu' | 'gpu' | 'memory' | 'disk'
  title: string
  value: number | null
  color: string
  sub: string
  label: string
  trend?: number[]
}
export interface Sample {
  system: string
  kernel: string
  uptime: string
  gpu: string
  source: string
  metrics: Metric[]
  network: {
    device: string
    download: string
    upload: string
    downloadUnit: string
    uploadUnit: string
    total: string
    rx: number[]
    tx: number[]
  }
  processes: { pid: number; name: string; color: string; cpu: number; memory: string }[]
}

const unavailable = '不可用'
const colors = ['#5B8CFF', '#34D399', '#FB7185', '#FBBF24', '#A78BFA']
type Count = number | null | undefined
function delta(now: Count, before: Count) {
  return now != null && before != null && now >= before ? now - before : null
}
function percent(value: Count, total: Count) {
  return value != null && total && value <= total ? Math.round((value / total) * 1000) / 10 : null
}
function capacity(bytes: number) {
  const units = ['B', 'KiB', 'MiB', 'GiB', 'TiB', 'PiB', 'EiB']
  let size = bytes
  let index = 0
  while (size >= 1024 && index < units.length - 1) {
    size /= 1024
    index++
  }
  return { value: String(Math.round(size * 10) / 10), unit: units[index] }
}
function amount(bytes: Count) {
  if (bytes == null) return unavailable
  const { value, unit } = capacity(bytes)
  return value + ' ' + unit
}
function usage(used: Count, total: Count) {
  return used != null && total ? amount(used * 1024) + ' / ' + amount(total * 1024) : unavailable
}
function duration(seconds: Count) {
  if (seconds == null) return unavailable
  const days = Math.floor(seconds / 86400)
  const hours = Math.floor(seconds / 3600) % 24
  if (days) return days + ' 天 ' + hours + ' 小时'
  return hours + ' 小时 ' + (Math.floor(seconds / 60) % 60) + ' 分钟'
}
function speed(rate: Count) {
  if (rate == null) return { value: unavailable, unit: '' }
  const { value, unit } = capacity(rate)
  return { value, unit: unit + '/s' }
}
function rates(now: Reading, before: Reading | undefined) {
  const seconds = delta(now.uptime, before?.uptime)
  const total = delta(now.cpuTotal, before?.cpuTotal)
  const idle = delta(now.cpuIdle, before?.cpuIdle)
  const rx = delta(now.rx, before?.rx)
  const tx = delta(now.tx, before?.tx)
  const reboot = now.uptime !== null && before?.uptime != null && now.uptime < before.uptime
  return {
    cpu: reboot ? null : percent(delta(total, idle), total),
    rx: seconds && rx !== null ? rx / seconds : null,
    tx: seconds && tx !== null ? tx / seconds : null,
    memory: percent(delta(now.memTotal, now.memAvailable), now.memTotal),
    gpu: now.gpu,
  }
}
// Never connect a chart across a missing reading or a counter reset.
function recent(values: (number | null)[], limit: number) {
  return values
    .slice(Math.max(values.lastIndexOf(null) + 1, values.length - limit))
    .filter((v) => v !== null)
}
function trend(values: (number | null)[]) {
  const series = recent(values, 13)
  return series.length > 1 ? series.map((value) => 31 - value * 0.3) : undefined
}

export function monitorSample(history: readonly Reading[]): Sample {
  const latest = history.at(-1)
  const series = history.map((item, i) => rates(item, history[i - 1]))
  const current = series.at(-1)
  const used = delta(latest?.memTotal, latest?.memAvailable)
  const download = speed(current?.rx)
  const upload = speed(current?.tx)
  const rx = recent(
    series.map((item) => item.rx),
    16,
  )
  const tx = recent(
    series.map((item) => item.tx),
    16,
  )
  const peak = Math.max(1, ...rx, ...tx)
  function chart(values: number[]) {
    return values.length > 1 ? values.map((value) => 47 - (46 * value) / peak) : []
  }
  return {
    system: latest?.kernel ? 'Linux' : unavailable,
    kernel: latest?.kernel ?? unavailable,
    uptime: duration(latest?.uptime),
    gpu: latest?.gpu == null ? unavailable : '已检测',
    source: 'SSH · 只读采样',
    metrics: [
      {
        id: 'cpu',
        title: 'CPU',
        value: current?.cpu ?? null,
        color: colors[0],
        sub: '全核使用率',
        label: '采样区间',
        trend: trend(series.map((item) => item.cpu)),
      },
      {
        id: 'gpu',
        title: 'GPU',
        value: latest?.gpu ?? null,
        color: colors[4],
        sub: '设备利用率',
        label: latest?.gpu == null ? '未检测到或无读取权限' : '当前使用率',
        trend: trend(series.map((item) => item.gpu)),
      },
      {
        id: 'memory',
        title: '内存',
        value: current?.memory ?? null,
        color: '#22D3EE',
        sub: usage(used, latest?.memTotal),
        label: '已用 / 总量',
        trend: trend(series.map((item) => item.memory)),
      },
      {
        id: 'disk',
        title: '硬盘',
        value: percent(latest?.diskUsed, latest?.diskTotal),
        color: colors[3],
        sub: usage(latest?.diskUsed, latest?.diskTotal),
        label: '根分区 /',
      },
    ],
    network: {
      device: '非回环接口',
      download: download.value,
      upload: upload.value,
      downloadUnit: download.unit,
      uploadUnit: upload.unit,
      total: '累计 ↓ ' + amount(latest?.rx) + ' · ↑ ' + amount(latest?.tx),
      rx: chart(rx),
      tx: chart(tx),
    },
    processes: (latest?.processes ?? [])
      .slice()
      .sort((a, b) => b.cpu - a.cpu)
      .slice(0, 5)
      .map((item, index) => ({
        pid: item.pid,
        name: item.name,
        cpu: item.cpu,
        memory: amount(item.memory * 1024),
        color: colors[index],
      })),
  }
}
