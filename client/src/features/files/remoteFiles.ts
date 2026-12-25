import { computed, onScopeDispose, shallowReactive, shallowRef, watch } from 'vue'
import { browse, mutate, type Change, type RemoteEntry, type RemotePage } from '../../gateways/sftp'
import { parentPath, type Entry } from './workspace'

type Document = Extract<RemotePage, { kind: 'text' }>
type Draft = { original: Document; text: string }
type FileChange = Exclude<Change, { kind: 'save' }>

export function createRemoteDrafts() {
  const spaces = shallowReactive(new Map<string, Map<string, Draft>>())
  return {
    get dirty() {
      return spaces.size > 0
    },
    paths: (id: string) => Array.from(spaces.get(id)?.keys() ?? []),
    get: (id: string, path: string) => spaces.get(id)?.get(path),
    put(id: string, draft: Draft) {
      let space = spaces.get(id)
      if (!space) {
        space = shallowReactive(new Map<string, Draft>())
        spaces.set(id, space)
      }
      space.set(draft.original.path, draft)
    },
    discard(id: string, path: string) {
      const space = spaces.get(id)
      if (space?.delete(path) && !space.size) spaces.delete(id)
    },
  }
}
export type RemoteDrafts = ReturnType<typeof createRemoteDrafts>

interface Options {
  readonly sessionId: string
  readonly workspaceId: string
  readonly visible: boolean
  readonly drafts: RemoteDrafts
}

// Directory entries contain no file bodies until explicitly opened.
export function fileEntries(
  metadata: ReadonlyMap<string, RemoteEntry>,
  dirty: ReadonlySet<string>,
): Map<string, Entry> {
  const entries = new Map<string, Entry>()
  for (const [key, item] of metadata) {
    entries.set(key, {
      name: item.name,
      path: key,
      saved: item.kind === 'directory' ? null : '',
      draft: dirty.has(key) ? '' : undefined,
    })
  }
  return entries
}

export function childPath(parent: string, name: string) {
  return (parent === '/' ? '' : parent) + '/' + name
}

// A textarea exposes LF even for CRLF files. Preserve the original separators
// outside the changed span and use the first local separator for inserted lines.
export function editedText(previous: string, next: string) {
  if (!previous.includes('\r')) return next
  const lines = previous.split(/\r\n|\r|\n/)
  const endings = previous.match(/\r\n|\r|\n/g) ?? []
  const edited = next.split('\n')
  let start = 0
  while (start < lines.length && lines[start] === edited[start]) start++
  if (start === lines.length && start === edited.length) return previous
  let tail = 0
  while (
    tail < Math.min(lines.length, edited.length) - start &&
    lines[lines.length - tail - 1] === edited[edited.length - tail - 1]
  )
    tail++
  return edited
    .map((line, index) => {
      if (index === edited.length - 1) return line
      const oldIndex =
        index >= edited.length - tail - 1 ? index + lines.length - edited.length : index
      return line + (endings[oldIndex] ?? endings[start] ?? endings[0] ?? '\n')
    })
    .join('')
}

function message(error: unknown) {
  return error instanceof Error && error.message ? error.message : '远端文件操作失败，请重试。'
}

