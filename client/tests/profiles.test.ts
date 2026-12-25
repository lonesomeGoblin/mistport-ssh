import { effectScope } from 'vue'
import { afterEach, describe, expect, it, vi } from 'vitest'
import { invoke, isTauri } from '@tauri-apps/api/core'
import { DesktopGateway } from '../src/gateways/desktop'
import { FixtureGateway } from '../src/gateways/fixture'
import type { Host } from '../src/domain/types'
import { emptyHost } from '../src/features/directory/hosts'
import { useProfiles } from '../src/features/directory/useProfiles'

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn(), isTauri: vi.fn(() => true) }))
const draft = { ...emptyHost(), name: 'lab', host: 'lab.example.invalid', user: 'demo' }
const stored = { ...draft, id: 'a'.repeat(32), version: 1 }

afterEach(() => vi.resetAllMocks())

describe('本机主机库 IPC', () => {
  const desktop = new DesktopGateway()

  it('在桌面外拒绝读写，不能回落到样例', async () => {
    vi.mocked(isTauri).mockReturnValue(false)
    await expect(desktop.initialHosts()).rejects.toThrow()
    await expect(desktop.save(draft)).rejects.toThrow()
    expect(invoke).not.toHaveBeenCalled()
  })

  it('新增使用空标识和初始版本，编辑使用原生返回的标识和版本', async () => {
    vi.mocked(invoke).mockResolvedValueOnce(stored).mockResolvedValueOnce([stored])
    expect(await desktop.save(draft)).toEqual(stored)
    expect(invoke).toHaveBeenCalledWith('profiles_save', {
      input: { ...draft, id: '', version: 0 },
    })
    const [loaded] = await desktop.initialHosts()
    expect(invoke).toHaveBeenCalledWith('profiles_list')
    const next = { ...loaded, favorite: true, version: 2 }
    vi.mocked(invoke).mockResolvedValueOnce(next)
    expect(await desktop.save({ ...loaded, favorite: true })).toEqual(next)
  })

  it('收藏时不提交上次成功时间，只采纳后端已保存的值', async () => {
    const expected = { ...stored, favorite: true, version: 2, order: 123456 }
    vi.mocked(invoke).mockResolvedValueOnce(expected)
    expect(await desktop.save({ ...stored, favorite: true, used: '伪造', order: 999 })).toEqual(
      expected,
    )
    expect(invoke).toHaveBeenCalledWith('profiles_save', { input: { ...stored, favorite: true } })
  })

  it('可保存私钥与证书认证偏好，但不接受路径和陌生认证类型', async () => {
    for (const auth of ['key', 'cert'] as const) {
      vi.mocked(invoke).mockResolvedValueOnce({ ...stored, auth })
      expect(await desktop.save({ ...draft, auth })).toEqual({ ...stored, auth })
      await expect(desktop.save({ ...draft, auth, cert: 'unexpected' })).rejects.toThrow()
    }
    vi.mocked(invoke).mockResolvedValueOnce([{ ...stored, auth: 'other' }])
    await expect(desktop.initialHosts()).rejects.toThrow()
  })

  it('未登记的密钥路径与额外字段均不得送往主机库', async () => {
    const extra = { ...draft, extra: 'unexpected' }
    await expect(desktop.save(extra)).rejects.toThrow()
    await expect(desktop.save({ ...draft, key: 'unregistered' })).rejects.toThrow()
    expect(invoke).not.toHaveBeenCalled()
  })

  it('拒绝无效、重复或悬空的返回记录和错误的保存回包', async () => {
    for (const invalid of [
      null,
      [draft],
      [stored, stored],
      [{ ...stored, used: '伪造' }],
      [{ ...stored, order: 8.64e15 + 1 }],
      [{ ...stored, port: 22 }],
      [{ ...stored, jump: 'b'.repeat(32) }],
    ]) {
      vi.mocked(invoke).mockResolvedValueOnce(invalid)
      await expect(desktop.initialHosts()).rejects.toThrow()
    }
    vi.mocked(invoke)
      .mockResolvedValueOnce(stored)
      .mockResolvedValueOnce({ ...stored, id: 'b'.repeat(32), version: 2 })
    await expect(desktop.save(stored)).rejects.toThrow()
    await expect(desktop.save(stored)).rejects.toThrow()
  })
})

