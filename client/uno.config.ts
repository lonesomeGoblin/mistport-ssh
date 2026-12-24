import { defineConfig } from 'unocss'

// Avoid preflights and generic utility names that collide with MP-1 component classes.
export default defineConfig({
  presets: [],
  rules: [
    ['mp-contents', { display: 'contents' }],
    ['mp-ellipsis', { overflow: 'hidden', 'text-overflow': 'ellipsis', 'white-space': 'nowrap' }],
  ],
})
