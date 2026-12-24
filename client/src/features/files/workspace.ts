export function parentPath(path: string) {
  return path.slice(0, path.lastIndexOf('/')) || '/'
}
export function fileName(path: string) {
  return path.slice(path.lastIndexOf('/') + 1) || '/'
}
export interface Entry {
  path: string
  name: string
  saved: string | null
  draft?: string
  modified?: string
}
export function sizeOf(item: Entry) {
  if (item.saved === null) return '—'
  const bytes = new TextEncoder().encode(item.draft ?? item.saved).byteLength
  return bytes < 1024 ? bytes + ' B' : (bytes / 1024).toFixed(1) + ' KB'
}

export function children(files: ReadonlyMap<string, Entry>, path: string) {
  return [...files.values()].filter((item) => item.path !== '/' && parentPath(item.path) === path)
}

function childPath(parent: string, name: string) {
  const forbidden = Array.from(name).some(
    (c) => c === '/' || c === '\\' || c.charCodeAt(0) < 32 || c.charCodeAt(0) === 127,
  )
  if (!name.trim() || name === '.' || name === '..' || forbidden) throw new Error('文件名无效')
  return (parent === '/' ? '' : parent) + '/' + name
}

export class FileWorkspace {
  readonly entries = new Map<string, Entry>()
  readonly expanded = new Set<string>()
  current: string
  constructor(
    data: ReadonlyMap<string, string | null>,
    path = '/',
    expanded: readonly string[] = [],
  ) {
    for (const [key, saved] of data)
      this.entries.set(key, { path: key, name: fileName(key), saved })
    for (const folder of expanded) this.expanded.add(folder)
    this.current = path
    this.navigate(path)
  }
  get selected() {
    const item = this.entries.get(this.current)
    if (!item) throw new Error('文件已移除')
    return item
  }
  get folder() {
    return this.selected.saved === null ? this.current : parentPath(this.current)
  }
  navigate(path: string) {
    if (!this.entries.has(path)) throw new Error('目标不存在')
    this.current = path
    let folder = this.folder
    while (true) {
      this.expanded.add(folder)
      if (folder === '/') break
      folder = parentPath(folder)
    }
  }
  toggle(path: string) {
    if (!this.expanded.delete(path)) this.expanded.add(path)
  }
  edit(text: string) {
    if (this.selected.saved === null) throw new Error('目录不可编辑')
    if (text === this.selected.saved) this.revert()
    else this.selected.draft = text
  }
  revert() {
    delete this.selected.draft
  }
  // The fixture store acknowledges writes synchronously. Remote saves require revision checks.
  saveInMemory() {
    const item = this.selected
    if (item.draft === undefined) return
    item.saved = item.draft
    item.modified = '刚刚'
    this.revert()
  }
  create(parent: string, name: string, text: string | null) {
    if (this.entries.get(parent)?.saved !== null) throw new Error('目标目录不存在')
    const path = childPath(parent, name)
    if (this.entries.has(path)) throw new Error('目标已存在')
    this.entries.set(path, { path, name, saved: text, modified: '刚刚' })
    this.expanded.add(parent)
  }
  private subtree(path: string) {
    if (path === '/' || !this.entries.has(path)) throw new Error('不允许修改此路径')
    return [...this.entries.values()].filter(
      (item) => item.path === path || item.path.startsWith(path + '/'),
    )
  }
  rename(path: string, name: string) {
    const next = childPath(parentPath(path), name)
    if (path === next) return
    if (this.entries.has(next)) throw new Error('目标已存在')
    for (const item of this.subtree(path)) {
      const previous = item.path
      const target = next + previous.slice(path.length)
      if (this.expanded.delete(previous)) this.expanded.add(target)
      if (this.current === previous) this.current = target
      this.entries.delete(previous)
      item.path = target
      item.name = fileName(target)
      item.modified = '刚刚'
      this.entries.set(target, item)
    }
  }
  remove(path: string) {
    const items = this.subtree(path)
    if (items.some((item) => item.draft !== undefined))
      throw new Error('请先保存或撤销未保存的修改')
    for (const item of items) {
      this.entries.delete(item.path)
      this.expanded.delete(item.path)
    }
    if (!this.entries.has(this.current)) this.navigate(parentPath(path))
  }
}