export function useRemoteFiles(options: Options, navigated: (page: RemotePage) => void) {
  const path = shallowRef<string | null>(null)
  const page = shallowRef<RemotePage>()
  const error = shallowRef('')
  const loading = shallowRef(false)
  const writing = shallowRef(false)
  const saved = shallowRef(false)
  const draftPaths = computed(() => options.drafts.paths(options.workspaceId))
  const draft = computed(() =>
    path.value ? options.drafts.get(options.workspaceId, path.value) : undefined,
  )
  const conflict = computed(
    () =>
      !!draft.value &&
      (page.value?.kind !== 'text' ||
        draft.value.original.revision !== page.value.revision ||
        draft.value.original.text !== page.value.text),
  )
  const pending = new Set<string>()
  let listing: Promise<RemoteEntry[] | undefined> | undefined
  const listingPath = shallowRef<string>()
  let generation = 0
  let disposed = false
  onScopeDispose(() => {
    disposed = true
    generation++
  })

  function display(result: RemotePage) {
    path.value = result.path
    page.value = result
    navigated(result)
  }
  function release(id: string, ticket: number) {
    pending.delete(id)
    // One native SFTP channel per session. Coalesce navigation until the
    // preceding request (including one from a hidden view) has released it.
    if (!disposed && id === options.sessionId && options.visible && ticket !== generation)
      void load()
  }
  async function load() {
    const id = options.sessionId
    const ticket = generation
    if (pending.has(id)) return
    pending.add(id)
    try {
      const result = await browse(id, path.value)
      if (ticket === generation) display(result)
    } catch (reason) {
      if (ticket === generation) error.value = message(reason)
    } finally {
      if (ticket === generation) loading.value = false
      release(id, ticket)
    }
  }
  // The tree and editor share a single native file channel. Navigation
  // invalidates a pending expansion, while a save waits for it to finish.
  function listBranch(target: string) {
    const id = options.sessionId
    if (disposed || !options.visible || !page.value || writing.value || pending.has(id)) return
    const ticket = generation
    pending.add(id)
    listingPath.value = target
    listing = browse(id, target)
      .then((result) => {
        if (ticket !== generation) return
        if (result.kind !== 'directory' || result.path !== target)
          throw new Error('目录已改变，请刷新。')
        return result.entries
      })
      .catch((reason) => {
        if (ticket === generation && !writing.value) error.value = message(reason)
        return undefined
      })
      .finally(() => {
        if (id === options.sessionId) {
          listing = undefined
          listingPath.value = undefined
        }
        release(id, ticket)
      })
    return listing
  }
  function open(target: string | null) {
    if (disposed || !options.visible || writing.value) return
    generation++
    path.value = target
    page.value = undefined
    error.value = ''
    saved.value = false
    loading.value = true
    return load()
  }
  watch(
    [() => options.sessionId, () => options.workspaceId, () => options.visible],
    ([id, workspace, shown], [lastId, lastWorkspace]) => {
      generation++
      if (id !== lastId || workspace !== lastWorkspace) path.value = null
      if (id !== lastId) {
        listing = undefined
        listingPath.value = undefined
      }
      page.value = undefined
      error.value = ''
      writing.value = false
      loading.value = false
      if (shown) void open(path.value)
    },
    { immediate: true },
  )

  function edit(input: string) {
    const current = page.value
    if (disposed || !options.visible || current?.kind !== 'text') return
    const original = draft.value?.original ?? current
    const text = editedText(draft.value?.text ?? current.text, input)
    // Reverting to the previous original while saving is itself a new edit.
    if (!writing.value && !conflict.value && text === original.text) {
      options.drafts.discard(options.workspaceId, current.path)
      error.value = ''
    } else options.drafts.put(options.workspaceId, { original, text })
  }
  function revert() {
    if (disposed || !options.visible || writing.value || !draft.value) return
    options.drafts.discard(options.workspaceId, draft.value.original.path)
    error.value = ''
  }
  async function write(change: Change) {
    const { sessionId: id, workspaceId, drafts } = options
    if (disposed || !options.visible || writing.value || !page.value) return
    const ticket = generation
    const original = draft.value?.original
    writing.value = true
    error.value = ''
    if (listing) {
      await listing
      if (ticket !== generation) return
    }
    pending.add(id)
    try {
      const result = await mutate(id, change)
      if (change.kind === 'save') {
        if (result.kind !== 'text' || result.path !== change.path || result.text !== change.text)
          throw new Error('保存后重读不一致，草稿已保留。')
        // Never rebase an unrelated draft after a reconnect or a late reply.
        const latest = drafts.get(workspaceId, change.path)
        if (!disposed && latest && latest.original === original) {
          if (latest.text === result.text) drafts.discard(workspaceId, change.path)
          else drafts.put(workspaceId, { original: result, text: latest.text })
        }
      }
      if (ticket === generation) {
        saved.value = change.kind === 'save'
        display(result)
      }
    } catch (reason) {
      if (ticket === generation) error.value = message(reason)
    } finally {
      if (ticket === generation) writing.value = false
      release(id, ticket)
    }
  }
  function save() {
    const current = draft.value
    if (!current || conflict.value) return
    return write({
      kind: 'save',
      path: current.original.path,
      revision: current.original.revision,
      text: current.text,
    })
  }
  function change(operation: FileChange) {
    if (!page.value) return
    const paths = [operation.path]
    if (operation.kind === 'rename')
      paths.push(childPath(parentPath(operation.path), operation.name))
    if (
      draftPaths.value.some((item) =>
        paths.some((target) => item === target || item.startsWith(target + '/')),
      )
    ) {
      error.value = '此路径下有未保存的草稿，请先保存或撤销修改。'
      return
    }
    return write(operation)
  }
  return {
    path,
    page,
    loading,
    writing,
    error,
    saved,
    draft,
    draftPaths,
    conflict,
    listingPath,
    listBranch,
    open,
    edit,
    save,
    change,
    revert,
  }
}

export function remoteSize(size: number | null) {
  if (size === null) return '—'
  if (size < 1024) return size + ' B'
  const units = ['KB', 'MB', 'GB', 'TB', 'PB']
  let scaled = size
  let index = 0
  while (scaled >= 1024 * 1024 && index < units.length - 1) {
    scaled /= 1024
    index++
  }
  return (scaled / 1024).toFixed(1) + ' ' + units[index]
}

export function remoteTime(seconds: number | null) {
  if (seconds === null) return '—'
  const date = new Date(seconds * 1000)
  const two = (n: number) => String(n).padStart(2, '0')
  return (
    date.getFullYear() +
    '-' +
    two(date.getMonth() + 1) +
    '-' +
    two(date.getDate()) +
    ' ' +
    two(date.getHours()) +
    ':' +
    two(date.getMinutes())
  )
}
