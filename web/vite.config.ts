import react from '@vitejs/plugin-react'
import { defineConfig } from 'vite'

export default defineConfig({
  // Relative addresses, so that the site works in any folder, such as on GitHub Pages.
  base: './',
  plugins: [react()],
})
