import { computed, onBeforeUnmount, onMounted, shallowRef, type Ref } from 'vue'

export function columnWidths(
  screen: number,
  available: number,
  hidden: boolean,
  tree: number,
  ai: number,
) {
  const reserved = hidden || screen < 950 ? 0 : screen <= 1220 ? 270 : Math.min(560, ai || 308)
  const columns = available - 420 - 40
  const treeMax = Math.max(188, Math.min(520, columns - reserved))
  const treeWidth = Math.max(188, Math.min(treeMax, tree || (screen > 1220 ? 252 : 214)))
  const aiMax = Math.max(240, Math.min(560, columns - treeWidth))
  const aiWidth = Math.max(240, Math.min(aiMax, ai || 308))
  return { treeWidth, treeMax, aiWidth, aiMax }
}

export function useColumns(
  element: Readonly<Ref<HTMLElement | null>>,
  hidden: () => boolean,
  notify: (text: string) => void,
) {
  const viewport = shallowRef(innerWidth)
  const available = shallowRef(innerWidth - 34)
  function load(key: string) {
    try {
      const width = Number(sessionStorage.getItem('mistport.' + key))
      return Number.isFinite(width) && width > 0 ? width : 0
    } catch {
      notify('无法读取面板宽度，使用默认值')
      return 0
    }
  }
  const tree = shallowRef(load('treeWidth'))
  const ai = shallowRef(load('aiWidth'))
  function change(side: 'tree' | 'ai', width: number) {
    const preference = side === 'tree' ? tree : ai
    preference.value = width
    try {
      sessionStorage.setItem('mistport.' + side + 'Width', String(width))
    } catch {
      notify('面板宽度仅在本次打开期间有效')
    }
  }
  const dimensions = computed(() =>
    columnWidths(viewport.value, available.value, hidden(), tree.value, ai.value),
  )
  function measure() {
    viewport.value = innerWidth
    if (element.value?.clientWidth) available.value = element.value.clientWidth
  }
  const observer = new ResizeObserver(measure)
  onMounted(() => {
    if (element.value) observer.observe(element.value)
    measure()
    window.addEventListener('resize', measure)
  })
  onBeforeUnmount(() => {
    observer.disconnect()
    window.removeEventListener('resize', measure)
  })
  return { dimensions, change }
}
