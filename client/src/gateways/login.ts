import { Channel, invoke, isTauri } from '@tauri-apps/api/core'
import type { Host } from '../domain/types'
import { parseChallenge, routeRequest, type Challenge } from './verification'
import { isAddress, type Address, closePty } from './pty'

const errors = new Map([
  ['network', '无法连接，请检查网络和跳板机的转发权限。'],
  ['timeout', '登录超时，未建立会话'],
  ['identity', '无法使用私钥或用户证书。请检查本机文件、私钥口令、证书有效期和匹配关系。'],
  ['agent', '系统 SSH Agent 不可用。请确认已启动、支持会话绑定且只加载了一个 Ed25519 身份。'],
  ['changed', '登录前主机指纹已变更，已阻止认证。请通过可信渠道重新核验。'],
  ['auth', '认证未通过。请核对用户名、登录方式和服务器授权。'],
  ['credential', '系统凭据不可用。请确认系统窗口中的用户名与配置一致。'],
  ['partial_save', '跳板机密码已保存，目标主机密码保存失败，终端已关闭。'],
  ['save', '凭据未能保存，终端已关闭。'],
  ['terminal', '服务器没有确认终端或 Shell 请求。'],
  ['profile', '主机配置已变更，请重新打开客户端再试。'],
  ['busy', '请先完成当前连接，或返回已打开的会话。'],
  ['handshake', 'SSH 握手失败，请重新核验主机身份。'],
  ['trust', '未找到有效的主机信任记录。请重新核验。'],
])

type Outcome = { address: Address } | { message: string }

export function loginHost(
  host: Host,
  manual: boolean,
  via?: { jump: Host; show: (challenge: Challenge) => void },
) {
  if (!isTauri() || (manual && host.auth !== 'password' && via?.jump.auth !== 'password'))
    throw new Error('无法登录')
  const request = routeRequest(host, via?.jump)
  const { requestId } = request
  let challenge: Challenge | undefined
  let answered = false
  let cancelled = false
  let ready = false
  let finished = false
  let invalid = false
  let cancelFailed = false
  function sendCancel() {
    void invoke('ssh_cancel', { requestId }).catch(() => {
      cancelFailed = true
    })
  }
  function cancel() {
    if (cancelled || finished) return
    cancelled = true
    if (ready) sendCancel()
  }
  function accept() {
    if (finished || cancelled || answered || !challenge?.challengeId || challenge.prompt.previous)
      return
    answered = true
    void invoke('ssh_accept', { requestId, challengeId: challenge.challengeId }).catch(() => {
      invalid = true
      cancel()
    })
  }
  const events = new Channel<unknown>((event) => {
    if (finished) return
    if (!ready) {
      ready = true
      if (cancelled) {
        sendCancel()
        return
      }
      if (
        event &&
        typeof event === 'object' &&
        'type' in event &&
        event.type === 'ready' &&
        Object.keys(event).length === 1
      )
        return
    } else if (cancelled) return
    else if (via && !challenge) {
      try {
        challenge = parseChallenge(event, host, 'via')
        via.show(challenge)
        return
      } catch {
        // Invalid or unrenderable identity prompts must fail closed.
      }
    }
    invalid = true
    cancel()
  })
  async function run(): Promise<Outcome> {
    try {
      const address = await invoke<unknown>('ssh_login', {
        request,
        manual,
        events,
      })
      if (!isAddress(address)) return { message: '终端标识无效' }
      if (!ready || (challenge && !answered)) invalid = true
      if (cancelled || invalid) {
        try {
          await closePty(address)
        } catch {
          return { message: '无法确认迟到的会话已关闭，请检查连接状态' }
        }
        return { message: invalid ? '登录响应无效' : '连接已关闭' }
      }
      return { address }
    } catch (error) {
      const code =
        error &&
        typeof error === 'object' &&
        'requestId' in error &&
        error.requestId === requestId &&
        'code' in error &&
        typeof error.code === 'string'
          ? error.code
          : undefined
      // Once the backend commits the login, cancellation cannot undo a vault write.
      if (code === 'partial_save') return { message: errors.get(code) ?? '凭据仅部分保存' }
      if (invalid) return { message: '登录响应无效' }
      if (cancelFailed) return { message: '取消请求未确认，请检查连接状态' }
      if (cancelled || code === 'cancelled') return { message: '' }
      if (code) return { message: errors.get(code) ?? '未能建立登录会话' }
      return { message: '登录失败，请检查连接状态' }
    } finally {
      finished = true
    }
  }
  return { accept, cancel, done: run() }
}
