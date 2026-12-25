import assert from 'node:assert/strict'
import { createHash } from 'node:crypto'
import { readFile, readdir } from 'node:fs/promises'
import { isolated, launch, serve } from './browser.mjs'

const licenses = await readFile(new URL('../dist/THIRD-PARTY.txt', import.meta.url), 'utf8')
const supplement = await readFile(
  new URL('../dist/THIRD-PARTY-css-render.txt', import.meta.url),
  'utf8',
)
// Reviewed against the upstream license and npm gitHead for all three packages.
assert.equal(
  createHash('sha256').update(supplement).digest('hex'),
  'f5e8d945eaef52cb828f273eed92823b1ab0f6eca20c012f67f2dc097f7fb5c7',
)
const entries = licenses.split(/^## /m).slice(1)
assert.ok(entries.length, 'Missing bundled dependency list')
for (const entry of entries) {
  const [name, ...body] = entry.trim().split('\n')
  if (!body.join('').trim()) {
    assert.ok(supplement.split('\n').includes(name), 'Missing license text for ' + name)
  }
}

const assets = new URL('../dist/assets/', import.meta.url)
const scripts = (await readdir(assets)).filter((name) => name.endsWith('.js'))
assert.ok(scripts.length)
for (const name of scripts) {
  assert.doesNotMatch(name, /fixture/i)
  const code = await readFile(new URL(name, assets), 'utf8')
  assert.doesNotMatch(
    code,
    /prod-web-01|prod-db-01|staging-api|10\.0\.12\.8|qwen2\.5-coder|id_ed25519|node server\.js|\/var\/www\/app|Intel Xeon Silver|Last login:/,
  )
}
const browser = await launch()
const site = await serve('production')
try {
  const { page, context, errors } = await isolated(browser, site.url)
  await page.goto(site.url)
  await page.getByText('未连接', { exact: true }).waitFor()
  // The directory can contain both direct and forwarded sessions.
  await page.getByText('开发版 · SSH', { exact: true }).waitFor()
  assert.equal(
    await page
      .locator('.statusbar')
      .getByText(/直连|单跳/)
      .count(),
    0,
  )
  await page.getByText('0 个终端', { exact: true }).waitFor()
  assert.equal(await page.getByRole('main').getByRole('button', { name: /收藏/ }).count(), 0)
  await page.getByRole('button', { name: '＋ 新建连接' }).click()
  const dialog = page.getByRole('dialog')
  await dialog.getByLabel('连接名称').fill('unavailable')
  await dialog.getByLabel('主机地址').fill('example.invalid')
  await dialog.getByLabel('用户名').fill('tester')
  assert.ok(
    await dialog.locator('input[type=password]').evaluate((el) => el.readOnly || el.disabled),
  )
  const positions = await dialog
    .getByRole('tablist', { name: '认证方式' })
    .getByRole('tab')
    .evaluateAll((items) => items.map((item) => item.getBoundingClientRect().top))
  assert.equal(positions.length, 4)
  assert.equal(new Set(positions).size, 1, '四种认证方式应排在同一行')
  for (const name of ['私钥', '证书']) {
    await dialog.getByRole('tab', { name, exact: true }).click()
    await dialog.getByText(/登录时通过系统窗口选择/).waitFor()
    assert.equal(
      await dialog.locator('input[type=file],input[type=password],#connCert,#connKey').count(),
      0,
    )
    if (name === '证书') await dialog.getByText(/匹配的用户证书/).waitFor()
  }
  await dialog.getByRole('tab', { name: '密码', exact: true }).click()
  await dialog.getByRole('button', { name: '保存并核验指纹' }).click()
  await page.getByText('主机库不可用，配置未保存').waitFor()
  assert.equal(await dialog.getByLabel('连接名称').inputValue(), 'unavailable')
  assert.equal(await page.getByRole('log').count(), 0)
  await page.reload()
  await page.getByText('0 个终端', { exact: true }).waitFor()
  assert.deepEqual(errors, [])
  console.log('Production startup, failed save, restart, sample and network isolation OK')
  await context.close()
} finally {
  await browser.close()
  await site.close()
}
