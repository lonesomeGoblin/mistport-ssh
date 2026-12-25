import { computed, shallowReactive, watch } from 'vue'
import type { Terminal } from '../../domain/types'
import { workspaceId } from '../../domain/liveSessions'
import type { RemoteEntry, RemotePage } from '../../gateways/sftp'
import { childPath, fileEntries, type RemoteDrafts } from './remoteFiles'
import { fileName, parentPath, type Entry } from './workspace'

interface Snapshot {
  path: string
  directory: string
  listings: Map<string, RemoteEntry[]>
  expanded: Set<string>
}

function within(path: string, root: string) {
  return root === '/' || path === root || path.startsWith(root + '/')
}
function fits(listings: ReadonlyMap<string, RemoteEntry[]>) {
  let count = 0
  for (const entries of listings.values()) count += entries.length
  return listings.size <= 16 && count <= 8192
}

export function useRemoteTree(
  tabs: () => Terminal[],
  active: () => Terminal,
  drafts: RemoteDrafts,
  notify: (message: string) => void,
) {
  const sessions = computed(() => {
    const live = new Map<string, Terminal>()
    for (const tab of tabs()) if (tab.sessionId && !tab.stopped) live.set(tab.sessionId, tab)
    return Array.from(live, ([sessionId, tab]) => ({ sessionId, tab, workspace: workspaceId(tab) }))
  })
  const snapshots = shallowReactive(new Map<string, Snapshot>())
  watch(sessions, (list) => {
    for (const id of snapshots.keys())
      if (!list.some((item) => item.sessionId === id)) snapshots.delete(id)
  })

  function record(id: string, page: RemotePage) {
    if (!sessions.value.some((item) => item.sessionId === id)) return
    const directory = page.kind === 'directory' ? page.path : parentPath(page.path)
    const expanded = new Set<string>()
    for (let branch = directory; branch !== '/'; branch = parentPath(branch)) expanded.add(branch)
    expanded.add('/')
    // Only keep ancestral listings on navigation. An authoritative refresh
    // must not bring deleted or renamed descendants back from the cache.
    const listings = new Map<string, RemoteEntry[]>()
    for (const [path, entries] of snapshots.get(id)?.listings ?? []) {
      if (expanded.has(path)) listings.set(path, entries)
    }
    if (page.kind === 'directory') {
      listings.set(page.path, page.entries)
      if (!fits(listings)) {
        listings.clear()
        listings.set(page.path, page.entries)
      }
    }
    snapshots.set(id, { path: page.path, directory, listings, expanded })
  }
  const branch = computed(() => snapshots.get(active().sessionId ?? ''))
  const metadata = computed(() => {
    const result = new Map<string, RemoteEntry>()
    for (const [directory, entries] of branch.value?.listings ?? []) {
      for (const item of entries)
        if (item.kind !== 'other') result.set(childPath(directory, item.name), item)
    }
    return result
  })
  const treeFiles = computed(() => {
    const snapshot = branch.value
    if (!snapshot) return new Map<string, Entry>()
    const { directory, path } = snapshot
    const dirty = new Set(drafts.paths(workspaceId(active())))
    const files = fileEntries(metadata.value, dirty)
    if (path !== directory)
      files.set(path, {
        path,
        name: fileName(path),
        saved: '',
        draft: dirty.has(path) ? '' : undefined,
      })
    for (let item = directory; ; item = parentPath(item)) {
      files.set(item, { name: fileName(item), path: item, saved: null })
      if (item === '/') break
    }
    return files
  })

  async function toggle(
    path: string,
    read: (path: string) => Promise<RemoteEntry[] | undefined> | undefined,
  ) {
    const id = active().sessionId
    const snapshot = branch.value
    if (!id || !snapshot || treeFiles.value.get(path)?.saved !== null) return
    const expanded = new Set(snapshot.expanded)
    const listings = new Map(snapshot.listings)
    if (expanded.has(path)) {
      for (const key of expanded) if (within(key, path)) expanded.delete(key)
      for (const key of listings.keys())
        if (within(key, path) && key !== snapshot.directory) listings.delete(key)
    } else {
      if (!listings.has(path)) {
        const rows = await read(path)
        if (!rows || branch.value !== snapshot || active().sessionId !== id) return
        listings.set(path, rows)
        if (!fits(listings)) {
          notify('已展开的目录过多，请先收起其他目录。')
          return
        }
      }
      expanded.add(path)
    }
    snapshots.set(id, { ...snapshot, listings, expanded })
  }
  return { sessions, record, branch, treeFiles, metadata, toggle }
}
