// How the UI reaches the Rust core. In a browser that's HTTP to the
// self-hosted server; inside the Tauri app it's one IPC command that replays
// the same request through the same router, with no port open.

export class ApiError extends Error {
  constructor(
    message: string,
    readonly status: number,
    /** Stable error code from the server (`model_missing`, `unreachable`…). */
    readonly code = '',
    readonly detail: Record<string, unknown> = {},
  ) {
    super(message);
  }
}

/** An error body (`{error, code, ...}`) as an ApiError. */
export function toApiError(status: number, body: unknown, fallback: string): ApiError {
  if (body && typeof body === 'object' && 'error' in body) {
    const { error, code, ...detail } = body as { error: string; code?: string };
    return new ApiError(error, status, code, detail);
  }
  return new ApiError(typeof body === 'string' && body ? body : fallback, status);
}

function parse(text: string): unknown {
  try {
    return JSON.parse(text);
  } catch {
    return text;
  }
}

interface StreamHandle {
  /** Settles when the stream ends; `cancelled` if `cancel()` stopped it. */
  done: Promise<{ cancelled: boolean }>;
  cancel: () => void;
}

/** A response body with the `ETag` it came with: a saved file's new version. */
export interface Versioned<T> {
  body: T;
  version: string;
}

interface Transport {
  request<T>(method: string, path: string, body?: unknown): Promise<T>;
  /** A save based on version `base` (sent as `If-Match`); returns the new version. */
  save<T>(method: string, path: string, body: unknown, base?: string): Promise<Versioned<T>>;
  /** NDJSON stream, delivered one complete line at a time. */
  stream(path: string, body: unknown, onLine: (line: string) => void): StreamHandle;
  /** Save a GET response to a file. Returns false if the user cancelled. */
  download(path: string): Promise<boolean>;
  /** Pick a local file and POST its bytes. Returns null if cancelled. */
  upload<T>(path: string, extensions: string[]): Promise<T | null>;
}

/** Split text chunks into lines, keeping a partial line across chunks. */
export function lineSplitter(onLine: (line: string) => void) {
  let buf = '';
  return {
    push(chunk: string) {
      buf += chunk;
      const lines = buf.split('\n');
      buf = lines.pop() ?? '';
      for (const l of lines) if (l.trim()) onLine(l.trim());
    },
    end() {
      if (buf.trim()) onLine(buf.trim());
      buf = '';
    },
  };
}

/** fetch() against the API, throwing an ApiError on any non-2xx answer. */
async function apiFetch(path: string, init?: RequestInit): Promise<Response> {
  const r = await fetch('/api' + path, init);
  if (!r.ok) throw toApiError(r.status, parse(await r.text()), r.statusText);
  return r;
}

/** Whether the page is going away: saves sent now must outlive it. */
let leaving = false;
/** The page is being hidden for good (or for the back-forward cache), or is back. */
export const leavingPage = (on: boolean) => (leaving = on);

const json = (body: unknown, base?: string): RequestInit => {
  const text = JSON.stringify(body);
  return {
    headers: { 'Content-Type': 'application/json', ...(base ? { 'If-Match': `"${base}"` } : {}) },
    body: text,
    // A request the closing page started is cancelled unless it's kept
    // alive, and browsers keep alive at most 64 KB at a time.
    ...(leaving && text.length < 60_000 ? { keepalive: true } : {}),
  };
};

