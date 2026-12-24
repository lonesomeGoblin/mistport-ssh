import { computed, ref } from 'vue'

export interface Transfer {
  id: number
  hostId: string
  host: string
  path: string
  name: string
  size: string
  folder: boolean
  progress: number
  status: 'downloading' | 'queued' | 'paused' | 'done'
}
export function fixtureQueue(): Transfer[] {
  const common = { hostId: 'c1', host: 'prod-web-01', folder: false }
  return [
    {
      ...common,
      id: 1,
      name: 'server.js',
      path: '/var/www/app/server.js',
      size: '8.6 KB',
      progress: 64,
      status: 'downloading',
    },
    {
      ...common,
      id: 2,
      name: 'app.log',
      path: '/var/www/app/logs/app.log',
      size: '2.4 MB',
      progress: 0,
      status: 'queued',
    },
    {
      ...common,
      id: 3,
      name: 'package.json',
      path: '/var/www/app/package.json',
      size: '1.2 KB',
      progress: 100,
      status: 'done',
    },
  ]
}
export function useTransfers(initial: Transfer[]) {
  const tasks = ref(initial)
  let sequence = Math.max(0, ...initial.map((t) => t.id))
  const pending = computed(() => tasks.value.filter((t) => t.status !== 'done').length)
  function enqueue(target: Omit<Transfer, 'id' | 'status' | 'progress'>) {
    if (
      tasks.value.some(
        (t) => t.hostId === target.hostId && t.path === target.path && t.status !== 'done',
      )
    )
      return false
    const active = tasks.value.some((t) => t.status === 'downloading')
    tasks.value.unshift({
      ...target,
      id: ++sequence,
      status: active ? 'queued' : 'downloading',
      progress: 0,
    })
    return true
  }
  function toggle(id: number) {
    const item = tasks.value.find((t) => t.id === id)
    if (item?.status === 'downloading') item.status = 'paused'
    else if (item?.status === 'paused') item.status = 'downloading'
  }
  function remove(id: number) {
    tasks.value = tasks.value.filter((t) => t.id !== id)
  }
  function clear() {
    tasks.value = tasks.value.filter((t) => t.status !== 'done')
  }
  function pauseHost(hostId: string) {
    for (const item of tasks.value) {
      if (item.hostId === hostId && item.status !== 'done') item.status = 'paused'
    }
  }
  return { tasks, pending, enqueue, toggle, remove, clear, pauseHost }
}
