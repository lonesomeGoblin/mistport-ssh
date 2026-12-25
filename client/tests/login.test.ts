import { beforeEach, it, expect, vi } from 'vitest'
import { invoke, isTauri } from '@tauri-apps/api/core'
import { emptyHost } from '../src/features/directory/hosts'
import { loginHost } from '../src/gateways/login'
let send: (message: unknown) => void
vi.mock('@tauri-apps/api/core', () => ({
  invoke: vi.fn(),
  isTauri: vi.fn(() => true),
  Channel: class {
    constructor(fn: typeof send) {
      send = fn
    }
  },
}))
const profile = { ...emptyHost(), id: 'b'.repeat(32), version: 2, host: 'lab.example.invalid' }
const address = { sessionId: crypto.randomUUID(), terminalId: crypto.randomUUID() }
const ready = { type: 'ready' }
beforeEach(() => vi.resetAllMocks())
it('不向登录命令传递地址或凭据，只交付有效通道', async () => {
  vi.mocked(invoke).mockResolvedValueOnce(address)
  const task = loginHost(profile, true)
  send(ready)
  expect(await task.done).toEqual({ address })
  expect(invoke).toHaveBeenCalledWith('ssh_login', {
    manual: true,
    events: expect.anything(),
    request: { requestId: expect.any(String), hostId: profile.id, profileVersion: profile.version },
  })
  task.cancel()
  expect(invoke).toHaveBeenCalledTimes(1)
})
it('普通浏览器和跳板配置不能触发直连', () => {
  expect(() => loginHost({ ...profile, jump: 'a'.repeat(32) }, false)).toThrow()
  vi.mocked(isTauri).mockReturnValue(false)
  expect(() => loginHost(profile, false)).toThrow()
  expect(invoke).not.toHaveBeenCalled()
})
it('登录结果晚于取消时，主动关闭未接管的终端', async () => {
  vi.mocked(invoke).mockResolvedValueOnce(address).mockResolvedValue(undefined)
  const task = loginHost(profile, false)
  task.cancel()
  send(ready)
  expect(await task.done).toEqual({ message: '连接已关闭' })
  expect(invoke).toHaveBeenLastCalledWith('pty_close', { address })
})
it('未能确认迟到会话关闭时明确提示', async () => {
  vi.mocked(invoke)
    .mockResolvedValueOnce(address)
    .mockResolvedValueOnce(undefined)
    .mockRejectedValueOnce(new Error())
  const task = loginHost(profile, false)
  send(ready)
  task.cancel()
  expect(await task.done).toEqual({ message: '无法确认迟到的会话已关闭，请检查连接状态' })
})
it('换钥阻止认证，只有本请求的错误码可以控制提示', async () => {
  const run = async (info: (id: string) => object) => {
    vi.mocked(invoke).mockImplementationOnce((_command, args) => {
      const request = args && 'request' in args ? args.request : undefined
      if (
        !request ||
        typeof request !== 'object' ||
        !('requestId' in request) ||
        typeof request.requestId !== 'string'
      )
        throw new Error()
      return Promise.reject(info(request.requestId))
    })
    const task = loginHost(profile, false)
    send(ready)
    return task.done
  }
  expect(await run((requestId) => ({ requestId, code: 'partial_save' }))).toEqual({
    message: '跳板机密码已保存，目标主机密码保存失败，终端已关闭。',
  })
  expect(
    await run((requestId) => ({ requestId, code: 'changed', safeMessage: 'unexpected' })),
  ).toEqual({ message: '登录前主机指纹已变更，已阻止认证。请通过可信渠道重新核验。' })
  expect(
    await run(() => ({ requestId: 'wrong', code: 'changed', safeMessage: 'unexpected' })),
  ).toEqual({ message: '登录失败，请检查连接状态' })
})

