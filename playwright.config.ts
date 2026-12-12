import { defineConfig, devices } from '@playwright/test';

// End-to-end tests run the real Rust server (serving the built UI) against a
// stand-in Ollama, with a throwaway data folder. Build the UI first:
// `pnpm e2e` does both. E2E_PORT and FAKE_OLLAMA_PORT move the two servers,
// so a second checkout can run its tests at the same time.
const FAKE_OLLAMA = Number(process.env.FAKE_OLLAMA_PORT ?? 11555);
const PORT = Number(process.env.E2E_PORT ?? 4399);

export default defineConfig({
  testDir: 'e2e',
  // One server and one stand-in model are shared, so run tests one at a time.
  workers: 1,
  fullyParallel: false,
  forbidOnly: !!process.env.CI,
  retries: process.env.CI ? 1 : 0,
  reporter: process.env.CI ? [['github'], ['html', { open: 'never' }]] : 'list',
  timeout: 30_000,
  use: {
    baseURL: `http://127.0.0.1:${PORT}`,
    trace: 'retain-on-failure',
    // Dialogs fade and rise in; tests that measure layout would catch them
    // mid-way. settings.spec.ts checks the motion itself.
    reducedMotion: 'reduce',
  },
  projects: [{ name: 'chromium', use: { ...devices['Desktop Chrome'], viewport: { width: 1440, height: 900 } } }],
  webServer: [
    {
      command: 'node e2e/fake-ollama.mjs',
      port: FAKE_OLLAMA,
      env: { FAKE_OLLAMA_PORT: String(FAKE_OLLAMA) },
      reuseExistingServer: !process.env.CI,
    },
    {
      command: 'node e2e/serve.mjs',
      url: `http://127.0.0.1:${PORT}/api/info`,
      env: { PORT: String(PORT), OLLAMA_HOST: `127.0.0.1:${FAKE_OLLAMA}`, SAGALOOM_DATA: 'e2e/.data', SAGALOOM_WEB_DIR: 'dist' },
      // The first run compiles the server.
      timeout: 300_000,
      reuseExistingServer: !process.env.CI,
    },
  ],
});
