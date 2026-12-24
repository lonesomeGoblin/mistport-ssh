export interface Host {
  id: string
  name: string
  group: string
  host: string
  port: string
  user: string
  auth: 'key' | 'agent' | 'password' | 'cert'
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
}