it('私钥与用户证书模式仅提交配置标识和版本，拒绝透传路径与密码模式参数', async () => {
  for (const auth of ['key', 'cert'] as const) {
    const host = { ...profile, auth }
    expect(() => loginHost({ ...host, key: 'unexpected' }, false)).toThrow()
    expect(() => loginHost({ ...host, cert: 'unexpected' }, false)).toThrow()
    expect(() => loginHost(host, true)).toThrow()
    vi.mocked(invoke).mockResolvedValueOnce(address)
    const task = loginHost(host, false)
    send(ready)
    expect(await task.done).toEqual({ address })
    expect(invoke).toHaveBeenLastCalledWith('ssh_login', {
      request: { requestId: expect.any(String), hostId: host.id, profileVersion: host.version },
      manual: false,
      events: expect.anything(),
    })
  }
  expect(invoke).toHaveBeenCalledTimes(2)
})
const jump = { ...profile, id: 'c'.repeat(32), host: 'jump.example.invalid', version: 3 }
const target = { ...profile, jump: jump.id }
const prompt = {
  role: 'target',
  host: target.host,
  port: 22,
  viaJump: true,
  algorithm: 'ssh-ed25519',
  fingerprint: 'SHA256:RqtpV1PW2INxdZ4st0k4Pyx0NjnIDlVwnrR1PaZNBNU',
  previous: null,
}
const challenge = { type: 'challenge', challengeId: crypto.randomUUID(), prompt }
it('单跳只传两端版本，接受目标后仍能取消并回收迟到终端', async () => {
  const show = vi.fn()
  vi.mocked(invoke).mockResolvedValueOnce(address).mockResolvedValue(undefined)
  const task = loginHost(target, true, { jump, show })
  expect(invoke).toHaveBeenCalledWith('ssh_login', {
    request: {
      requestId: expect.any(String),
      hostId: target.id,
      profileVersion: target.version,
      jump: { hostId: jump.id, profileVersion: jump.version },
    },
    manual: true,
    events: expect.anything(),
  })
  send(ready)
  send(challenge)
  expect(show).toHaveBeenCalledWith({ challengeId: challenge.challengeId, prompt })
  task.accept()
  task.accept()
  task.cancel()
  expect(await task.done).toEqual({ message: '连接已关闭' })
  expect(vi.mocked(invoke).mock.calls.map(([cmd]) => cmd)).toEqual([
    'ssh_login',
    'ssh_accept',
    'ssh_cancel',
    'pty_close',
  ])
})
it('跳板错误、嵌套或多余时不发起登录', () => {
  const show = vi.fn()
  for (const gate of [
    { ...jump, id: target.id },
    { ...jump, jump: profile.id },
    { ...jump, version: 0 },
  ]) {
    expect(() => loginHost(target, false, { jump: gate, show })).toThrow()
  }
  expect(() => loginHost(profile, false, { jump, show })).toThrow()
  expect(invoke).not.toHaveBeenCalled()
})
it('登录时拒绝直连提示、跳板提示、重复挑战和未确认的目标', async () => {
  for (const messages of [
    [{ ...challenge, prompt: { ...prompt, viaJump: false } }],
    [{ ...challenge, prompt: { ...prompt, host: jump.host, role: 'jump', viaJump: false } }],
    [challenge, challenge],
    [challenge],
  ]) {
    vi.mocked(invoke).mockResolvedValueOnce(address).mockResolvedValue(undefined)
    const task = loginHost(target, false, { jump, show: vi.fn() })
    send(ready)
    messages.forEach(send)
    expect(await task.done).toEqual({ message: '登录响应无效' })
    expect(invoke).toHaveBeenLastCalledWith('pty_close', { address })
  }
})
it('目标换钥只展示变化并允许取消，不能确认', async () => {
  const show = vi.fn()
  vi.mocked(invoke).mockRejectedValueOnce(new Error()).mockResolvedValue(undefined)
  const task = loginHost(target, false, { jump, show })
  send(ready)
  const previous = {
    algorithm: prompt.algorithm,
    fingerprint: 'SHA256:EgTlCiwzi8pL3T0ZXQxeID4y39F1nIYBAvxsiCQ87HE',
  }
  send({ ...challenge, prompt: { ...prompt, previous }, challengeId: null })
  expect(show).toHaveBeenCalledTimes(1)
  task.accept()
  task.cancel()
  expect(await task.done).toEqual({ message: '' })
  expect(vi.mocked(invoke).mock.calls.map(([cmd]) => cmd)).toEqual(['ssh_login', 'ssh_cancel'])
})
it('取消太晚时仍报告已发生的部分保存', async () => {
  vi.mocked(invoke)
    .mockImplementationOnce((_command, args) => {
      const request = args && 'request' in args ? args.request : undefined
      if (!request || typeof request !== 'object' || !('requestId' in request)) throw new Error()
      return Promise.reject({ requestId: request.requestId, code: 'partial_save' })
    })
    .mockResolvedValue(undefined)
  const task = loginHost(target, true, { jump, show: vi.fn() })
  send(ready)
  task.cancel()
  expect(await task.done).toEqual({
    message: '跳板机密码已保存，目标主机密码保存失败，终端已关闭。',
  })
})
