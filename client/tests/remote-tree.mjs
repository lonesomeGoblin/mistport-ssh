import { fileURLToPath } from 'node:url'
import { build } from 'vite'
import vue from '@vitejs/plugin-vue'
import { isolated, launch, settled } from './browser.mjs'
import assert from 'node:assert/strict'
// Exercise live components with synthetic IPC only, without a test entry in production.
const harness = `
import { createApp, h, shallowRef } from 'vue'
import Assistant from '/src/features/assistant/Assistant.vue'
import Workbench from '/src/features/workbench/Workbench.vue'
import { createRemoteDrafts } from '/src/features/files/remoteFiles.ts'
import { emptyHost } from '/src/features/directory/hosts.ts'
import '/src/styles/mp1.css'
const tabs = ['one', 'two'].map((name) => ({
  id: name, sessionId: name, ordinal: 1, label: name, host: { ...emptyHost(), id: name, name },
}))
const active = shallowRef(tabs[0])
const events = []
const file = {
  kind: 'file',
  name: 'same.js',
  size: 20,
  modified: 100,
  permissions: '-rw-------',
  revision: 'b'.repeat(64),
}
const folder = { ...file, kind: 'directory', name: 'child', revision: 'c'.repeat(64) }
const home = { kind: 'directory', path: '/home', entries: [folder, file] }
const nested = {
  kind: 'directory',
  path: '/home/child',
  entries: [{ ...file, revision: 'd'.repeat(64) }],
}
window.isTauri = true
window.__TAURI_INTERNALS__ = {
  invoke: async (cmd, { request }) => {
    const { requestId, sessionId, path, change } = request
    const result = { requestId, sessionId }
    if (cmd === 'monitor_read') {
      events.push([cmd, sessionId])
      throw new Error('monitor unavailable')
    }
    events.push([cmd, path ?? change?.path ?? null, change?.revision ?? null])
    if (cmd === 'sftp_browse') {
      if (path === '/home/same.js')
        return {
          ...result,
          page: { kind: 'text', path, revision: 'e'.repeat(64), text: sessionId === 'one' ? 'original' : 'second host' },
        }
      return { ...result, page: path === nested.path ? nested : home }
    }
    if (cmd === 'sftp_mutate') return { ...result, page: nested }
    throw new Error('unexpected')
  },
}
const drafts = createRemoteDrafts()
const aiHidden = shallowRef(true)
const onlineTerminals = new Set(tabs.map((tab) => tab.id))
const app = createApp(() =>
  h(Workbench, {
    tabs,
    active: active.value,
    onActivate: (id) => { active.value = tabs.find((tab) => tab.id === id) },
    visible: true,
    aiHidden: aiHidden.value,
    queueOpen: false,
    fixture: false,
    drafts,
    onTransfer: ({ path, direction, tab }) => events.push([direction, path, tab.sessionId]),
  }, () => h(Assistant, {
    terminalName: active.value.label,
    user: 'tester',
    visible: !aiHidden.value,
    onlineTerminals,
    fixture: false,
  })),
)
app.mount('#app')
window.harness = {
  events,
  toggle: () => { aiHidden.value = !aiHidden.value },
  close: () => app.unmount(),
}
`
const { output } = await build({
  root: fileURLToPath(new URL('../', import.meta.url)),
  configFile: false,
  logLevel: 'error',
  plugins: [
    vue(),
    {
      name: 'tree-test',
      resolveId: (id) => (id === 'virtual:tree' ? id : null),
      load: (id) => (id === 'virtual:tree' ? harness : null),
    },
  ],
  build: {
    write: false,
    rolldownOptions: { input: 'virtual:tree', output: { codeSplitting: false } },
  },
})
async function checkAssistant(page, width) {
  await page.setViewportSize({ width, height: 800 })
  await settled(page)
  const panel = page.locator('#aiPanel')
  const main = page.locator('.main')
  const before = await main.boundingBox()
  assert.equal(before.x + before.width, width - 10)
  for (const visible of [true, false]) {
    const transitions = await page.evaluate(async () => {
      const workspace = document.querySelector('#deskWorkspace')
      const panel = document.querySelector('#aiPanel')
      const ended = []
      const record = (event) => {
        if (event.target === workspace || event.target === panel)
          ended.push([
            event.target === panel ? 'panel' : 'workspace',
            event.propertyName,
            event.elapsedTime,
          ])
      }
      workspace.addEventListener('transitionend', record)
      try {
        window.harness.toggle()
        await new Promise((resolve) => requestAnimationFrame(resolve))
        await Promise.all(
          [workspace, panel].flatMap((el) => el.getAnimations().map((a) => a.finished)),
        )
        await new Promise((resolve) => requestAnimationFrame(resolve))
        return ended
      } finally {
        workspace.removeEventListener('transitionend', record)
      }
    })
    assert.deepEqual(transitions.sort(), [
      ['panel', 'opacity', 0.24],
      ['workspace', 'grid-template-columns', 0.32],
      ['workspace', 'padding-right', 0.32],
    ])
    const size = width > 1220 ? 308 : 270
    assert.equal(await panel.evaluate((el) => el.inert), !visible)
    assert.equal(await panel.evaluate((el) => getComputedStyle(el).opacity), visible ? '1' : '0')
    assert.ok(
      await page.locator('#deskWorkspace').evaluate((el) => el.scrollWidth <= el.clientWidth),
    )
    assert.equal(await panel.evaluate((el) => el.offsetWidth), visible ? size : 0)
    assert.equal((await main.boundingBox()).width, before.width - (visible ? size + 10 : 0))
  }
}

