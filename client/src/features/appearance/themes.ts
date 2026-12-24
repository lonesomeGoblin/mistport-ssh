export interface Theme {
  id: string
  name: string
  scene: string
  accent: string
  blur: number
  panelAlpha: number
  panelOpacity: number
  bgDim: number
  termAlpha: number
}

export const presets: readonly Theme[] = [
  {
    id: 'aurora',
    name: '冷夜极光',
    scene: 'aurora',
    accent: '#5B8CFF',
    blur: 24,
    panelAlpha: 0.06,
    panelOpacity: 0.3,
    bgDim: 0.35,
    termAlpha: 0.68,
  },
  {
    id: 'ocean',
    name: '深海冰蓝',
    scene: 'ocean',
    accent: '#22D3EE',
    blur: 30,
    panelAlpha: 0.07,
    panelOpacity: 0.28,
    bgDim: 0.3,
    termAlpha: 0.58,
  },
  {
    id: 'dusk',
    name: '暮光紫',
    scene: 'dusk',
    accent: '#A78BFA',
    blur: 26,
    panelAlpha: 0.065,
    panelOpacity: 0.3,
    bgDim: 0.32,
    termAlpha: 0.64,
  },
  {
    id: 'midnight',
    name: '极夜黑',
    scene: 'mono',
    accent: '#7DD3FC',
    blur: 10,
    panelAlpha: 0.045,
    panelOpacity: 0.42,
    bgDim: 0.6,
    termAlpha: 0.86,
  },
]

export const sliders = [
  { key: 'panelAlpha', label: '玻璃明度', min: 0.01, max: 0.2, step: 0.005 },
  { key: 'blur', label: '磨砂模糊', min: 0, max: 40, step: 1 },
  { key: 'panelOpacity', label: '面板不透明度', min: 0.05, max: 0.9, step: 0.01 },
] as const

export const accents = [
  ['#5B8CFF', '星云蓝'],
  ['#22D3EE', '冰青'],
  ['#A78BFA', '紫雾'],
  ['#7DD3FC', '晴空'],
  ['#34D399', '青绿'],
  ['#FB7185', '玫瑰'],
] as const

export function restorePreferences(input: unknown) {
  const themes = presets.map((theme) => ({ ...theme }))
  const state = { themes, active: 0, background: '' }
  if (typeof input !== 'object' || !input) return state
  if (
    'active' in input &&
    typeof input.active === 'number' &&
    Number.isInteger(input.active) &&
    input.active >= 0 &&
    input.active < themes.length
  )
    state.active = input.active
  if (
    'background' in input &&
    typeof input.background === 'string' &&
    /^data:image\/jpeg;base64,[a-zA-Z0-9+/]+=*$/.test(input.background)
  )
    state.background = input.background
  if ('themes' in input && Array.isArray(input.themes)) {
    for (const stored of input.themes) {
      if (typeof stored !== 'object' || !stored) continue
      const theme = themes.find((theme) => theme.id === stored.id)
      if (!theme) continue
      if (typeof stored.accent === 'string' && /^#[0-9a-f]{6}$/i.test(stored.accent))
        theme.accent = stored.accent.toUpperCase()
      for (const { key, min, max } of sliders) {
        const value: unknown = stored[key]
        if (typeof value === 'number' && value >= min && value <= max) theme[key] = value
      }
    }
  }
  return state
}

export function renderTheme(theme: Theme, background: string) {
  const style = document.documentElement.style
  style.setProperty('--blur', theme.blur + 'px')
  style.setProperty('--panel-alpha', String(theme.panelAlpha))
  style.setProperty('--panel-opacity', String(theme.panelOpacity))
  style.setProperty('--popover-alpha', String(Math.min(0.94, 0.36 + theme.panelOpacity * 0.62)))
  style.setProperty('--bg-dim', String(theme.bgDim))
  style.setProperty('--term-alpha', String(theme.termAlpha))
  style.setProperty('--accent', theme.accent)
  document.body.dataset.scene = theme.scene
  document.body.classList.toggle('has-photo', !!background)
  const photo = document.getElementById('bgPhoto')
  if (photo) photo.style.backgroundImage = background ? 'url("' + background + '")' : ''
}
