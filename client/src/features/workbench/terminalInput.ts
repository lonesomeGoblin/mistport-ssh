import type { Terminal } from '@xterm/xterm'

// Chromium can deliver keyup to a different view after a shortcut. xterm 6
// then ignores direct insertions until the next keyup. Handle edits at the
// focused textarea, leaving key translation and PTY modes to xterm.
export function bindTerminalInput(term: Terminal, notify: (message: string) => void) {
  if (!term.textarea || !term.element) throw new Error('终端输入框未就绪')
  const field = term.textarea
  const surface = term.element
  const listeners = new AbortController()
  const options = { capture: true, signal: listeners.signal }
  const preview = document.createElement('span')
  preview.className = 'composition-view'
  preview.setAttribute('aria-hidden', 'true')
  field.after(preview)
  let composing = false
  let candidate: string | null = null

  function position() {
    if (!composing) return
    const { left, top, lineHeight } = field.style
    Object.assign(preview.style, {
      left,
      top,
      lineHeight,
      fontFamily: term.options.fontFamily,
      fontSize: String(term.options.fontSize) + 'px',
    })
  }

  function reset() {
    composing = false
    candidate = null
    preview.textContent = ''
    preview.classList.remove('active')
  }

  function insert(text: string) {
    if (!text || field.readOnly || document.activeElement !== field) return
    if (/[\p{Cc}\p{Cf}\p{Cs}\p{Zl}\p{Zp}]/u.test(text)) {
      notify('已阻止输入多行文本或控制字符')
      return
    }
    term.input(text, true)
  }

  // No delayed textarea reads. A 229 keydown would otherwise make xterm
  // inspect the field on a timer, after the focus or selection may have moved.
  for (const type of ['keydown', 'keypress'] as const) {
    surface.addEventListener(
      type,
      (event) => {
        if (event.isComposing || event.keyCode === 229) event.stopImmediatePropagation()
      },
      options,
    )
  }
  const keys = term.onKey(({ domEvent }) => {
    if (domEvent.type === 'keypress') domEvent.preventDefault()
  })

  surface.addEventListener(
    'compositionstart',
    (event) => {
      event.stopImmediatePropagation()
      reset()
      composing =
        event.target === field &&
        event.isTrusted &&
        !field.readOnly &&
        document.activeElement === field
    },
    options,
  )
  surface.addEventListener(
    'compositionupdate',
    (event) => {
      event.stopImmediatePropagation()
      if (!event.isTrusted || !composing) return
      preview.textContent = event.data
      preview.classList.add('active')
      position()
    },
    options,
  )
  surface.addEventListener(
    'compositionend',
    (event) => {
      event.stopImmediatePropagation()
      if (event.isTrusted) reset()
    },
    options,
  )

  surface.addEventListener(
    'beforeinput',
    (event) => {
      if (!event.isTrusted || event.target !== field || !(event instanceof InputEvent)) return
      if (event.inputType === 'insertCompositionText' && composing) {
        candidate = event.data
        return
      }
      reset()
      if (event.inputType !== 'insertText' || event.isComposing || !event.cancelable) return
      event.preventDefault()
      insert(event.data ?? '')
    },
    options,
  )
  // In WebView2 compositionend can be untrusted. Only the browser's trusted
  // textInput between beforeinput and input confirms a candidate. Updates
  // alone, cancellation and focus loss must never write to the PTY.
  surface.addEventListener(
    'textInput',
    (event) => {
      if (
        !event.isTrusted ||
        !composing ||
        event.target !== field ||
        !('data' in event) ||
        event.data !== candidate
      )
        return
      reset()
      if (typeof event.data === 'string') insert(event.data)
    },
    options,
  )
  surface.addEventListener(
    'input',
    (event) => {
      event.stopImmediatePropagation()
      if (event.isTrusted) candidate = null
    },
    options,
  )
  surface.addEventListener('blur', reset, options)
  const render = term.onRender(position)
  return () => {
    listeners.abort()
    keys.dispose()
    render.dispose()
    preview.remove()
  }
}
