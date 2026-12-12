import { afterEach, describe, expect, it, vi } from 'vitest';
import { friendlyError } from './errors';
import { ApiError, toApiError, transport } from './transport';

describe('API errors', () => {
  it('keeps the server code and detail', () => {
    const e = toApiError(502, { error: 'The model x isn’t installed.', code: 'model_missing', model: 'x' }, 'fallback');
    expect(e).toBeInstanceOf(ApiError);
    expect(e.code).toBe('model_missing');
    expect(friendlyError(e)).toMatchObject({ kind: 'model-missing', command: 'ollama pull x' });
  });

  it('falls back to text or the status line', () => {
    expect(toApiError(500, 'plain text', 'x').message).toBe('plain text');
    expect(toApiError(500, '', 'Internal').message).toBe('Internal');
    expect(friendlyError(new TypeError('Failed to fetch')).kind).toBe('offline');
  });
});

describe('HTTP transport', () => {
  afterEach(() => vi.unstubAllGlobals());

  it('throws typed errors for non-2xx answers', async () => {
    vi.stubGlobal('fetch', vi.fn().mockResolvedValue(new Response(JSON.stringify({ error: 'no', code: 'not_found' }), { status: 404 })));
    await expect(transport.request('GET', '/books/x')).rejects.toMatchObject({ status: 404, code: 'not_found' });
  });

  it('streams NDJSON lines and reports cancellation', async () => {
    const body = new ReadableStream({
      start(c) {
        c.enqueue(new TextEncoder().encode('{"a":1}\n{"b"'));
        c.enqueue(new TextEncoder().encode(':2}\n'));
        c.close();
      },
    });
    vi.stubGlobal('fetch', vi.fn().mockResolvedValue(new Response(body)));
    const lines: string[] = [];
    const s = transport.stream('/books/x/write', {}, (l) => lines.push(l));
    expect(await s.done).toEqual({ cancelled: false });
    expect(lines).toEqual(['{"a":1}', '{"b":2}']);

    vi.stubGlobal(
      'fetch',
      vi.fn(
        (_: string, init: RequestInit) =>
          new Promise((_r, reject) => {
            init.signal!.addEventListener('abort', () => reject(new DOMException('aborted', 'AbortError')));
          }),
      ),
    );
    const c = transport.stream('/books/x/write', {}, () => {});
    c.cancel();
    expect(await c.done).toEqual({ cancelled: true });
  });
});
