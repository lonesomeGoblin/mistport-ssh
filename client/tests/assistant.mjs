import assert from 'node:assert/strict'

export async function testAssistant(page, url) {
  const button = (name, scope = page) => scope.getByRole('button', { name, exact: true })
  const open = async () => {
    await page.goto(url)
    await page
      .getByRole('main')
      .getByRole('button', { name: /^prod-web-01 / })
      .dblclick()
    await button('模型管理').waitFor()
  }
  await open()
  const panel = page.getByRole('complementary', { name: 'AI 助手' })
  const input = panel.getByRole('textbox', { name: '给 AI 助手发消息' })
  const session = button('切换 AI 会话')
  assert.match(await panel.innerText(), /prod-web-01 · deploy/)
  await input.fill('draft')
  await session.click()
  await page.getByRole('option', { name: 'Docker 容器反复重启' }).click()
  assert.match(await panel.innerText(), /api-server 容器每隔几分钟重启一次/)
  assert.equal(await input.inputValue(), '')
  await button('新增会话').click()
  assert.equal(await session.innerText(), '新会话 1')
  await session.click()
  assert.equal(await page.getByRole('option').first().innerText(), '新会话 1')
  await page.keyboard.press('Escape')
  const remove = button('删除会话')
  await remove.click()
  assert.equal(await session.innerText(), 'Nginx 502 排查')
  for (let i = 0; i < 3; i++) await remove.click()
  assert.equal(await remove.isDisabled(), true)
  assert.match(await panel.innerText(), /qwen2.5-coder/)
  await button('清除上下文').click()
  assert.match(await panel.innerText(), /未关联/)
  await button('关联当前终端').click()
  assert.match(await panel.innerText(), /prod-web-01 · deploy/)
  console.log('B13 conversation, context, deletion guard OK')

  await open()
  const pill = panel.getByRole('button', {
    name: /Ollama · qwen2.5-coder|DeepSeek · deepseek-chat/,
  })
  await pill.click()
  const list = page.getByRole('listbox', { name: '切换模型' })
  await list.waitFor()
  assert.equal(await list.getByRole('option').count(), 5)
  await list.getByRole('option', { name: /deepseek-chat/ }).click()
  assert.equal(await pill.innerText(), 'DeepSeek · deepseek-chat')
  assert.match(await panel.innerText(), /API · DeepSeek/)
  await session.click()
  await page.getByRole('option', { name: 'Docker 容器反复重启' }).click()
  assert.equal(await pill.innerText(), 'DeepSeek · deepseek-chat')
  await session.click()
  await page.getByRole('option', { name: 'Nginx 502 排查' }).click()
  await button('模型管理').click()
  const manager = page.getByRole('dialog', { name: '模型管理' })
  await manager.waitFor()
  await manager.getByRole('tab', { name: 'API 模型' }).click()
  assert.equal(await manager.getByRole('article').count(), 2)
  assert.match(
    await manager.getByRole('article').filter({ hasText: 'deepseek-chat' }).innerText(),
    /当前使用/,
  )
  await manager.getByRole('tab', { name: '本地模型' }).click()
  assert.equal(await manager.getByRole('article').count(), 3)
  await button(
    '切换使用',
    manager.getByRole('article').filter({ hasText: 'qwen2.5-coder' }),
  ).click()
  assert.equal(await pill.innerText(), 'Ollama · qwen2.5-coder')
  const focused = (target) => target.evaluate((el) => el === document.activeElement)
  const add = button('添加模型', manager)
  const form = page.getByRole('dialog', { name: '添加模型' })
  await add.press('Enter')
  assert.ok(await focused(form.getByLabel('模型名称')))
  await page.keyboard.press('Escape')
  await form.waitFor({ state: 'hidden' })
  assert.ok(await focused(add), 'Esc returns to the add button')

  const edit = button('编辑模型', manager.getByRole('article').filter({ hasText: 'qwen2.5-coder' }))
  await edit.click()
  const editing = page.getByRole('dialog', { name: '编辑模型' })
  assert.ok(await focused(editing.getByLabel('模型名称')))
  await button('取消', editing).click()
  await editing.waitFor({ state: 'hidden' })
  assert.ok(await focused(edit), 'cancel returns to the same model')

  await add.click()
  await form.getByLabel('模型名称').fill('  QWEN2.5-CODER ')
  await button('添加模型', form).click()
  assert.match(await form.getByRole('alert').innerText(), /同名/)
  await form.getByLabel('模型名称').fill('local-test')
  await button('添加模型', form).click()
  await form.waitFor({ state: 'hidden' })
  assert.ok(await focused(add), 'save returns to the add button')
  await button('关闭模型管理', manager).click()
  await pill.click()
  await list.getByRole('option', { name: /local-test/ }).waitFor()
  await button('管理模型…').click()
  await manager.waitFor()
  await page.keyboard.press('Escape')
  await manager.waitFor({ state: 'hidden' })
  await input.fill('仅预览')
  for (const [label, expected] of [
    ['发送', '未发送消息'],
    ['插入终端', '未插入命令'],
    ['执行', '未执行命令'],
  ]) {
    await button(label, panel).click()
    await page.getByText(expected, { exact: false }).waitFor()
  }
  assert.equal(await input.inputValue(), '仅预览')
  console.log('B14 selector, model manager and no-send safeguards OK')
}
