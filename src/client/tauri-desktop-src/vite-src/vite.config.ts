import { defineConfig } from 'vite';
import vue from '@vitejs/plugin-vue';

export default defineConfig({
  plugins: [vue()],
  clearScreen: false,
  server: {
    port: 5173,
    strictPort: true,
    watch: {
      ignored: ['**/desktop-src/**', '**/rust-src/**'],
    },
  },
  build: {
    target: ['es2022', 'chrome105'],
    minify: 'esbuild',
    sourcemap: false,
  },
});
