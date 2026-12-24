import type { Host } from '../domain/types'

export interface Gateway {
  readonly fixture: boolean
  initialHosts(): Host[]
  open(host: Host, signal: AbortSignal): Promise<void>
  save(host: Host): Host
}

// Fail closed until the native profile store and SSH trust flow are available.
export class DesktopGateway implements Gateway {
  readonly fixture = false
  initialHosts(): Host[] {
    return []
  }
  async open(): Promise<never> {
    throw new Error('当前开发版尚未接入 SSH 服务')
  }
  save(): never {
    throw new Error('当前开发版尚未接入本机主机库，配置未保存')
  }
}
