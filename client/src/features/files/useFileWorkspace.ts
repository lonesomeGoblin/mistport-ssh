import { computed, nextTick, reactive, shallowRef, useTemplateRef, type Ref } from 'vue'
import type { Host } from '../../domain/types'
import { FileWorkspace, parentPath, sizeOf } from './workspace'
import { fixtureFiles } from './fixtureFiles'
import type { Transfer } from '../transfers/queue'

interface Menu {
  anchor: HTMLElement
  name: string
  kind: string
  path?: string
  x: number
  y: number
  items: { label: string; action: string; danger?: boolean; separator?: boolean }[]
}

interface Dependencies {
  active: () => Host
  fixture: boolean
  notify: (message: string) => void
  download: (target: Omit<Transfer, 'id' | 'status' | 'progress'>) => void
  tree: Readonly<Ref<HTMLElement | null>>
  showFiles: () => void
}
export function useFileWorkspace({
  active,
  fixture,
  notify,
  download,
  tree,
  showFiles,
}: Dependencies) {
  const hosts = new Map<string, ReturnType<typeof createWorkspace>>()
  const fileMenu = shallowRef<Menu>()
  function createWorkspace() {
    if (import.meta.env.MODE === 'fixture' && fixture)
      return reactive(new FileWorkspace(fixtureFiles(), '/var/www/app', ['/etc', '/etc/nginx']))
    return reactive(new FileWorkspace(new Map([['/', null]])))
  }
  const files = computed(() => {
    const id = active().id
    let state = hosts.get(id)
    if (!state) {
      state = createWorkspace()
      hosts.set(id, state)
    }
    return state
  })
  async function navigate(path: string) {
    files.value.navigate(path)
    showFiles()
    await nextTick()
    tree.value?.querySelector('.tree-row.selected')?.scrollIntoView({ block: 'nearest' })
  }
  function save() {
    if (!fixture || files.value.selected.draft === undefined) return
    files.value.saveInMemory()
    notify('已保存到本次预览')
  }
  function context(event: MouseEvent, path?: string) {
    const anchor = event.currentTarget
    if (!(anchor instanceof HTMLElement)) return
    const entry = path ? files.value.entries.get(path) : undefined
    const folder = entry?.saved === null
    const items: Menu['items'] = []
    if (entry) {
      items.push({ action: 'download', label: folder ? '下载文件夹' : '下载', separator: true })
      if (path !== '/') items.push({ action: 'rename', label: '重命名' })
      items.push({ action: 'copy', label: '复制路径' })
      if (path !== '/') items.push({ action: 'remove', label: '删除', danger: true })
    }
    items.push(
      { action: 'create', label: '新建目录', separator: true },
      { action: 'upload', label: folder ? '上传到此目录' : '上传文件' },
      { action: 'refresh', label: '刷新', separator: true },
    )
    fileMenu.value = {
      anchor,
      path,
      x: event.clientX,
      y: event.clientY,
      name: entry?.name ?? '当前目录',
      kind: !entry ? '目录' : folder ? '文件夹' : '文件',
      items,
    }
  }
  const operation = shallowRef<{
    kind: 'create' | 'rename' | 'remove'
    path: string
    parent: string
  }>()
  const upload = shallowRef<{ workspace: ReturnType<typeof createWorkspace>; parent: string }>()
  const input = useTemplateRef<HTMLInputElement>('input')
  async function chooseFile() {
    const file = input.value?.files?.item(0)
    const target = upload.value
    if (input.value) input.value.value = ''
    upload.value = undefined
    if (!file || !target) return
    try {
      if (file.size > 65536) throw new Error('预览只支持 64 KiB 以内的 UTF-8 文本')
      const text = new TextDecoder('utf-8', { fatal: true }).decode(await file.arrayBuffer())
      if (text.includes('\0')) throw new Error('预览不支持二进制文件')
      target.workspace.create(target.parent, file.name, text)
      notify('文件已加入本次预览')
    } catch (error) {
      notify(
        error instanceof Error && !(error instanceof TypeError)
          ? error.message
          : '无法读取 UTF-8 文本',
      )
    }
  }
  async function action(key: string) {
    const menu = fileMenu.value
    fileMenu.value = undefined
    if (!menu || !fixture) return
    const path = menu.path ?? files.value.folder
    const item = files.value.entries.get(path)
    if (!item) return
    const folder = item.saved === null
    const parent = folder ? path : parentPath(path)
    if (key === 'download')
      download({
        host: active().name,
        hostId: active().id,
        path,
        name: item.name + (folder && path !== '/' ? '/' : ''),
        folder,
        size: sizeOf(item),
      })
    if (key === 'copy') {
      try {
        await navigator.clipboard.writeText(path)
        notify('已复制路径')
      } catch {
        notify('复制失败')
      }
    }
    if (key === 'create' || key === 'remove' || key === 'rename')
      operation.value = { kind: key, path, parent }
    if (key === 'upload') {
      upload.value = { workspace: files.value, parent }
      input.value?.click()
    }
    if (key === 'refresh') {
      await navigate(parent)
      notify('已刷新模拟目录')
    }
  }
  function confirm(name: string) {
    const op = operation.value
    if (!op) return
    try {
      if (op.kind === 'create') files.value.create(op.parent, name, null)
      if (op.kind === 'rename') files.value.rename(op.path, name)
      if (op.kind === 'remove') files.value.remove(op.path)
      operation.value = undefined
    } catch (error) {
      notify(error instanceof Error ? error.message : '操作失败')
    }
  }
  return { files, navigate, save, context, fileMenu, action, operation, confirm, chooseFile }
}
