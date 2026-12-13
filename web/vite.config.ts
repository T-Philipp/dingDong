/// <reference types="vitest/config" />
import { defineConfig } from 'vite'

// Tests laufen in fester Zeitzone, damit Sommer-/Winterzeit reproduzierbar ist.
process.env.TZ = 'Europe/Berlin'

export default defineConfig({
  build: {
    target: 'es2022',
    assetsInlineLimit: 0,
    rollupOptions: {
      // Zwei Seiten: Countdown (index) und Zeiten-Baukasten
      input: ['index.html', 'baukasten/index.html']
    }
  },
  test: {
    environment: 'node',
    include: ['src/**/*.test.ts']
  }
})
