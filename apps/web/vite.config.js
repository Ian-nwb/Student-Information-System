import tailwindcss from '@tailwindcss/vite'
import { defineConfig } from 'vite'
import solid from 'vite-plugin-solid'

export default defineConfig({
  plugins: [solid(), tailwindcss()],
  // `vite preview` reuses this proxy.
  server: { proxy: { '/api': 'http://127.0.0.1:8080' } },
})
