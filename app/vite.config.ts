import { defineConfig } from 'vite';

export default defineConfig({
  clearScreen: false,
  build: { target: 'chrome120', chunkSizeWarningLimit: 1200 },
});
