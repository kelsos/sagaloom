// A chapter's paragraphs as its recap saw them. The server stores one hash
// per paragraph with each recap (`memory::fingerprint` in memory.rs); the
// editor compares the text against it to tell when a chapter was rewritten
// without growing, so its recap no longer describes it.

/** The paragraphs of a text, lower case, with spacing evened out. */
function paragraphs(text: string) {
  return text
    .split(/\n[^\S\n]*(?:\n[^\S\n]*)+/)
    .map((p) => p.split(/\s+/).filter(Boolean).join(' ').toLowerCase())
    .filter(Boolean);
}

/** 32-bit FNV-1a over the UTF-8 bytes, as eight hex digits. */
function fnv1a(text: string) {
  let h = 0x811c9dc5;
  for (const b of new TextEncoder().encode(text)) h = Math.imul(h ^ b, 0x01000193) >>> 0;
  return h.toString(16).padStart(8, '0');
}

/** One hash per paragraph, the same as the server's. */
export function fingerprint(text: string) {
  return paragraphs(text).map(fnv1a);
}

/**
 * How much of `text` has changed since `print` was taken: the share of its
 * words in paragraphs the print doesn't have, from 0 to 1. With no print
 * (a recap from before prints were kept) nothing can be told, so 0.
 */
export function changedShare(text: string, print: readonly string[] | undefined) {
  if (!print?.length) return 0;
  const seen = new Set(print);
  let all = 0;
  let changed = 0;
  for (const p of paragraphs(text)) {
    const n = p.split(' ').length;
    all += n;
    if (!seen.has(fnv1a(p))) changed += n;
  }
  return all ? changed / all : 0;
}

/** `changedShare` remembered per chapter, worked out again only when its text or print changes. */
export function changeCounter() {
  const cache = new Map<string, { text: string; print: readonly string[] | undefined; share: number }>();
  return (key: string, text: string, print: readonly string[] | undefined) => {
    const hit = cache.get(key);
    if (hit && hit.text === text && hit.print === print) return hit.share;
    const share = changedShare(text, print);
    cache.set(key, { text, print, share });
    return share;
  };
}
