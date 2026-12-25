import { vi, it, expect, beforeEach } from 'vitest'
import { emptyHost } from '../src/features/directory/hosts'
import { verifyHost, parseChallenge } from '../src/gateways/verification'
import { invoke } from '@tauri-apps/api/core'

let send: (e: unknown) => void
vi.mock('@tauri-apps/api/core', () => ({
  isTauri: () => true,
  invoke: vi.fn(),
  Channel: class {
    constructor(fn: typeof send) {
      send = fn
    }
  },
}))
const host = {
  ...emptyHost(),
  id: 'a'.repeat(32),
  version: 2,
  host: 'lab.example.invalid',
  port: '22',
}
const prompt = {
  role: 'target',
  viaJump: false,
  host: host.host,
  port: 22,
  algorithm: 'ssh-ed25519',
  fingerprint: 'SHA256:RqtpV1PW2INxdZ4st0k4Pyx0NjnIDlVwnrR1PaZNBNU',
  previous: null,
}
const challenge = { type: 'challenge', challengeId: '593919ba-045d-4205-a095-6f9ee15797e3', prompt }
const ready = { type: 'ready' }
const previous = {
  algorithm: 'ssh-ed25519',
  fingerprint: 'SHA256:EgTlCiwzi8pL3T0ZXQxeID4y39F1nIYBAvxsiCQ87HE',
}
beforeEach(() => {
  vi.resetAllMocks()
})

it('拒绝串线、缺失标识和可被接受的变化提示', () => {
  for (const invalid of [
    { ...challenge, challengeId: null },
    { ...challenge, prompt: { ...prompt, host: 'unrelated.invalid' } },
    { ...challenge, prompt: { ...prompt, port: 2200 } },
    { ...challenge, prompt: { ...prompt, previous } },
  ]) {
    expect(() => parseChallenge(invalid, host)).toThrow()
  }
})

it('立即取消会等原生登记，再恰好取消一次，不展示迟到的提示', async () => {
  const show = vi.fn()
  vi.mocked(invoke).mockRejectedValueOnce(new Error('cancelled')).mockResolvedValue(undefined)
  const check = verifyHost(host, show)
  check.cancel()
  check.cancel()
  expect(invoke).toHaveBeenCalledTimes(1)
  send(ready)
  send(challenge)
  check.accept()
  expect(invoke).toHaveBeenLastCalledWith('ssh_cancel', { requestId: expect.any(String) })
  expect(invoke).toHaveBeenCalledTimes(2)
  expect(show).not.toHaveBeenCalled()
  expect(await check.done).toBe('')
})

it('首次确认绑定当前挑战，重复确认和写入阶段的取消均被拒绝', async () => {
  const show = vi.fn()
  vi.mocked(invoke).mockResolvedValue(undefined)
  const check = verifyHost(host, show)
  send(ready)
  check.accept()
  expect(invoke).toHaveBeenCalledTimes(1)
  send(challenge)
  expect(show).toHaveBeenCalledWith({ prompt, challengeId: challenge.challengeId })
  check.accept()
  check.cancel()
  check.accept()
  expect(invoke).toHaveBeenCalledTimes(2)
  expect(invoke).toHaveBeenLastCalledWith('ssh_accept', {
    challengeId: challenge.challengeId,
    requestId: expect.any(String),
  })
  expect(await check.done).toBe('主机指纹已核验，尚未登录')
})

it('指纹变化仅允许取消，无法通过应答覆盖', async () => {
  vi.mocked(invoke).mockResolvedValue(undefined)
  const show = vi.fn()
  const check = verifyHost(host, show)
  send(ready)
  send({ ...challenge, prompt: { ...prompt, previous }, challengeId: null })
  expect(show).toHaveBeenCalledTimes(1)
  check.accept()
  expect(invoke).toHaveBeenCalledTimes(1)
  check.cancel()
  expect(await check.done).toBe('')
})

it('意外回包不能造成核验成功，错误不泄露外部文本', async () => {
  vi.mocked(invoke).mockResolvedValueOnce(undefined).mockRejectedValueOnce('private value')
  expect(await verifyHost(host, vi.fn()).done).toBe('主机核验结果无效')
  expect(await verifyHost(host, vi.fn()).done).toBe('主机核验失败，请稍后重试')
})
it('单跳首次核验只接受指定跳板的指纹', async () => {
  const target = { ...host, id: 'b'.repeat(32), jump: host.id, host: 'target.example.invalid' }
  const show = vi.fn()
  vi.mocked(invoke).mockResolvedValue(undefined)
  const check = verifyHost(target, show, host)
  send(ready)
  send({ ...challenge, prompt: { ...prompt, role: 'jump' } })
  expect(show).toHaveBeenCalledWith({
    challengeId: challenge.challengeId,
    prompt: { ...prompt, role: 'jump' },
  })
  check.accept()
  expect(await check.done).toBe('跳板机指纹已核验，尚未登录')
  const invalid = verifyHost(target, show, host)
  send(ready)
  send(challenge)
  expect(await invalid.done).toContain('无效')
  expect(invalid.verified).toBe(false)
  expect(show).toHaveBeenCalledTimes(1)
  expect(() => verifyHost(target, show)).toThrow()
})
