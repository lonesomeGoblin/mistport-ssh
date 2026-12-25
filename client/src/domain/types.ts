export const authMethods = ['password', 'key', 'agent', 'cert'] as const

export function isAuthMethod(value: unknown): value is Host['auth'] {
  return authMethods.some((method) => method === value)
}

export interface Host {
  id: string
  version: number
  name: string
  group: string
  host: string
  port: string
  user: string
  auth: (typeof authMethods)[number]
  key: string
  jump: string
  tags: string
  cert: string
  favorite: boolean
  used: string
  order: number
}

export interface Terminal {
  id: string
  host: Host
  label: string
  ordinal: number
  jumpSnapshot?: Host
  sessionId?: string
  stopped?: boolean
  exitCode?: number
}
