import { expect, it } from 'vitest'
import { restorePreferences } from '../src/features/appearance/themes'

it('keeps immutable preset identity and restores only valid presentation values', () => {
  const result = restorePreferences({
    active: 2,
    background: 'https://example.org/some-file',
    themes: [
      {
        id: 'dusk',
        scene: 'other',
        name: 'altered',
        blur: 0,
        panelOpacity: 0.9,
        panelAlpha: 0.2,
        accent: '#ff66bb',
      },
      { id: 'aurora', blur: 41, panelOpacity: -1, panelAlpha: 'string', accent: 'url(file://)' },
    ],
  })
  expect(result.background).toBe('')
  expect(result.active).toBe(2)
  expect(result.themes[2]).toMatchObject({
    scene: 'dusk',
    name: '暮光紫',
    blur: 0,
    panelOpacity: 0.9,
    panelAlpha: 0.2,
    accent: '#FF66BB',
  })
  expect(result.themes[0]).toMatchObject({
    blur: 24,
    panelOpacity: 0.3,
    panelAlpha: 0.06,
    accent: '#5B8CFF',
  })
})
it('keeps each session isolated from invalid data', () => {
  for (const input of [
    undefined,
    null,
    {},
    { active: 4 },
    { active: -1 },
    { active: 0.5 },
    { themes: [null, 'invalid', { id: 'unknown' }] },
  ]) {
    const result = restorePreferences(input)
    expect(result.active).toBe(0)
    expect(result.themes).toHaveLength(4)
    expect(result.themes[0]?.name).toBe('冷夜极光')
    result.themes[0]!.name = 'changed'
  }
})
