/// <reference types="vitest/config" />
import { defineConfig } from 'vite';
import vue from '@vitejs/plugin-vue';
import tailwindcss from '@tailwindcss/vite';
import type { Plugin } from 'vite';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';

// The bundled fonts' CSS lists a .woff file after each .woff2, for browsers
// that can't read woff2. Every browser and desktop webview Sagaloom runs in
// can, so the fallback is dropped and its files (1.4 MB) aren't shipped.
const woff2Only: Plugin = {
  name: 'sagaloom:woff2-only',
  enforce: 'pre',
  transform(code, id) {
    if (!/[\\/]@fontsource(-variable)?[\\/].*\.css$/.test(id)) return null;
    return code.replace(/,\s*url\([^)]*\.woff\)\s*format\(['"]woff['"]\)/g, '');
  },
};

// `virtual:icons`: for each name in src/components/icons.json, the inner
// markup of its Phosphor icon in the regular and duotone weights. Phosphor's
// Vue components carry all six weights each; this ships only the two used.
const iconsFile = join(import.meta.dirname, 'src/components/icons.json');
const phosphor = join(import.meta.dirname, 'node_modules/@phosphor-icons/core/assets');
const icons: Plugin = {
  name: 'sagaloom:icons',
  resolveId: (id) => (id === 'virtual:icons' ? '\0virtual:icons' : undefined),
  load(id) {
    if (id !== '\0virtual:icons') return null;
    this.addWatchFile(iconsFile);
    const names: Record<string, string> = JSON.parse(readFileSync(iconsFile, 'utf8'));
    const inner = (file: string) => readFileSync(join(phosphor, file), 'utf8').replace(/^<svg[^>]*>|<\/svg>\s*$/g, '');
    const paths = Object.fromEntries(
      Object.entries(names).map(([name, icon]) => [name, [inner(`regular/${icon}.svg`), inner(`duotone/${icon}-duotone.svg`)]]),
    );
    return `export default ${JSON.stringify(paths)};`;
  },
};

// In dev the UI runs on Vite and proxies /api to the Rust server
// (`pnpm serve`). Under Tauri the API is called over IPC instead.
const api = process.env.SAGALOOM_API ?? 'http://127.0.0.1:4321';

export default defineConfig({
  plugins: [woff2Only, icons, vue(), tailwindcss()],
  clearScreen: false,
  server: {
    port: 5173,
    strictPort: true,
    // Host kept as the page's, so the server sees the request come from its own page.
    proxy: { '/api': { target: api } },
  },
  build: { target: 'es2022', outDir: 'dist', emptyOutDir: true },
  test: { environment: 'jsdom', include: ['src/**/*.test.ts'] },
});
