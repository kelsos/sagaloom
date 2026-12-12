// API failures, told so the writer knows what to do next. The server sends a
// stable `code`; only plain network failures are recognised by shape.
import { ApiError } from './transport';

interface Friendly {
  kind: 'model-missing' | 'offline' | 'unreachable' | 'generic';
  message: string;
  /** A shell command that fixes it, shown as code. */
  command?: string;
}

export function friendlyError(err: unknown): Friendly {
  if (err instanceof ApiError) {
    if (err.code === 'model_missing') {
      const model = typeof err.detail.model === 'string' ? err.detail.model : '';
      return {
        kind: 'model-missing',
        message: `Couldn't use ${model}: Ollama doesn't have it. Choose another model in the top bar, or pull this one:`,
        command: `ollama pull ${model}`,
      };
    }
    if (err.code === 'unreachable') return { kind: 'unreachable', message: err.message };
    return { kind: 'generic', message: err.message };
  }
  // fetch() rejects with a TypeError when the server can't be reached at all.
  if (err instanceof TypeError) return { kind: 'offline', message: "Can't reach the Sagaloom server. Is it still running?" };
  const message = err instanceof Error ? err.message : typeof err === 'string' ? err : '';
  return { kind: 'generic', message: message || 'Something went wrong.' };
}

export const errorText = (err: unknown) => {
  const f = friendlyError(err);
  return f.command ? `${f.message} ${f.command}` : f.message;
};

/**
 * What went wrong, and what to do: "Couldn't write that: The model isn't
 * installed. Try again." `next` replaces the closing "Try again."
 */
export const couldNot = (what: string, err: unknown, next = 'Try again.') => {
  const why = errorText(err)
    .trim()
    .replace(/[.!?]?$/, '.');
  return `Couldn't ${what}: ${why} ${next}`;
};
