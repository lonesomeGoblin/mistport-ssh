import assert from 'node:assert/strict'
import { settled } from './browser.mjs'

export async function testLayout(page, url) {
  const button = (name) => page.getByRole('button', { name, exact: typeof name === 'string' })
  const host = page.getByRole('main').getByRole('button', { name: /^prod-web-01 / })
  const panel = (name) => page.getByRole('complementary', { name })
  const widthOf = async (locator) => Math.round((await locator.boundingBox())?.width ?? 0)
  const start = async (width) => {
    await page.setViewportSize({ width, height: 844 })
    await page.goto(url)
    await host.waitFor()
    await settled(page)
  }
  for (const width of [370, 371, 650, 651, 740, 741, 860, 861, 949, 950, 1140, 1141, 1220, 1221]) {
    await start(width)
    const visible = async (locator, expected, description) =>
      assert.equal(await locator.isVisible(), expected, width + ' ' + description)
    await visible(panel('主机目录'), width > 740, 'group rail')
    await visible(page.getByRole('combobox', { name: '选择分组' }), width <= 740, 'group picker')
    await visible(
      page.getByRole('main').getByText('认证方式', { exact: true }),
      width > 740,
      'authentication',
    )
    await visible(page.getByText('上次连接', { exact: true }), width > 370, 'usage')
    assert.equal(
      await page.locator('.frame').evaluate((el) => el.getBoundingClientRect().left),
      width > 860 ? 16 : 0,
    )
    await host.click()
    await settled(page)
    const details = panel('连接详情')
    assert.equal(
      await details.evaluate((el) => getComputedStyle(el).position === 'absolute'),
      width < 950,
    )
    await visible(page.locator('#dirRows .conn-row-ic').first(), width > 1140, 'compact list')
    await button('连接并打开终端').click()
    await page.getByRole('log').waitFor()
    await settled(page)
    await visible(panel('远程文件树'), width > 860, 'file tree')
    await visible(panel('AI 助手'), width >= 950, 'assistant')
    await visible(
      page.getByRole('separator', { name: /调整中间/ }),
      width > 1220,
      'assistant handle',
    )
    if (width >= 950 && width <= 1220) assert.equal(await widthOf(panel('AI 助手')), 270)
    if (width <= 860) {
      await page.getByRole('tab', { name: '文件' }).click()
      await page.getByRole('tabpanel', { name: '文件' }).waitFor()
    }
    await page.setViewportSize({ width: width >= 950 ? 949 : 1221, height: 844 })
    await settled(page)
    await visible(panel('AI 助手'), width >= 950, 'preserved assistant choice after resize')
    console.log('B16', width, 'OK')
  }
  await start(1440)
  const theme = button('主题')
  const drawer = panel('设置')
  await theme.click()
  await settled(page)
  assert.ok(await drawer.evaluate((el) => el.contains(document.activeElement)))
  for (let i = 0; i < 20; i++) {
    await page.keyboard.press('Tab')
    assert.ok(await drawer.evaluate((el) => el.contains(document.activeElement)))
  }
  await page.keyboard.press('Escape')
  await settled(page)
  assert.ok(await theme.evaluate((el) => el === document.activeElement))
  await theme.click()
  await settled(page)
  await page.mouse.click(40, 120)
  await settled(page)
  assert.equal(await drawer.isVisible(), false)
  await host.dblclick()
  const tree = panel('远程文件树')
  await tree.getByRole('button', { name: 'server.js', exact: true }).click({ button: 'right' })
  await page.getByRole('menuitem', { name: '重命名' }).click()
  const rename = page.getByRole('dialog', { name: '重命名' }).getByRole('textbox')
  await rename.fill('unfinished.js')
  await page.keyboard.press('Control+k')
  assert.equal(await rename.inputValue(), 'unfinished.js')
  assert.ok(await rename.evaluate((el) => document.activeElement === el))
  await page.keyboard.press('Escape')
  await rename.waitFor({ state: 'hidden' })
  const manager = button('模型管理')
  await manager.click()
  const dialog = page.getByRole('dialog')
  await dialog.waitFor()
  await page.keyboard.press('Tab')
  assert.ok(await dialog.evaluate((el) => el.contains(document.activeElement)))
  await page.keyboard.press('Escape')
  await dialog.waitFor({ state: 'hidden' })
  assert.ok(await manager.evaluate((el) => el === document.activeElement))
  const model = button(/qwen2.5-coder/)
  await model.click()
  const menu = page.getByRole('listbox', { name: '切换模型' })
  await menu.waitFor()
  const bounds = await menu.boundingBox()
  assert.ok(
    bounds &&
      bounds.x >= 0 &&
      bounds.y >= 0 &&
      bounds.x + bounds.width <= 1440 &&
      bounds.y + bounds.height <= 844,
  )
  await page.keyboard.press('Escape')
  await menu.waitFor({ state: 'hidden' })
  assert.ok(await model.evaluate((el) => el === document.activeElement))
  assert.equal(await button('断开连接').count(), 1)
  assert.equal(await button('打开 SFTP').count(), 0)
  console.log('B17 focus, dismissal and viewport checks OK')
}