const browser = await launch()
try {
  const url = 'http://127.0.0.1:1420/isolated'
  const { context, page, errors } = await isolated(browser, url)
  await page.route(url, (route) =>
    route.fulfill({
      status: 200,
      contentType: 'text/html;charset=utf-8',
      body: '<div id="app" style="height:100vh;display:flex"></div>',
    }),
  )
  await page.goto(url)
  for (const asset of output.filter((file) => file.fileName.endsWith('.css')))
    await page.addStyleTag({ content: asset.source })
  await page.addScriptTag({ type: 'module', content: output.find((file) => file.isEntry).code })
  const events = () => page.evaluate(() => window.harness.events)
  await page.locator('.main').waitFor()
  await checkAssistant(page, 1440)
  await page.locator('[data-view="files"]').click()
  const tree = (path) => page.locator('.tree-row[data-path="' + path + '"]')
  const sub = '/home/child'
  const nested = sub + '/same.js'
  const expand = () => tree(sub).locator('.tree-arrow').click()
  const menu = async (path, label) => {
    await tree(path).click({ button: 'right' })
    assert.equal(await page.locator('#fileContextMenu .ctx-name').textContent(), path)
    await page.getByRole('menuitem', { name: label, exact: true }).click()
  }
  await expand()
  await tree(nested).waitFor()
  assert.equal(await page.locator('.path-seg.current').textContent(), 'home')
  assert.equal(await page.locator('.file-row').count(), 2)
  await menu(nested, '下载')
  assert.deepEqual((await events()).at(-1), ['download', nested, 'one'])
  await menu(sub, '上传到此目录')
  assert.deepEqual((await events()).at(-1), ['upload', sub, 'one'])
  await tree('/home/same.js').click()
  const editor = page.locator('#fileSource')
  await editor.fill('editing')
  await expand()
  await tree(nested).waitFor()
  assert.equal(await editor.inputValue(), 'editing')
  await menu(nested, '重命名')
  await page.locator('dialog input').fill('renamed.js')
  await page.getByRole('button', { name: '重命名', exact: true }).click()
  assert.deepEqual((await events()).at(-1), ['sftp_mutate', nested, 'd'.repeat(64)])
  for (const width of [950, 1220, 1221, 1440]) await checkAssistant(page, width)
  for (const width of [760, 859, 860, 861, 950]) {
    await page.setViewportSize({ width, height: 800 })
    await settled(page)
    const columns = await page
      .locator('#deskWorkspace')
      .evaluate((node) => getComputedStyle(node).gridTemplateColumns.split(' '))
    // Desktop keeps one collapsed track so both ends of the transition have the same grid.
    if (width >= 950) assert.equal(columns.pop(), '0px')
    assert.equal(await page.locator('#aiPanel').evaluate((el) => el.offsetWidth), 0)
    assert.equal(columns.length, width > 860 ? 2 : 1)
    assert.ok(columns.every((size) => parseFloat(size) > 0))
    assert.equal(await page.locator('.sidebar').isVisible(), width > 860)
    assert.equal(await page.locator('#treeResizer').isVisible(), width > 860)
    assert.ok(
      await page
        .locator('.main')
        .evaluate((node) => node.clientWidth > innerWidth * (innerWidth > 860 ? 0.6 : 0.9)),
    )
  }
  const select = async (name, view) => {
    await page.getByRole('tab', { name, exact: true }).click()
    await settled(page)
    assert.equal(
      await page.locator('[data-view][aria-selected=true]').getAttribute('data-view'),
      view,
    )
  }
  await tree('/home/same.js').click()
  assert.equal(await editor.inputValue(), 'editing')
  await select('two', 'files')
  await tree('/home/same.js').click()
  assert.equal(await editor.inputValue(), 'second host')
  await menu('/home/same.js', '下载')
  assert.deepEqual((await events()).at(-1), ['download', '/home/same.js', 'two'])
  await tree('/home/same.js').click({ button: 'right' })
  await page.locator('#fileContextMenu').waitFor()
  await select('one', 'files')
  await page.locator('#fileContextMenu').waitFor({ state: 'hidden' })
  assert.equal(await editor.inputValue(), 'editing')
  await page.locator('[data-view="monitor"]').click()
  await page.locator('.dash-subtitle').filter({ hasText: 'one' }).waitFor()
  await select('two', 'monitor')
  await page.locator('.dash-subtitle').filter({ hasText: 'two' }).waitFor()
  assert.deepEqual((await events()).at(-1), ['monitor_read', 'two'])
  assert.deepEqual(errors, [])
  await page.evaluate(() => window.harness.close())
  await context.close()
  console.log(
    'Remote tree Edge checks passed, nested metadata, editing, widths 760/859/860/861/950',
  )
} finally {
  await browser.close()
}
