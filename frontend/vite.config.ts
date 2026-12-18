import { svelte } from '@sveltejs/vite-plugin-svelte'
import tailwindcss from '@tailwindcss/vite'
import path from 'path'
import { defineConfig } from 'vite'

// https://vite.dev/config/
export default defineConfig({
  plugins: [svelte(), tailwindcss()],
  resolve: {
    alias: {
      $lib: path.resolve(import.meta.dirname, './src/lib'),
    },
  },
  server: {
    host: "127.0.0.1", // O proxy de desenvolvimento acessa a mesa por loopback.
    port: 5173,
    proxy: {
      '/api': 'http://127.0.0.1:18080',
      '/ws': {
        target: 'ws://127.0.0.1:18080',
        ws: true,
      },
      '/media': 'http://127.0.0.1:18080',
    },
  },
})
