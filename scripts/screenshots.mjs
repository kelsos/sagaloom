// Take the README's screenshots of the sample books (scripts/demo-books.mjs)
// into docs/screenshots. Build the UI first (pnpm build).
//
//   pnpm screenshots                     starts its own server and stand-in
//                                        Ollama on an empty folder, then stops them
//   node scripts/screenshots.mjs <url>   uses a running server that already
//                                        holds the sample books

import { spawn, execFileSync } from 'node:child_process';
import { mkdirSync, mkdtempSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { chromium } from '@playwright/test';

const out = 'docs/screenshots';
const given = process.argv[2] ?? process.env.SAGALOOM_URL;
const started = [];
let data;

async function up(url) {
  for (let i = 0; i < 600; i++) {
    try {
      if ((await fetch(url)).ok) return;
    } catch {
      // not listening yet
    }
    await new Promise((r) => setTimeout(r, 500));
  }
  throw new Error(`${url} never answered`);
}

let base = given?.replace(/\/$/, '');
if (!base) {
  const port = process.env.SHOTS_PORT ?? '4530';
  const ollama = process.env.SHOTS_OLLAMA_PORT ?? '11690';
  data = mkdtempSync(join(tmpdir(), 'sagaloom-shots-'));
  const env = { ...process.env, PORT: port, OLLAMA_HOST: `127.0.0.1:${ollama}`, SAGALOOM_DATA: data, SAGALOOM_WEB_DIR: 'dist' };
  started.push(spawn('node', ['e2e/fake-ollama.mjs'], { env: { ...process.env, FAKE_OLLAMA_PORT: ollama }, stdio: 'ignore' }));
  // The first run compiles the server.
  started.push(spawn('cargo', ['run', '-q', '-p', 'sagaloom-server'], { env, stdio: ['ignore', 'ignore', 'inherit'] }));
  base = `http://127.0.0.1:${port}`;
  await up(`${base}/api/info`);
  execFileSync('node', ['scripts/demo-books.mjs', base], { stdio: 'inherit' });
  // A model name that reads as a real one in the top bar.
  await fetch(`${base}/api/settings`, {
    method: 'PUT',
    headers: { 'content-type': 'application/json' },
    body: JSON.stringify({ defaultModel: 'gemma4:e4b' }),
  });
}

try {
  mkdirSync(out, { recursive: true });
  const books = await (await fetch(`${base}/api/books`)).json();
  const list = Array.isArray(books) ? books : books.books;
  const novel = list.find((b) => b.title === 'The Garret Club')?.id;
  const picture = list.find((b) => b.title === 'Peter and the Garden Gate')?.id;
  if (!novel || !picture) throw new Error('No sample books here. Run scripts/demo-books.mjs first.');
  const outline = await (await fetch(`${base}/api/books/${novel}/outline`)).json();
  const garret = outline.chapters[1].id;

  const browser = await chromium.launch();
  const page = await browser.newPage({ viewport: { width: 1440, height: 900 }, deviceScaleFactor: 2 });
  const shot = async (name, path) => {
    await page.goto(`${base}/#${path}`);
    await page.waitForLoadState('networkidle');
    // Let fonts and any entrance transitions settle.
    await page.evaluate(() => document.fonts.ready);
    await page.waitForTimeout(600);
    await page.screenshot({ path: `${out}/${name}.png` });
    console.log(`${out}/${name}.png`);
  };
  await shot('library', '/');
  await shot('outline', `/book/${novel}/outline`);
  await shot('write', `/book/${novel}/write/${garret}`);
  await shot('bible', `/book/${novel}/bible`);
  await shot('pages', `/book/${picture}/pages`);
  await browser.close();
} finally {
  for (const p of started) p.kill('SIGTERM');
  if (data) rmSync(data, { recursive: true, force: true });
}
