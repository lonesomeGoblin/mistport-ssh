export interface Metric {
  id: 'cpu' | 'gpu' | 'memory' | 'disk'
  title: string
  value: number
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
    total: string
    rx: number[]
    tx: number[]
  }
  processes: { pid: number; name: string; color: string; cpu: number; memory: string }[]
}
export function fixtureMetrics(): Sample {
  return {
    system: 'Ubuntu 24.04 LTS',
    kernel: '6.8.0-45-generic',
    uptime: '41 天 3 小时',
    gpu: 'NVIDIA A10 · 已检测',
    source: 'SSH · /proc · df',
    metrics: [
      {
        id: 'cpu',
        title: 'CPU',
        color: '#5B8CFF',
        value: 38,
        sub: '8 核 · Load 1m 0.42',
        label: 'Intel Xeon Silver 4314',
        trend: [25, 22, 24, 19, 21, 15, 18, 12, 16, 10, 14, 9, 13],
      },
      {
        id: 'gpu',
        title: 'GPU',
        color: '#A78BFA',
        value: 24,
        sub: 'NVIDIA A10 · 48°C',
        label: '显存 3.2 / 24 GiB',
        trend: [21, 23, 19, 22, 17, 20, 16, 19, 14, 18, 15, 17, 14],
      },
      {
        id: 'memory',
        title: '内存',
        color: '#22D3EE',
        value: 40,
        sub: '3.1 / 7.7 GiB',
        label: 'Swap 0 / 8 GiB',
        trend: [16, 15, 17, 15, 14, 16, 15, 17, 16, 18, 17, 19, 18],
      },
      {
        id: 'disk',
        title: '硬盘',
        color: '#FBBF24',
        value: 46,
        sub: '34 / 79 GB · /dev/sda1',
        label: '根分区 / · ext4 · 41 GB 可用',
      },
    ],
    network: {
      device: 'eth0',
      download: '1.2',
      upload: '340',
      total: '累计 ↓ 128.4 GB · ↑ 36.2 GB',
      rx: [34, 31, 36, 28, 30, 22, 26, 18, 22, 14, 20, 16, 24, 19, 22, 17],
      tx: [40, 38, 41, 37, 39, 35, 38, 34, 36, 33, 37, 34, 36, 33, 35, 32],
    },
    processes: [
      { pid: 1421, name: 'api-server', color: '#5B8CFF', cpu: 18.2, memory: '1.3 GiB' },
      { pid: 1180, name: 'nginx', color: '#34D399', cpu: 4.8, memory: '64 MiB' },
      { pid: 1302, name: 'redis-server', color: '#FB7185', cpu: 2.1, memory: '412 MiB' },
      { pid: 988, name: 'dockerd', color: '#FBBF24', cpu: 1.4, memory: '180 MiB' },
      { pid: 2210, name: 'node', color: '#A78BFA', cpu: 0.9, memory: '310 MiB' },
    ],
  }
}
