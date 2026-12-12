# AGENTS.md

Notes for anyone changing Sagaloom, human or coding agent. The
[README](README.md) says what the app does and how it's built; this file says
how to work on it.

## Layout

```
crates/sagaloom-core/src/   the backend
  api/                      HTTP only: mod.rs holds the router, one file per area holds
                            its handlers, ai.rs the model calls they share
  domain/                   the book's shapes, typed (Chapter, Outline, Bible, Entry); read
                            leniently, unknown fields kept in `rest` so books round-trip.
                            edit.rs: changes across files (split, merge, rename)
  store/                    book folders on disk: mod.rs the core and transactions, one
                            file per area (books and trash, history, assets, settings)
  model/                    providers and sampling, prompts and the JSON shapes asked
                            for (schemas.rs), the typed answers read back (answers.rs)
  writing/                  what goes into a writing prompt: the bible a scene needs,
                            the story so far, the author's voice
  plan/                     planning with the model: brief, characters, bible updates, kit
  review.rs                 reading a chapter back: what the checks need without a model
  io/                       zips and backups, EPUB and Word exports, manuscript and wiki imports
  format.rs                 format versions and migrations
  error.rs                  errors, each with a stable `code` for the UI
                            Outside api/, nothing needs HTTP; a handler calls it, a unit
                            test covers it
crates/sagaloom-core/tests/ API tests against a real router on a temp folder
crates/sagaloom-server/     self-hosted shell
src-tauri/                  desktop shell
src/
  views/                    one per page (Library, Outline, Bible, Notes, Write, Read, Pages, Export)
  components/               shared pieces at the top, per-area folders below
  stores/                   Pinia: app (settings, UI state) and book (the open book), whose
                            interview, checks and running memory live in stores/book/
  composables/              useX helpers shared by views
  lib/                      plain TypeScript logic, unit-tested beside it (*.test.ts)
  lib/generated/            the book's shapes, generated from domain/ by `pnpm types`
  style.css                 themes and shared component classes
e2e/                        Playwright tests, the stand-in Ollama and test helpers
```

## Commands

```bash
pnpm install
pnpm serve        # API on :4321
pnpm dev          # Vite on :5173, proxying /api
pnpm check        # format check, lint, typecheck, unit and Rust tests
pnpm format       # fix formatting (oxfmt and rustfmt)
pnpm e2e          # builds the UI, then runs Playwright
```

- `pnpm check` must pass before a change is done. Run `pnpm e2e` for any UI or
  API change.
- The e2e tests serve the built UI from `dist`, so `pnpm e2e` builds first. If
  you run `playwright test` directly, run `pnpm build` before it.
- Playwright reuses servers already on its ports, even from another checkout.
  When more than one checkout or session may be testing, give yours its own
  ports: `E2E_PORT=4499 FAKE_OLLAMA_PORT=11655 pnpm e2e`.
- `pnpm models <name>...` pulls Ollama models (at `OLLAMA_HOST`) before a live
  run.
