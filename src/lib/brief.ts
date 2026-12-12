// The story brief's parts. The model writes the brief as plain text with a
// heading at the start of each part's first line ("Premise: …"), then,
// after a blank line, at most one question for the author (see brief.rs).

export const BRIEF_HEADINGS = [
  'Logline',
  'Premise',
  'The story',
  'Main characters',
  'Central conflict',
  'Ending',
  'Themes and tone',
] as const;
export type BriefHeading = (typeof BRIEF_HEADINGS)[number];

export interface BriefSection {
  heading: BriefHeading;
  /** What the section says; '' while the brief doesn't settle it. */
  body: string;
}

const headingOf = (line: string) => BRIEF_HEADINGS.find((h) => line.trimStart().startsWith(`${h}:`));

/** Every section, in the brief's order, filled or not; and the model's closing question, if it asked one. */
export function briefSections(text: string): { sections: BriefSection[]; question: string } {
  const found = new Map<BriefHeading, string[]>();
  let current: string[] | null = null;
  for (const line of text.split('\n')) {
    const h = headingOf(line);
    if (h) {
      current = [
        line
          .trimStart()
          .slice(h.length + 1)
          .trim(),
      ];
      found.set(h, current);
    } else current?.push(line.trimEnd());
  }
  // The last section runs on into the question, after its first blank line.
  let question = '';
  const last = [...found.values()].at(-1);
  if (last && last.at(-1) !== undefined) {
    const lastHeading = [...found.keys()].at(-1)!;
    // Only the one-line sections end at a blank line; the story runs to several paragraphs.
    if (lastHeading !== 'The story' && lastHeading !== 'Main characters') {
      const gap = last.findIndex((l, i) => i > 0 && !l.trim());
      if (gap > 0) {
        question = last.slice(gap).join('\n').trim();
        last.splice(gap);
      }
    }
  }
  return {
    sections: BRIEF_HEADINGS.map((heading) => ({ heading, body: (found.get(heading) ?? []).join('\n').trim() })),
    question,
  };
}

/** The headings whose text differs between two versions of the brief. */
export function changedSections(before: string, after: string): Set<BriefHeading> {
  if (!before) return new Set();
  const a = briefSections(before).sections;
  const b = briefSections(after).sections;
  return new Set(b.filter((s, i) => s.body !== a[i]!.body).map((s) => s.heading));
}

/** The brief with one section's text replaced (or added in its place), the rest as it was. */
export function withSection(text: string, heading: BriefHeading, body: string): string {
  const { sections, question } = briefSections(text);
  const parts = sections.map((s) => (s.heading === heading ? { ...s, body: body.trim() } : s)).filter((s) => s.body);
  return [parts.map((s) => `${s.heading}: ${s.body}`).join('\n\n'), question].filter(Boolean).join('\n\n');
}
