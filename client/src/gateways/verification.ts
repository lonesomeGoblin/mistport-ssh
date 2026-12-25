import { Channel, invoke, isTauri } from '@tauri-apps/api/core'
import { isAuthMethod, type Host } from '../domain/types'
import { parseTrustPrompt, type TrustPrompt } from '../features/trust/trust'

export type Challenge = { challengeId: string | null; prompt: TrustPrompt }

export function routeRequest(host: Host, jump?: Host) {
  const reference = (profile: Host) => {
    if (
      !profile.id ||
      !Number.isSafeInteger(profile.version) ||
      profile.version < 1 ||
      !isAuthMethod(profile.auth) ||
      profile.key ||
      profile.cert
    )
      throw new Error('无效的连接配置')
    return { hostId: profile.id, profileVersion: profile.version }
  }
  if (jump ? jump.id !== host.jump || jump.id === host.id || jump.jump : host.jump)
    throw new Error('跳板配置无效')
  return {
    requestId: crypto.randomUUID(),
    ...reference(host),
    ...(jump ? { jump: reference(jump) } : {}),
  }
}

export function parseChallenge(
  event: unknown,
  host: Host,
  step: 'direct' | 'jump' | 'via' = 'direct',
): Challenge {
  if (
    !event ||
    typeof event !== 'object' ||
    Object.keys(event).length !== 3 ||
    !('type' in event) ||
    event.type !== 'challenge' ||
    !('prompt' in event) ||
    !('challengeId' in event)
  )
    throw new Error('核验请求无效')
  const prompt = parseTrustPrompt(event.prompt)
  const { challengeId } = event
  if (
    prompt.role !== (step === 'jump' ? 'jump' : 'target') ||
    prompt.viaJump !== (step === 'via') ||
    Boolean(host.jump) !== (step === 'via') ||
    prompt.host !== host.host ||
    String(prompt.port) !== host.port
  )
    throw new Error('核验目标不匹配')
  if (prompt.previous !== null) {
    if (challengeId !== null) throw new Error('禁止替换主机密钥')
    return { prompt, challengeId: null }
  }
  if (
    typeof challengeId !== 'string' ||
    !/^[a-f0-9]{8}-(?:[a-f0-9]{4}-){3}[a-f0-9]{12}$/.test(challengeId)
  )
    throw new Error('核验标识无效')
  return { prompt, challengeId }
}

const messages = new Map([
  ['network', '无法连接，请检查地址、端口和网络'],
  ['timeout', '主机核验超时，请重试'],
  ['handshake', 'SSH 握手失败，请检查服务是否支持 Ed25519 主机密钥'],
  ['profile', '配置不可用或已变更，请重新打开客户端再试'],
  ['busy', '请先完成当前主机核验'],
  ['trust', '信任记录未更新，请重新核对主机身份'],
])

export function verifyHost(host: Host, show: (challenge: Challenge) => void, jump?: Host) {
  if (!isTauri() || !host.id || host.version < 1) throw new Error('需要桌面主机库')
  const request = routeRequest(host, jump)
  const { requestId } = request
  let verified = false
  let answered = false
  let closed = false
  let challenge: Challenge | undefined
  let failure = ''
  let registered = false
  const sendCancel = () => {
    void invoke('ssh_cancel', { requestId }).catch(() => {
      failure = '取消请求未送达，请等待本次核验超时'
    })
  }
  const cancel = () => {
    if (closed || answered) return
    closed = true
    if (registered) sendCancel()
  }
  const events = new Channel<unknown>((event) => {
    if (!registered) {
      registered = true
      if (closed) {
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
      failure = '主机核验信息无效，未保存信任记录'
      cancel()
      return
    }
    if (closed || answered) return
    try {
      if (challenge) throw new Error('重复核验请求')
      challenge = parseChallenge(event, jump ?? host, jump ? 'jump' : 'direct')
      show(challenge)
    } catch {
      failure = '主机核验信息无效，未保存信任记录'
      cancel()
    }
  })
  const accept = () => {
    if (closed || answered || !challenge?.challengeId || challenge.prompt.previous) return
    answered = true
    void invoke('ssh_accept', { requestId, challengeId: challenge.challengeId }).catch(() => {
      answered = false
      failure = '确认已失效，请重新核验'
      cancel()
    })
  }
  async function run() {
    try {
      await invoke('ssh_verify', { request, events })
      if (closed) return failure
      if (!registered || (challenge && !answered)) return '主机核验结果无效'
      verified = true
      return jump ? '跳板机指纹已核验，尚未登录' : '主机指纹已核验，尚未登录'
    } catch (error) {
      if (closed) return failure
      if (
        error &&
        typeof error === 'object' &&
        'requestId' in error &&
        error.requestId === requestId &&
        'code' in error &&
        typeof error.code === 'string' &&
        messages.has(error.code)
      )
        return messages.get(error.code)
      return '主机核验失败，请稍后重试'
    } finally {
      closed = true
    }
  }
  return {
    accept,
    cancel,
    done: run(),
    get verified() {
      return verified
    },
  }
}