- The stand-in Ollama can't show how a real model behaves. `MODEL=<name> pnpm
  live` runs the main flow against a real one; it isn't part of CI.

## Tests

- Logic in `src/lib` gets a unit test beside it. Behaviour a user sees gets an
  e2e test.
- Start e2e tests from `seedBook` and `resetModel` in `e2e/helpers.ts`, and read
  saved state back with `savedBook`.
- Test books come from _Little Women_ (Jo, Meg, Beth, Amy, Laurie, the garret)
  for novels and _Peter Rabbit_ for picture books. Keep new test data in those
  worlds.
- Phone-width behaviour is covered in `e2e/phone.spec.ts`.
- Before trusting a new test, see it fail without the change it covers.

## Book format

Books must keep opening in older builds. Only add fields or
files; never rename or repurpose an existing one. JSON is handled as open
objects, so unknown fields must round-trip. A format change bumps
`format::CURRENT` and adds a `Step` in `format.rs`; nothing else needs to know
about versions.

The shapes live once, as Rust types in `crates/sagaloom-core/src/domain`.
`pnpm types` (run by `pnpm check`) writes them to `src/lib/generated` for the
UI; `src/lib/types.ts` opens them up. Change a field in Rust and commit the
generated files with it; never edit them by hand.

## Interface

- **Words.** The writer's words, not model jargon: sliders named by their
  effect, lengths in words, "Story so far", "Library". Errors read "Couldn't X:
  why. What to do." Use `couldNot` from `src/lib/errors.ts`.
- **Type.** Inter for the interface, in sentence case. Serif only for the
  book's own words (titles, the manuscript).
- **Nothing moves when options change.** Switching a choice must not shift the
  layout: fixed-size previews, alternative fields stacked in one grid cell,
  dialogs anchored near the top, captions given room for their longest text.
- **Contrast.** Every text colour reaches 4.5:1 (WCAG AA) on every surface it
  sits on, in all four themes, selected and tinted fills included. Text colours
  are Catppuccin's, nudged in lightness only, in `src/style.css`.
- **Selection.** Lists mark the open item with a fill and an accent edge.
  Toggles, chips and segmented buttons use the `chosen` utility. Choice cards
  use an accent border and a wash. Don't invent a fourth.
- **Icons** come from Phosphor through `src/components/Icon.vue`. To add
  one, map a name to the Phosphor icon in `src/components/icons.json`; the
  build ships just those, in the regular and duotone weights.
- **Phones.** Check new screens at 375px. The bottom bar holds five places;
  anything else goes under More.

## Code

- Vue 3 with `<script setup lang="ts">`, Pinia and Tailwind 4. Rust for
  everything that touches disk or a model.
- The AI endpoints are scoped to a book and read what they need from disk; the
  UI sends only what lives in the editor.
- Comments say why, not what.
- No em dashes in prose, comments, docs or UI text.

### Vue

- After any `await` in the book store, the open book may have changed. Take
  `const b = book.value` before it and apply the answer only if
  `book.value === b`; never write through `book.value!` after an await.
- An autosave captures its book when the edit is scheduled, not when it fires.
- Per-book session state in the store (kit, sweep, checks, dismissed issues)
  is reset in `open()` and `close()`.
- Code acting on a suggestion or a tracked passage finds its chapter from
  `where.chapterId`, never from the chapter that's open.
- Remove window and document listeners, and clear timers, in
  `onBeforeUnmount` directly, not through a watcher: a component's watchers
  stop before they could run. `ActionMenu.vue` is the model.
- Only the topmost dialog or menu handles Escape. Ask with `app.confirm`,
  never `window.confirm`.
- `v-html` takes only a string built by an escaping function in `src/lib`,
  with the disable comment naming it. Prose markup is parsed in one place.
- Components change book data through store actions, not by assigning to
  props.

### Rust

- Every path into a book starts at `Store::book_dir`, which never lets a bad
  id out of the books folder; writes also refuse one with `check_id`. Never
  join an id onto a path yourself.
- Take a book's lock before reading what you'll write back: read, change and
  write under one guard. Under it, ask `present`, not `meta`, which may
  migrate and take the lock again. A write that can finish after a delete
  checks the book is still there, or it brings the folder back.
- A transaction runs in `tokio::spawn`, so a client that leaves can't stop
  it half-written. An undoable change calls `remember` before its first
  write.
- Zip work, heavy parsing and `std::fs` run in `spawn_blocking`; async code
  uses `tokio::fs`.
- Bound every read of untrusted bytes: per-route body limits, `.take(n)` on
  zip entries, never preallocate from a declared size.
- Every outbound HTTP call has a connect timeout and a read timeout.
- Stored files are served only with a type from `EXT_BY_MIME`, with
  `X-Content-Type-Options: nosniff`.
- Handlers take `Json`, `Path` and `Query` from `api/extract.rs`, not from
  axum, so a malformed request is answered with a `code` like any other error.
- Internal failures (a panicked task, a lost join) map to an internal error
  that keeps its source, never to `BadRequest` or `Upstream`.
- Structs holding a secret get a hand-written `Debug` that hides it.

## Commits

Conventional commits: `type(scope): subject`, imperative and lower case, no
trailing period (`feat(export): preview each format before export`). Branches
are named `type/short-description`. Commit only your own changes; other work
may be in progress in the same checkout.
