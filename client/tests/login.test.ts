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
