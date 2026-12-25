import assert from 'node:assert/strict'
import { fileURLToPath } from 'node:url'
import vue from '@vitejs/plugin-vue'
import { build } from 'vite'
import { isolated, launch } from './browser.mjs'

// Build the actual Vue component in memory with no desktop bridge or production test entry.
const harness = `
  import { createApp, h, ref, reactive } from 'vue'
  import LiveTerminal from '/src/features/workbench/LiveTerminal.vue'
  import '/src/styles/mp1.css'
  const state = reactive({ terminalId: 'local', visible: true, searching: false, stopped: false })
  const events = { input: [], sizes: [], notifications: [], ready: 0, copies: [], links: 0 }
  Object.defineProperty(navigator, 'clipboard', {
    value: { writeText: async (text) => events.copies.push(text) },
  })
  window.open = () => { events.links++; return null }
  const pane = ref()
  const app = createApp(() => h(LiveTerminal, {
    ref: pane, ...state,
    onReady: () => events.ready++,
    onInput: (bytes) => events.input.push(...bytes),
    onResize: (cols, rows) => events.sizes.push([cols, rows]),
    onToast: (message) => events.notifications.push(message),
    onDismiss: () => state.searching = false,
  }))
  app.mount('#app')
  window.harness = { state, events, terminal: pane.value, dispose: () => app.unmount() }
  document.querySelector('#copy').onclick = () => pane.value.copy()
`
const { output } = await build({
  configFile: false,
  root: fileURLToPath(new URL('../', import.meta.url)),
  logLevel: 'error',
  plugins: [
    vue(),
    {
      name: 'live-terminal-test',
      resolveId: (id) => (id === 'virtual:live' ? id : null),
      load: (id) => (id === 'virtual:live' ? harness : null),
    },
  ],
  build: { write: false, rolldownOptions: { input: 'virtual:live' } },
})
const browser = await launch()
try {
  const { page, context, errors } = await isolated(browser, 'about:blank')
  await page.setContent(
    '<div id="app"></div><button style="position:fixed;bottom:0;z-index:10" id="copy">复制</button>',
  )
  for (const asset of output.filter((file) => file.fileName.endsWith('.css'))) {
    await page.addStyleTag({ content: asset.source })
  }
  const entry = output.find((file) => file.isEntry)
  assert.ok(entry)
  await page.addScriptTag({ type: 'module', content: entry.code })
  await page.waitForFunction(() => window.harness?.events.sizes.length)
  const events = () => page.evaluate(() => window.harness.events)
  const write = (text) =>
    page.evaluate(
      (bytes) => window.harness.terminal.write(Uint8Array.from(bytes)),
      Array.from(typeof text === 'string' ? Buffer.from(text) : text),
    )
  const setState = (change) =>
    page.evaluate((change) => Object.assign(window.harness.state, change), change)
  const textarea = page.locator('.xterm-helper-textarea')
  const focused = () => textarea.evaluate((field) => document.activeElement === field)
  assert.equal((await events()).ready, 1)
  // A focused block cursor must keep alternating after a redraw and refocus.
  // Check the actual rendered colors rather than an animation's play state.
  const blink = async () => {
    for (const lit of [true, false, true]) {
      await page.waitForFunction((lit) => {
        const cursor = document.querySelector('.xterm-rows.xterm-focus .xterm-cursor-block')
        if (!cursor) return false
        const style = getComputedStyle(cursor)
        return lit
          ? style.backgroundColor === 'rgb(128, 165, 255)'
          : style.color === 'rgb(128, 165, 255)' && style.backgroundColor === 'rgba(0, 0, 0, 0)'
      }, lit)
    }
  }
  await blink()
  await textarea.evaluate((field) => field.blur())
  await page.waitForFunction(() => !document.querySelector('.xterm-rows.xterm-focus'))
  await textarea.focus()
  await blink()
  assert.ok(await focused())
  await page.keyboard.press('a')
  await page.keyboard.press('Control+c')
  assert.deepEqual((await events()).input, [97, 3])
  await textarea.evaluate((target) => {
    const clipboardData = new DataTransfer()
    clipboardData.setData('text/plain', 'unauthorized')
    target.dispatchEvent(
      new ClipboardEvent('paste', { clipboardData, bubbles: true, cancelable: true }),
    )
  })
  assert.equal((await events()).notifications.length, 1)
  assert.deepEqual((await events()).input, [97, 3])

  await textarea.evaluate((target) => {
    target.dispatchEvent(
      new InputEvent('input', { inputType: 'insertText', data: 'script', bubbles: true }),
    )
    target.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', keyCode: 13, bubbles: true }))
  })
  assert.deepEqual((await events()).input, [97, 3])

  await write('\x1b]5')
  await write('2;c;ZGF0YQ==\x07\x1b]52;c;?\x07\x1b]8;;https://example.invalid/\x07')
  await write('link\x1b]8;;\x1b\\\r\n')
  await page.waitForFunction(() =>
    document.querySelector('.xterm-rows').textContent.includes('link'),
  )
  const screen = page.locator('.xterm-screen')
  await screen.hover({ position: { x: 3, y: 4 } })
  assert.equal(await page.locator('.xterm-cursor-pointer').count(), 0)
  await screen.click({ position: { x: 3, y: 4 } })
  assert.equal((await events()).links, 0)
  assert.deepEqual((await events()).copies, [])
  assert.deepEqual((await events()).input, [97, 3])
  const message = Buffer.from('雾港・one\r\n雾港・two')
  await write(message.subarray(0, 1))
  await setState({ visible: false })
  await write(message.subarray(1))
  await setState({ visible: true })
  assert.ok(await focused())
  await blink()
  await page.locator('#copy').click()
  await page.waitForFunction(() => window.harness.events.copies.length === 1)
  assert.deepEqual((await events()).copies, ['link\n雾港・one\n雾港・two'])

  await setState({ searching: true })
  const search = page.getByRole('textbox', { name: '查找终端输出' })
  await search.fill('雾港')
  const count = page.locator('#termFindCount')
  assert.equal(await count.textContent(), '1/2')
  await search.press('Enter')
  assert.equal(await count.textContent(), '2/2')
  await search.press('Shift+Enter')
  assert.equal(await count.textContent(), '1/2')
  await page.getByRole('button', { name: '关闭搜索' }).click()
  assert.ok(await focused())

  await page.setViewportSize({ width: 800, height: 600 })
  await page.waitForFunction(() => window.harness.events.sizes.length > 1)
  const sizes = (await events()).sizes
  assert.notDeepEqual(sizes.at(-1), sizes[0])
  await blink()
  assert.ok(sizes.every(([cols, rows]) => cols >= 2 && cols <= 512 && rows >= 1 && rows <= 256))
  await page.keyboard.insertText('雾港')
  const typed = [97, 3, ...Buffer.from('雾港')]
  assert.deepEqual((await events()).input, typed)
  // xterm consumes the first output after a keystroke synchronously. Drain that
  // write so the disposal case below exercises a genuinely pending callback.
  await write('\x1b[0m')
  await setState({ stopped: true })
  await page.keyboard.press('b')
  assert.deepEqual((await events()).input, typed)
  assert.equal(await textarea.evaluate((field) => field.readOnly), true)
  await page.evaluate(() => window.harness.terminal.clear())
  await page.locator('#copy').click()
  assert.equal((await events()).copies.at(-1), '雾港・two')
  const cancelled = await page.evaluate(async () => {
    const { terminal, dispose } = window.harness
    const pending = terminal.write(new Uint8Array([97]))
    dispose()
    return pending.then(
      () => false,
      () => true,
    )
  })
  assert.ok(cancelled)
  assert.equal(await textarea.count(), 0)
  assert.deepEqual(errors, [])
  await context.close()
  console.log('Live terminal isolation, UTF-8, search, resize, output and disposal OK')
} finally {
  await browser.close()
}
