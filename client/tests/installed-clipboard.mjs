import assert from 'node:assert/strict'
import { chromium } from 'playwright-core'

// The PowerShell launcher first verifies WebView ownership and seeds the
// disposable Windows clipboard. Never paste on a developer's workstation.
const env = process.env
if (
  process.platform !== 'win32' ||
  env.GITHUB_ACTIONS !== 'true' ||
  env.MISTPORT_PACKAGE_RUNNER !== 'github-hosted' ||
  env.MISTPORT_VAULT_RUNNER !== 'github-hosted' ||
  env.GITHUB_REPOSITORY !== 'lonesomeGoblin/mistport-ssh' ||
  env.GITHUB_EVENT_NAME !== 'push' ||
  env.GITHUB_REF !== 'refs/heads/develop' ||
  env.GITHUB_ACTOR !== 'lonesomeGoblin' ||
  env.GITHUB_TRIGGERING_ACTOR !== 'lonesomeGoblin'
)
  throw new Error('Expected a disposable Windows runner on an owner push')

async function exercise(page) {
  page.setDefaultTimeout(5000)
  await page.bringToFront()
  const rows = page.locator('.xterm-rows:visible')
  const paste = async () => {
    await page.locator('.xterm-screen:visible').click()
    await page.waitForFunction(() =>
      document.activeElement?.classList.contains('xterm-helper-textarea'),
    )
    await page.keyboard.press('Control+v')
  }
  const copyOutput = async () => {
    const copied = page.getByText('已复制终端内容', { exact: true })
    await copied.waitFor({ state: 'hidden' })
    await page.locator('#termMoreBtn').click()
    await page.getByRole('menuitem', { name: '复制终端内容', exact: true }).click()
    await copied.waitFor()
  }

  await paste()
  await rows.getByText('剪贴板验证', { exact: false }).first().waitFor()
  // The peer enabled bracketed paste before returning the single line.
  await copyOutput()
  await paste()
  await rows.getByText('第二行', { exact: false }).first().waitFor()
  await copyOutput()
  await paste()
  await page.getByText('已阻止粘贴多行文本或控制字符', { exact: true }).waitFor()
  // Confirm rejection did not leak bytes or leave input stuck.
  await page.keyboard.press('z')
  await rows.getByText('验证完成', { exact: false }).first().waitFor()
}

const port = Number(process.argv[2])
assert(Number.isInteger(port) && port > 0 && port <= 65535)
const browser = await chromium.connectOverCDP('http://127.0.0.1:' + port, { timeout: 5000 })
try {
  const pages = browser.contexts().flatMap((context) => context.pages())
  assert.equal(pages.length, 1)
  assert(/^https?:\/\/tauri\.localhost\/$/.test(pages[0].url()))
  await exercise(pages[0])
} finally {
  await browser.close()
}
