import { defineConfig } from 'vitest/config'
import vue from '@vitejs/plugin-vue'
import UnoCSS from 'unocss/vite'

export default defineConfig(({ mode }) => ({
  plugins: [vue(), UnoCSS()],
  server: {
    host: '127.0.0.1',
    port: mode === 'fixture' ? 1421 : 1420,
    strictPort: true,
    fs: { strict: true },
  },
  build: {
    outDir: mode === 'fixture' ? 'dist-fixture' : 'dist',
    target: 'es2022',
    cssMinify: false,
    license: { fileName: 'THIRD-PARTY.txt' },
  },
  test: {
    environment: 'node',
    include: ['tests/**/*.test.ts', 'tests/**/*.spec.ts'],
    coverage: {
      provider: 'v8',
      reporter: ['text', 'html'],
      include: ['src/**/*.ts', 'src/**/*.vue'],
    },
  },
}))