function inventory(
  initialHosts: () => Host[] | Promise<Host[]>,
  save: (input: Host) => Promise<Host>,
) {
  const scope = effectScope()
  const notify = vi.fn()
  const profiles = scope.run(() => useProfiles({ initialHosts, save }, notify))
  if (!profiles) throw new Error('主机库作用域不可用')
  return { ...profiles, notify, close: () => scope.stop() }
}

describe('主机库异步确认', () => {
  it('已提交的时间只能更新同一版本，迟到事件不能覆盖新时间或新配置', () => {
    const p = inventory(() => [stored], vi.fn())
    const previous = p.trackLogin(stored)
    const latest = p.trackLogin(stored)
    latest(42)
    previous(40)
    p.trackLogin({ ...stored, version: 2 })(99)
    expect(p.hosts.value[0].order).toBe(42)
    const delayed = p.trackLogin(stored)
    p.close()
    delayed(101)
    expect(p.hosts.value[0].order).toBe(42)
  })

  it('跳板改绑刷新依赖主机并拒绝旧路线回执，改名保留后端时间', async () => {
    const target = { ...stored, id: 'b'.repeat(32), jump: stored.id, order: 52 }
    const renamed = { ...stored, name: '新跳板', version: 2 }
    const moved = { ...renamed, host: 'other.example.invalid', version: 3 }
    const list = vi
      .fn()
      .mockReturnValueOnce([target, stored])
      .mockReturnValueOnce([target, renamed])
      .mockReturnValue([moved, { ...target, order: 0 }])
    const p = inventory(list, vi.fn().mockResolvedValueOnce(renamed).mockResolvedValueOnce(moved))
    const recent = () => p.hosts.value.find((h) => h.id === target.id)?.order
    await p.save({ ...stored, name: renamed.name })
    expect(recent()).toBe(52)
    const delayed = p.trackLogin(target, renamed)
    await p.save({ ...renamed, host: moved.host })
    expect(recent()).toBe(0)
    delayed(53)
    expect(recent()).toBe(0)
    p.trackLogin(target, moved)(55)
    expect(recent()).toBe(55)
    p.close()
  })
  it('保存跳板等待并发写入和刷新，不把其他窗口的新地址交给自动核验', async () => {
    const target = { ...stored, id: 'b'.repeat(32), jump: stored.id }
    const saved = { ...stored, version: 2 }
    const newer = { ...saved, version: 3, host: 'changed.example.invalid' }
    const list = vi.fn().mockReturnValueOnce([stored, target]).mockReturnValue([newer, target])
    let release = () => {}
    const delayed = new Promise<Host>((resolve) => {
      release = () => resolve({ ...target, version: 2 })
    })
    const p = inventory(list, vi.fn().mockReturnValueOnce(delayed).mockResolvedValueOnce(saved))
    const other = p.save(target)
    const done = vi.fn()
    const gate = p.save(stored).then(done)
    await new Promise((resolve) => setTimeout(resolve, 0))
    expect(done).not.toHaveBeenCalled()
    release()
    await Promise.all([other, gate])
    expect(done).toHaveBeenCalledWith(undefined)
    expect(p.state.value).toBe('ready')
    expect(list).toHaveBeenCalledTimes(2)
    p.close()
  })

  it('系统时钟回拨时按会话先后采纳时间，旧会话的较大时间仍会被忽略', () => {
    const p = inventory(() => [{ ...stored, order: 5000 }], vi.fn())
    const first = p.trackLogin(stored)
    const second = p.trackLogin(stored)
    second(3000)
    first(6000)
    expect(p.hosts.value[0].order).toBe(3000)
    p.close()
  })

  it('加载失败保留失败状态，重试期间不写入，成功后显示已保存记录', async () => {
    const initial = vi
      .fn<() => Host[] | Promise<Host[]>>()
      .mockImplementationOnce(() => {
        throw new Error()
      })
      .mockResolvedValue([stored])
    const save = vi.fn()
    const profiles = inventory(initial, save)
    expect(profiles.state.value).toBe('failed')
    const retry = profiles.retry()
    profiles.retry()
    expect(profiles.state.value).toBe('loading')
    await profiles.save(draft)
    await retry
    expect(save).not.toHaveBeenCalled()
    expect(initial).toHaveBeenCalledTimes(2)
    expect(profiles.hosts.value).toEqual([stored])
    expect(profiles.state.value).toBe('ready')
    profiles.close()
  })

  it('确认后才同步收藏，拒绝同主机重复提交，其他主机互不阻塞', async () => {
    const other = { ...stored, id: 'b'.repeat(32), name: 'other' }
    let complete: (host: Host) => void = () => {
      throw new Error('not initialized')
    }
    const pending = new Promise<Host>((resolve) => {
      complete = resolve
    })
    const save = vi.fn((host: Host) =>
      host.id === stored.id ? pending : Promise.resolve({ ...host, version: 2 }),
    )
    const profiles = inventory(() => [stored, other], save)
    const next = { ...stored, favorite: true }
    const task = profiles.save(next)
    await profiles.save(next)
    expect(profiles.notify).toHaveBeenCalledWith('该主机正在保存，请稍后再试')
    await profiles.save({ ...other, favorite: true })
    expect(save).toHaveBeenCalledTimes(2)
    expect(profiles.hosts.value.find((h) => h.id === stored.id)?.favorite).toBe(false)
    expect(profiles.hosts.value.find((h) => h.id === other.id)?.favorite).toBe(true)
    complete({ ...next, version: 2 })
    expect(await task).toEqual({ ...next, version: 2 })
    expect(profiles.hosts.value.filter((h) => h.favorite)).toHaveLength(2)
    profiles.close()
  })

  it('写入失败时保留当前数据，不泄露异常详情，并允许重试', async () => {
    const save = vi
      .fn()
      .mockRejectedValueOnce('unexpected private value')
      .mockRejectedValueOnce('已存在同名连接')
      .mockResolvedValue(stored)
    const profiles = inventory(() => [], save)
    expect(await profiles.save(draft)).toBeUndefined()
    expect(profiles.notify).toHaveBeenLastCalledWith('主机库不可用，配置未保存')
    expect(profiles.hosts.value).toEqual([])
    await profiles.save(draft)
    expect(profiles.notify).toHaveBeenLastCalledWith('已存在同名连接')
    expect(await profiles.save(draft)).toEqual(stored)
    expect(profiles.hosts.value).toEqual([stored])
    profiles.close()
  })

  it('版本冲突后刷新列表并保留旧草稿，拒绝自动覆盖其他窗口的修改', async () => {
    const current = { ...stored, version: 2, user: 'other' }
    const initial = vi.fn().mockReturnValueOnce([stored]).mockResolvedValue([current])
    const save = vi.fn().mockRejectedValue('配置已变更，请重新加载后再试')
    const profiles = inventory(initial, save)
    const edit = { ...stored, user: 'draft' }
    expect(await profiles.save(edit)).toBeUndefined()
    expect(save).toHaveBeenCalledTimes(1)
    expect(edit).toEqual({ ...stored, user: 'draft' })
    expect(profiles.hosts.value).toEqual([current])
    expect(profiles.notify).toHaveBeenCalledWith('配置已变更，草稿未保存。请核对最新配置后重新编辑')
    profiles.close()
  })

  it('冲突刷新等待其他保存完成，读取失败时允许手动重试', async () => {
    const other = { ...stored, id: 'b'.repeat(32), name: 'other' }
    const next = { ...other, version: 2 }
    const initial = vi
      .fn()
      .mockReturnValueOnce([stored, other])
      .mockRejectedValueOnce('offline')
      .mockResolvedValue([next])
    let finish: (host: Host) => void = () => {
      throw new Error()
    }
    const task = new Promise<Host>((resolve) => {
      finish = resolve
    })
    const save = vi.fn().mockReturnValueOnce(task).mockRejectedValue('配置已变更，请重新加载后再试')
    const profiles = inventory(initial, save)
    const pending = profiles.save(other)
    await profiles.save(stored)
    expect(profiles.state.value).toBe('loading')
    expect(initial).toHaveBeenCalledTimes(1)
    finish(next)
    expect(await pending).toEqual(next)
    expect(profiles.state.value).toBe('failed')
    await profiles.retry()
    expect(profiles.hosts.value).toEqual([next])
    profiles.close()
  })

  it('销毁后忽略迟到的保存，样例模式仍只操作内存', async () => {
    const profiles = inventory(
      () => [],
      async () => stored,
    )
    const task = profiles.save(draft)
    profiles.close()
    expect(await task).toBeUndefined()
    expect(profiles.hosts.value).toEqual([])
    expect(profiles.notify).not.toHaveBeenCalled()
    const gateway = new FixtureGateway()
    const sample = gateway.save(draft)
    expect(sample.id).not.toBe('')
    expect(gateway.initialHosts()).toHaveLength(9)
    expect(invoke).not.toHaveBeenCalled()
  })
})
