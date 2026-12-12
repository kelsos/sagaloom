// What to look at before exporting, for the format chosen. Each item says
// what's wrong and what it costs in that format, with where to fix it.

export type ExportFormat = 'epub' | 'docx' | 'zip';

export interface PreflightBook {
  title: string;
  author: string;
  wordTarget: number;
  /** Singular and plural name of a chapter ("chapter", "spread"). */
  unit: [string, string];
  chapters: { id: string; title: string; words: number; notes: number; drifted: boolean }[];
}

export interface Check {
  id: string;
  /** `stop`: there'd be nothing to export; `look`: worth a look, but it exports; `ok`: fine. */
  level: 'stop' | 'look' | 'ok';
  text: string;
  /** Where to fix it: a view (and a chapter, and the writing panel's tab), or the title page fields here. */
  fix?: { label: string; view: 'write' | 'outline' | 'here'; chapter?: string; tab?: 'notes' };
}

const plural = (n: number, [one, many]: [string, string]) => `${n} ${n === 1 ? one : many}`;

export function preflight(b: PreflightBook, format: ExportFormat): Check[] {
  // The folder is the whole book, as it is: nothing to check.
  if (format === 'zip') return [{ id: 'whole', level: 'ok', text: 'Everything is included, written or not.' }];

  const out: Check[] = [];
  const written = b.chapters.filter((c) => c.words > 0);
  const empty = b.chapters.filter((c) => c.words === 0);

  if (!b.title.trim())
    out.push({ id: 'title', level: 'look', text: 'No title: it comes out as “Untitled”.', fix: { label: 'Add one', view: 'here' } });
  if (!b.author.trim())
    out.push({
      id: 'author',
      level: 'look',
      text:
        format === 'docx'
          ? 'No author: the title page says “Your name” and the header has no surname.'
          : 'No author: e-readers will list the book without one.',
      fix: { label: 'Add your name', view: 'here' },
    });

  if (!written.length)
    out.push({
      id: 'nothing',
      level: 'stop',
      text: `Nothing is written yet, so there is nothing to export.`,
      fix: { label: 'Write', view: 'write' },
    });
  else if (empty.length)
    out.push({
      id: 'unwritten',
      level: 'look',
      text: `${plural(empty.length, b.unit)} with no text ${empty.length === 1 ? 'is' : 'are'} left out${empty.length <= 3 ? `: ${empty.map((c) => c.title || 'Untitled').join(', ')}` : ''}.`,
      fix: { label: 'Write it', view: 'write', chapter: empty[0]!.id },
    });

  const notes = written.reduce((n, c) => n + c.notes, 0);
  if (notes)
    out.push({
      id: 'notes',
      level: 'look',
      text: `${notes} margin note${notes === 1 ? ' is' : 's are'} still open. They aren't exported, but may mark unfinished work.`,
      // Margin notes are in the writing panel, beside the chapter they're on.
      fix: { label: 'See them', view: 'write', chapter: written.find((c) => c.notes)!.id, tab: 'notes' },
    });

  const drifted = written.filter((c) => c.drifted);
  if (drifted.length)
    out.push({
      id: 'drifted',
      level: 'look',
      text: `${plural(drifted.length, b.unit)} ha${drifted.length === 1 ? 's' : 've'} outgrown ${drifted.length === 1 ? 'its' : 'their'} summary, so the outline may not match the book.`,
      fix: { label: 'Open the outline', view: 'outline' },
    });

  const words = written.reduce((n, c) => n + c.words, 0);
  if (b.wordTarget > 0 && written.length && words < b.wordTarget * 0.8)
    out.push({
      id: 'short',
      level: 'look',
      text: `${words < b.wordTarget / 100 ? 'Under 1%' : `${Math.round((words / b.wordTarget) * 100)}%`} of the ${b.wordTarget.toLocaleString('en')}-word target.`,
    });

  if (!out.length) out.push({ id: 'ready', level: 'ok', text: 'Ready: nothing needs a look.' });
  return out;
}
