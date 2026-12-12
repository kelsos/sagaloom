// Where a book stands, from the first interview answer to the last export:
// six steps, each done, under way or not started, with what's next. A step
// passed over (an imported manuscript never had an interview) isn't nagged
// about once a later one has started.

import type { Status } from './status';

export type StepId = 'interview' | 'brief' | 'outline' | 'draft' | 'revise' | 'export';
export type StepState = 'done' | 'part' | 'todo' | 'skipped';

export interface ProgressInput {
  answers: number;
  /** Interview areas settled, and how many there are. */
  explored: number;
  areas: number;
  brief: { has: boolean; behind: number; moved: boolean };
  /** "outline" for books with acts, "spreads" for picture books. */
  structure: 'outline' | 'spreads';
  unit: [string, string];
  chapters: { id: string; words: number; status: Status; notes: number }[];
  /** The latest export, and the book's words now. */
  exported: { words: number } | null;
  words: number;
}

export interface Step {
  id: StepId;
  label: string;
  state: StepState;
  /** A line on where it stands: "3 of 7 areas settled". */
  detail: string;
  /** The step to take next: the first unfinished one with nothing finished after it. */
  next: boolean;
  /** A chapter to open, for the drafting and revising steps. */
  chapter?: string;
}

const n = (k: number, [one, many]: [string, string]) => `${k} ${k === 1 ? one : many}`;

export function progress(p: ProgressInput): Step[] {
  const total = p.chapters.length;
  const written = p.chapters.filter((c) => c.words > 0);
  const finished = p.chapters.filter((c) => c.status === 'done');
  const revising = p.chapters.filter((c) => c.status === 'revising' || c.status === 'done');
  const notes = written.reduce((k, c) => k + c.notes, 0);
  const [, many] = p.unit;

  const steps: Omit<Step, 'next'>[] = [
    {
      id: 'interview',
      label: 'Interview',
      state: p.explored >= p.areas - 2 && p.areas > 0 ? 'done' : p.answers > 0 ? 'part' : 'todo',
      detail: p.answers ? `${p.explored} of ${p.areas} areas settled` : 'Not started',
    },
    {
      id: 'brief',
      label: 'Brief',
      state: !p.brief.has ? 'todo' : p.brief.behind ? 'part' : 'done',
      detail: !p.brief.has
        ? 'Not drafted'
        : p.brief.behind
          ? `${p.brief.behind} answer${p.brief.behind === 1 ? ' isn’t' : 's aren’t'} in it yet`
          : 'Settled',
    },
    {
      id: 'outline',
      label: p.structure === 'outline' ? 'Outline' : 'Spreads',
      state: !total ? 'todo' : p.brief.moved ? 'part' : 'done',
      detail: !total ? 'Not built' : p.brief.moved ? 'The brief has changed since it was built' : n(total, p.unit),
    },
    {
      id: 'draft',
      label: 'Draft',
      state: !written.length ? 'todo' : written.length === total ? 'done' : 'part',
      detail: total ? `${written.length} of ${total} ${many} written` : 'Nothing to write yet',
      chapter: p.chapters.find((c) => c.words === 0)?.id ?? p.chapters[0]?.id,
    },
    {
      id: 'revise',
      label: 'Revise',
      state: total && finished.length === total ? 'done' : revising.length || notes ? 'part' : 'todo',
      detail: [`${finished.length} of ${total} done`, notes ? `${notes} note${notes === 1 ? '' : 's'} open` : '']
        .filter(Boolean)
        .join(', '),
      chapter: written.find((c) => c.status !== 'done')?.id,
    },
    {
      id: 'export',
      label: 'Export',
      state: !p.exported ? 'todo' : p.exported.words === p.words ? 'done' : 'part',
      detail: !p.exported
        ? 'Not exported yet'
        : p.exported.words === p.words
          ? 'Exported as it is now'
          : `${Math.abs(p.words - p.exported.words).toLocaleString('en')} words changed since the last export`,
    },
  ];

  // A step not started, with a later one under way, was passed over.
  const lastStarted = steps.findLastIndex((s) => s.state !== 'todo');
  const shaped = steps.map((s, i) => (s.state === 'todo' && i < lastStarted ? { ...s, state: 'skipped' as const } : s));
  // An interview half done is no reason to send someone back from drafting.
  const lastDone = shaped.findLastIndex((s) => s.state === 'done');
  const next = shaped.findIndex((s, i) => (s.state === 'todo' || s.state === 'part') && i > lastDone);
  return shaped.map((s, i) => ({ ...s, next: i === next }));
}
