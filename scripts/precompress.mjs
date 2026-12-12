// Writes a .br and a .gz copy beside each text file of the built UI, for the
// self-hosted server to send to browsers that accept them. Done once at
// build time, at the highest levels, rather than per request. Only the
// Docker image runs it: the desktop app reads its files from disk.
//   node scripts/precompress.mjs dist
import { readFileSync, readdirSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { brotliCompressSync, constants, gzipSync } from 'node:zlib';

const dir = process.argv[2];
if (!dir) {
  console.error('Usage: node scripts/precompress.mjs <dir>');
  process.exit(1);
}

const text = /\.(html|js|css|svg|json|txt|webmanifest)$/;
let before = 0;
let after = 0;
for (const entry of readdirSync(dir, { recursive: true, withFileTypes: true })) {
  if (!entry.isFile() || !text.test(entry.name)) continue;
  const file = join(entry.parentPath, entry.name);
  const data = readFileSync(file);
  // Below a packet or so, compressing saves nothing on the wire.
  if (data.length < 1024) continue;
  const br = brotliCompressSync(data, {
    params: { [constants.BROTLI_PARAM_QUALITY]: 11, [constants.BROTLI_PARAM_SIZE_HINT]: data.length },
  });
  const gz = gzipSync(data, { level: 9 });
  if (br.length < data.length) writeFileSync(`${file}.br`, br);
  if (gz.length < data.length) writeFileSync(`${file}.gz`, gz);
  before += data.length;
  after += Math.min(br.length, data.length);
}
console.log(`precompressed: ${Math.round(before / 1024)} KB of text, ${Math.round(after / 1024)} KB as brotli`);
