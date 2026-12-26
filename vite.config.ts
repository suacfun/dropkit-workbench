import { defineConfig } from 'vitest/config'
import react from '@vitejs/plugin-react'
import tailwind from '@tailwindcss/vite'

export default defineConfig({
  root: 'apps/desktop',
  plugins: [react(),tailwind()],
  clearScreen: false,
  server: {host:'127.0.0.1', port:1420, strictPort:true,watch:{ignored:['**/src-tauri/**']}},
  build: { target: 'es2022' },
  test: { environment: 'jsdom',include:['src/**/*.test.{ts,tsx}'] }
})
