# Changelog

All notable changes to Sagaloom. Versions follow [Semantic Versioning](https://semver.org).

## 0.1.0 (2026-12-12)

The first public release. Sagaloom builds on ideas from
[Inkwell](https://github.com/joshuaopel/inkwell), re-implemented in Rust,
Tauri and Vue.

### Plan

- An interview that keeps notes on what each answer settled and asks about
  what's still open: the hero, what's in the way, the world, the shape, what
  it's about and how it sounds, with a picture book's own (the refrain, the
  last page turn, what the pictures show) and one more for a mystery,
  romance, fantasy or thriller. Each question says your last answer back and
  offers a few answers to pick from, or "You decide". The outline, brief and
  bible are built from the notes.
- A story brief to agree the whole story before it's outlined, kept as a
  document you can edit.
- New books start from an idea, with a live preview of the book being made.
- An outline board with a column per act, a map laid out in act lanes,
  chapter status and word targets, and chapters that can be added, deleted,
  reordered, split and merged. Every structural change can be undone from a
  history.
- Building and refining the outline stream their progress and can be stopped;
  a refine that drops much of the outline asks first.
- Picture books are planned a spread at a time, with a visual bible.

### Story bible

- Characters, places, lore, themes, a timeline, plot threads and character
  arcs, each focused on the scene when sent to the model.
- A character comes into the story where the outline first names them, or
  where the author sets it; writing leaves them out of the chapters before,
  unless the scene brings them in. The outline shows who enters where.
- A chapter read for bible changes proposes what it adds and what it changes,
  each with the sentence it came from; a change holds from its chapter on.
- Characters and places drafted and reworked in a chat, fleshed out from the
  manuscript, or imported from a wiki page (Fandom and popular franchise wikis,
  infoboxes included).
- Fan fiction: the canon a story follows and where it departs from it.

### Write

- Continue, Describe, Rewrite and Expand as suggestions in the page; three
  versions side by side; revise with notes; What if directions.
- The story so far, built from a recap of each chapter and of each finished
  act, with the start of a long chapter and passages a scene calls back to.
- Prompts fitted to the model's context window, with a meter that shows what
  the next request will use and what it would leave out.
- Margin notes, find and replace across the book, drafts and kept versions,
  a command palette, focus mode, daily goals and deadlines, and a notebook.

### Revise

- Prose marks, dialogue voices, point of view, continuity and voice checks, a
  first reader with notes tied to sentences, and a read-through view.
- Results kept by what they were made from, so an unchanged chapter answers at
  once.

### Finish

- A page designer with presets, and a preview of each export.
- KDP-ready EPUB 3, a manuscript in standard format as a Word file, and a
  submission kit checked against the bible.
- Manuscript import from Word, Markdown or plain text, split into chapters.

### Models

- Ollama by default, with OpenAI-compatible and Anthropic cloud models as an
  option. Planning calls are held to JSON Schemas.
- Suggested small models, each with its own sampling settings, and a learned
  token count per model.
- `pnpm models` pulls the models a check needs.
- A book can be written in any of 26 languages: the model writes and answers
  in it, and EPUB and Word exports are marked with it, right to left where
  the language reads that way.

### Your work is safe

- Saves refuse to overwrite changes made elsewhere and ask which to keep.
- Automatic backups, a recycle bin for books, and undo for every structural
  change.

### Interface

- Four Catppuccin themes, each colour that carries text reaching WCAG AA
  contrast, Inter and Source Serif 4, and Phosphor icons.
- Phone layouts with a five-place bottom bar.
- Runs as a desktop app (Linux, macOS, Windows) or a self-hosted server
  (Docker), with optional basic auth. The server takes changes only from
  its own page and answers only to the names it's given.