/** An `ETag` header's version, without quotes or a weak `W/` prefix. */
const unquote = (etag: string | null | undefined) => (etag ?? '').replace(/^W\//, '').replaceAll('"', '');

const httpTransport: Transport = {
  async request(method, path, body) {
    const text = await (await apiFetch(path, { method, ...(body === undefined ? {} : json(body)) })).text();
    return (text ? JSON.parse(text) : null) as never;
  },

  async save(method, path, body, base) {
    const r = await apiFetch(path, { method, ...json(body, base) });
    const text = await r.text();
    return { body: (text ? JSON.parse(text) : null) as never, version: unquote(r.headers.get('etag')) };
  },

  stream(path, body, onLine) {
    const ctl = new AbortController();
    const done = (async () => {
      try {
        const r = await apiFetch(path, { method: 'POST', ...json(body), signal: ctl.signal });
        const reader = r.body!.getReader();
        const dec = new TextDecoder();
        const split = lineSplitter(onLine);
        for (;;) {
          const chunk = await reader.read();
          if (chunk.done) break;
          split.push(dec.decode(chunk.value, { stream: true }));
        }
        split.end();
        return { cancelled: false };
      } catch (e) {
        if ((e as Error)?.name === 'AbortError') return { cancelled: true };
        throw e;
      }
    })();
    return { done, cancel: () => ctl.abort() };
  },

  async download(path) {
    const r = await apiFetch(path);
    const blob = await r.blob();
    const a = document.createElement('a');
    a.href = URL.createObjectURL(blob);
    a.download = /filename="([^"]+)"/.exec(r.headers.get('content-disposition') ?? '')?.[1] ?? 'export';
    a.click();
    setTimeout(() => URL.revokeObjectURL(a.href), 10_000);
    return true;
  },

  upload(path, extensions) {
    return new Promise((resolve, reject) => {
      const input = document.createElement('input');
      input.type = 'file';
      input.accept = extensions.map((e) => '.' + e).join(',');
      input.onchange = () => {
        const file = input.files?.[0];
        if (!file) return resolve(null);
        // The server goes by the file name when the browser doesn't know the type.
        const named = `${path}${path.includes('?') ? '&' : '?'}name=${encodeURIComponent(file.name)}`;
        apiFetch(named, { method: 'POST', headers: { 'Content-Type': file.type || 'application/octet-stream' }, body: file })
          .then((r) => r.json())
          .then(resolve, reject);
      };
      input.addEventListener('cancel', () => resolve(null));
      input.click();
    });
  },
};

interface IpcCall {
  id?: number;
  method: string;
  path: string;
  body?: unknown;
  ifMatch?: string;
  pick?: string[];
  save?: boolean;
  stream?: boolean;
}

interface IpcResponse {
  status: number;
  /** Already parsed: the JSON body crosses IPC as JSON, not as a string. */
  body: unknown;
  cancelled: boolean;
  etag?: string | null;
  /** How many lines went to the channel; they can arrive after the response. */
  lines?: number;
}

/** Inside Tauri: every request is one `api_call` IPC command. */
function tauriTransport(): Transport {
  const core = import('@tauri-apps/api/core');
  let nextId = 1;

  async function call(c: IpcCall, onLine?: (line: string) => void): Promise<IpcResponse> {
    const { invoke, Channel } = await core;
    const channel = new Channel<string>();
    // The last lines of a stream (a job's result, often large) can come after
    // the call's own answer, so the call waits until it has them all.
    let received = 0;
    let wanted = Infinity;
    let allIn = () => {};
    const arrived = new Promise<void>((resolve) => (allIn = resolve));
    channel.onmessage = (line) => {
      onLine?.(line);
      if (++received >= wanted) allIn();
    };
    const res = await invoke<IpcResponse>('api_call', { call: { ...c, path: '/api' + c.path }, onLine: channel });
    wanted = res.lines ?? 0;
    if (received >= wanted) allIn();
    await arrived;
    if (res.status >= 400) throw toApiError(res.status, res.body, `HTTP ${res.status}`);
    return res;
  }

  return {
    async request(method, path, body) {
      return (await call({ method, path, body })).body as never;
    },

    async save(method, path, body, base) {
      const res = await call({ method, path, body, ifMatch: base ? `"${base}"` : undefined });
      return { body: res.body as never, version: unquote(res.etag) };
    },

    stream(path, body, onLine) {
      const id = nextId++;
      const done = call({ id, method: 'POST', path, body, stream: true }, onLine).then((r) => ({ cancelled: r.cancelled }));
      return { done, cancel: () => void core.then(({ invoke }) => invoke('api_cancel', { id })) };
    },

    async download(path) {
      return !(await call({ method: 'GET', path, save: true })).cancelled;
    },

    async upload(path, extensions) {
      const res = await call({ method: 'POST', path, pick: extensions });
      return res.cancelled ? null : (res.body as never);
    },
  };
}

/** Running as the desktop app (Tauri), not in a browser. */
export const isTauri = typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;

/** A desktop-only command. */
export async function desktop<T>(command: string, args?: Record<string, unknown>) {
  const { invoke } = await import('@tauri-apps/api/core');
  return invoke<T>(command, args);
}
export const transport: Transport = isTauri ? tauriTransport() : httpTransport;

/**
 * A URL `<img>` or `@font-face` can load an API path from. The desktop app
 * has no HTTP server, so there it's the app's `sagaloom://` scheme (spelled
 * `http://sagaloom.localhost` on Windows), which serves book assets only.
 */
export function mediaUrl(path: string) {
  if (!isTauri) return '/api' + path;
  return (navigator.userAgent.includes('Windows') ? 'http://sagaloom.localhost' : 'sagaloom://localhost') + '/api' + path;
}
