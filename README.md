# Sagaloom

A local, private AI writing studio for novels and picture books. Plan a book
through an interview, agree its story in a brief, shape it on an outline board,
keep a story bible, write and revise with your own models, and export a
KDP-ready EPUB or a manuscript in standard format. It runs against your own
[Ollama](https://ollama.com) models, with optional OpenAI-compatible or
Anthropic cloud models, as a desktop app or a self-hosted server.

![Writing a chapter: the manuscript in the middle, chapters on the left, the model's tools on the right](docs/screenshots/write.png)

|  ![The outline board, with a column for each act](docs/screenshots/outline.png)  |   ![The story bible's characters and places](docs/screenshots/bible.png)    |
| :------------------------------------------------------------------------------: | :-------------------------------------------------------------------------: |
|                                The outline board                                 |                               The story bible                               |
| ![The library, with a writing tally and two books](docs/screenshots/library.png) | ![A picture book's spread in the page designer](docs/screenshots/pages.png) |
|                                   The library                                    |                     A picture book in the page designer                     |

Sagaloom is heavily inspired by
**[Inkwell](https://github.com/joshuaopel/inkwell)** by
[Joshua Opel](https://github.com/joshuaopel) (Bowler Hat Studio), an AI writing
studio that plans a book through an interview, keeps a story bible and writes
with local models. Sagaloom re-implements those ideas in its own code (a Rust
backend and a Vue, TypeScript and Tailwind interface) and builds on them: a
story brief, an outline board with acts, plot threads and character arcs, a
first reader, continuity and voice checks, wiki and manuscript import, a page
designer, fan-fiction support and more.

- [Features](#features)
- [Install](#install)
- [Book format and compatibility](#book-format-and-compatibility)
- [How it works](#how-it-works)
- [Development](#development)
- [License and credits](#license-and-credits)

## Features

### Plan

- **Interview.** One question at a time, each probing a part of the story not
  covered yet (breadth first), with one bounded repair turn when an answer
  comes back unusable.
- **Story brief.** The whole story (logline, premise, beginning to end,
  characters, conflict, ending) drafted from the interview and reworked in a
  chat, version by version. Building or refining the outline is told it's the
  agreed story, and changing it afterwards offers a rebuild.
- **Outline.** A board with acts as columns, plus list, index card, timeline
  and pacing views (picture books get a map instead of the board). Acts can be
  named, coloured, added and removed. Chapters can be split, merged, reordered
  by dragging or the keyboard, and given a status and a word target. Refine
  restructures with a before/after preview, and written chapters are never
  lost. Rebuilds, refines, deletes, splits and merges go into the book's
  history (the last ten) and can be undone.
- **Plot threads and character arcs.** Each chapter is marked as setting a
  thread up, moving it on or paying it off. Each main character's arc shows
  where they stand by the end of each chapter, which writing that chapter
  keeps to.
- **Timeline and pacing.** Chapters against story time, with the bible's
  events under them ("Day 3" or "March 1913" are checked for order). Pacing
  counts each chapter's length, sentences, dialogue and scenes, and points out
  outliers and runs of slow chapters.
- **Story bible.** Characters, places, lore, themes, tone and style. Entries
  can be drafted in a chat (rough description in, a whole entry out, reworked
  until it's right), imported from a wiki, or fleshed out from the sentences
  of the manuscript that name them. The bible draws who is tied to whom,
  suggests names that fit the setting and aren't easily confused with ones the
  book has, and can learn the author's voice for its style guide, each rule
  shown by an example from their chapters.
- **Book details** (title, author, premise, genre, point of view, tense, age
  band, word target) can be changed at any time, and a progress strip in the
  top bar shows where the book stands, from interview to export.

### Write

- **In the page.** Continue, Describe, Rewrite and Expand stream their text
  into the chapter as a suggestion to keep or discard. Three versions rewrites
  a passage three ways side by side; Revise with notes takes your notes and
  can go round again. What if offers three directions from where the chapter
  ends.
- **The bible while writing.** Hovering a name the bible knows shows its card,
  and a new name can be added as a character or place from a selection.
- **Margin notes** keep comments on passages and follow the text as it moves.
- **Find and replace** in a chapter (Ctrl+F) or across the book, undoably.
- **Shortcuts.** Ctrl+K opens a command palette for every view, chapter, bible
  entry and book. Ctrl+Enter continues or accepts, Escape discards, Alt+Page
  Up/Down moves between chapters, and Ctrl+Shift+F leaves only the text, with
  the line being written held near the middle.
- **Drafts and versions** are kept as you write and before AI changes go in,
  and a version can be kept by hand under a name.
- **Goals.** Words added each day are logged across every book against an
  optional daily goal. A deadline ("80,000 words by 1 March") becomes words a
  day.
- **A notebook** for research, ideas and questions, kept in the book's
  `notes.md`.

### Revise

- **Prose panel.** Counts, and marks in the text, what's worth a second look,
  without a model: repeated words, filter words, stacked adverbs, the
  author's pet phrases, long unattributed dialogue, name slips ("Marrch" for
  March, with a Fix across the book) and sentences that appear twice.
- **Listen.** Reads who says each line of dialogue and asks, line by line,
  whether it sounds like the character's voice notes. A "doesn't" must hold
  two times of three before it's shown.
- **First reader.** Says how a chapter reads: what works, where it drags,
  confuses or loses interest, each note pointing at its sentence.
- **Continuity and the whole-book check.** Continuity and point of view
  against the bible, chapter by chapter or over every written chapter in
  order.
- Every list of suggestions has a Revise that opens "Revise with notes" on its
  passage, the suggestion already written as the notes.
- **Milestones** mark the book as it is ("First draft done") and show what
  changed since.

### Finish

- **Read** shows the whole book as one quiet page, with each chapter's margin
  notes beside it.
- **Pages** sets the book as printed pages at its trim size, in spreads with
  running heads and folios, laid out by the browser's own column engine so
  line breaks and widows are real. Print or save as PDF at the trim size.
- **Page designer.** Six looks and every setting of the design (trim, margins,
  typeface or an uploaded font, openings, ornaments, running heads, paper and
  ink), or let the model design the book for its genre and tone.
- **Export.** EPUB 3 in the book's design, a Word manuscript in standard
  format (Times New Roman 12, double spaced, header, title page with word
  count; it imports back as the same book), or the book folder as a zip. A
  preview shows each format before download, and a pre-flight check lists
  anything worth a look first.
- **Submission kit.** A synopsis, back-cover blurb and query letter from the
  outline, the arcs and the story so far, checked against the bible.

### Picture books

Spreads instead of chapters, age bands, spread planning and a visual bible.
Picture placements in a book's `art.json` are laid out on the pages and
exported to EPUB. Not built yet: an art panel for placing pictures, voice dictation and
read-aloud, and image generation.

### Models

- Ollama, OpenAI-compatible servers and Anthropic. A cloud API key never
  leaves the backend.
- An optional **helper model** does the reading and checking (bible updates,
  continuity, wiki imports, plot threads, the story so far), so a small fast
  model can do those while a larger one writes. An optional **character
  model** drafts bible entries.
- Settings installs Ollama models, suggested ones or any by name, and gives
  each installed model a report card on three short tests, so choosing models
  isn't guesswork.
- Model jobs keep running while you work. A tray in the top bar lists them,
  with a Stop.
- A book can be written in any of 26 languages. The model writes and answers
  in the book's language, and EPUB and Word exports carry it, right to left
  where the language reads that way.

### Your work is safe

- Saves never silently overwrite an edit made elsewhere (another tab, device
  or program). You choose which version to keep, with a word diff.
- Deleted books go to Recently deleted for 30 days.
- Optional backups: a book zip of each changed book, at most once a day by
  default, keeping the newest seven.

## Install

### Desktop app

Each [release](../../releases) has installers for Linux (AppImage, .deb,
.rpm), macOS (.dmg) and Windows (.msi, .exe). They aren't code-signed, so check
the one you downloaded against its build attestation first (see
[Verifying a release](#verifying-a-release)), then:

- **macOS** won't open it the first time. Go to System Settings › Privacy &
  Security and choose Open Anyway, or run
  `xattr -dr com.apple.quarantine /Applications/Sagaloom.app`.
- **Windows** SmartScreen says it protected your PC. Choose More info › Run
  anyway.
- **Linux**: make the AppImage executable (`chmod +x`), or install the .deb or
  .rpm.

To build it yourself instead, you need Rust (see `rust-toolchain.toml`), Node
(see `.node-version`), pnpm and the [Tauri prerequisites](https://tauri.app/start/prerequisites/) for your OS.

```bash
pnpm install
```

```bash
pnpm tauri dev
```

```bash
pnpm tauri build
```

The desktop app follows the OS conventions for where things go. On Linux that's
XDG: settings in `$XDG_CONFIG_HOME/app.sagaloom.desktop` (usually
`~/.config/…`) and books in `$XDG_DATA_HOME/app.sagaloom.desktop/books`
(usually `~/.local/share/…`); macOS and Windows get their own equivalents.
Settings › Where your books are moves the books elsewhere, or points at books
already in another folder.
`SAGALOOM_DATA` or `SAGALOOM_BOOKS` override all of this.

### Self-hosted (Docker)

```bash
docker compose up -d
```

Then open <http://localhost:4321>. By default it talks to Ollama on the Docker
host. To run Ollama in a container as well:

```bash
docker compose --profile ollama up -d
```

With that profile, set `OLLAMA_HOST=http://ollama:11434` (in `.env` or the
shell) or in Settings › Connection.

There is no login by default. Before exposing the server beyond a network you
trust, set `SAGALOOM_PASSWORD` (and optionally `SAGALOOM_USER`) to require HTTP
basic auth, and put it behind TLS. The server answers to `localhost` and IP
addresses; to reach it by a name such as `books.example.org`, list that name
in `SAGALOOM_ALLOWED_HOSTS`, so another site can't borrow it. Changes are only
taken from Sagaloom's own page, never from another site's. A saved cloud API key is only reused for the
provider and address it was entered for; changing either requires entering it
again.

The image is about 33 MB: one static binary and the built UI on a distroless
base, with no shell or package manager, running as user 10001 (give a bind
mount that owner). Set `TZ` (for example `TZ=Europe/Athens`) so the day's word
count turns over at your midnight rather than UTC's. It stops cleanly on
`docker stop`, giving open requests a few seconds to finish.

| Variable                             | Default                         |                                                         |
| ------------------------------------ | ------------------------------- | ------------------------------------------------------- |
| `PORT`                               | `4321`                          |                                                         |
| `SAGALOOM_HOST`                      | `0.0.0.0`                       | `127.0.0.1` keeps it on this machine                    |
| `SAGALOOM_DATA`                      | `./data` (`/data` in Docker)    | holds `books/` and `settings.json`                      |
| `SAGALOOM_BOOKS`                     | `$SAGALOOM_DATA/books`          | point at an existing `books/` folder to use it directly |
| `SAGALOOM_WEB_DIR`                   | `./dist` (`/app/web` in Docker) | the built UI                                            |
| `OLLAMA_HOST`                        | `127.0.0.1:11434`               | Settings › Connection overrides it                      |
| `SAGALOOM_PASSWORD`, `SAGALOOM_USER` | unset, `sagaloom`               | enable basic auth                                       |
| `SAGALOOM_ALLOWED_HOSTS`             | unset                           | names it answers to besides localhost and IP addresses  |

## Book format

A book is a plain folder:

```
books/<book-id>/
  book.json      meta, plus "formatVersion"
  bible.json     characters, locations, themes, tone, style, running summary
  outline.json   acts + chapters (+ map positions)
  plan.json      the interview transcript (+ the story brief and chats in progress)
  notes.md       the notebook
  design.json    page design
  art.json       picture placements
  assets/        images and fonts, with assets/index.json
  chapters/<chapter-id>.md
```

- **Moving books.** Export › Book folder (.zip) writes a book's folder, and
  Import in the library takes a zip of one book folder or a whole `books/`
  folder. Books from older builds are migrated forward the first time they
  open: missing files and fields are filled in, and nothing is dropped.
- **A manuscript from elsewhere.** Import also takes a Word (`.docx`),
  Markdown or plain-text manuscript and makes it a new book, split into
  chapters at its headings (Word heading styles, `#` lines, or lines like
  "Chapter 3" and "Prologue"), keeping italics and bold. The outline then
  offers to read each chapter's summary and beats from its text.
- **Unknown fields survive.** JSON is handled as open objects end to end, so
  fields written by a newer build round-trip untouched.
- **Changing the format** (see `crates/sagaloom-core/src/format.rs`): only add
  fields or files, never rename or repurpose an existing one, then bump
  `format::CURRENT` and add a `Step`. Every book access goes through
  `Store::begin`, which runs pending steps, so nothing else needs to know about
  versions. The file names live in `store::files`.

## How it works

### One codebase, two targets

```
crates/sagaloom-core     the backend: book storage, prompts, context engine,
                         model providers, EPUB, DOCX, zip import/export, and
                         the axum router that exposes all of it as /api/*
crates/sagaloom-server   self-hosted shell: the router + the built UI on one port
src-tauri                desktop shell: the same router, reached over Tauri IPC
src/                     the Vue 3 + Tailwind 4 UI, shared by both
```

The UI talks to the core through `src/lib/transport.ts`. In a browser that's
HTTP. Inside the desktop app the identical method, path and body go through a
single Tauri IPC command (`api_call`) and are replayed through the same router
in-process, so no port is opened. Streaming generations use a Tauri `Channel`
there and chunked HTTP here; file dialogs for import and export open from Rust.
Book images and fonts, which `<img>` and `@font-face` load by URL, come from a
`sagaloom://` scheme that serves asset files and nothing else.

### Requests to the model

The AI endpoints are scoped to a book (`/api/books/{id}/plan/...`,
`/api/books/{id}/write`): the server reads the premise, interview, bible and
chapter from disk, and the UI only sends what lives in the editor. Errors carry
a stable `code` (`model_missing`, `unreachable`, ...) for the UI to act on.

Planning calls (interview, outline, spreads, bible, summary, visual bible)
carry a JSON Schema (`crates/sagaloom-core/src/model/schemas.rs`), so the answer has
to take the right shape. Ollama gets it as `format` and constrains decoding to
it; OpenAI-compatible servers get strict `json_schema`, falling back to plain
JSON mode if they reject it; Anthropic answers through a single tool whose
input is the schema. Loose parsing stays as a backstop. Schemas also carry
rules small models tend to ignore in prose: the interview may only probe a
dimension not covered yet, and a chapter target given to Refine holds the
outline to that many chapters. An answer cut off at the output limit is
reported as such instead of as an empty result.

Models that think before answering (their `/api/show` capabilities say
"thinking") are asked not to, so the reasoning doesn't use up the answer's room
or spill into prose, and any `<think>` block left in a JSON answer is dropped
before it's read. The character chat sends no system prompt of its own, so a
character generator keeps the one it was trained with.

Building and refining the structure stream their progress (`{"stage"}` lines,
then the result) and can be stopped. A stop that arrives while the result is
being saved lets the save finish, so a book is never left half-written.

### The story so far

Each chapter is recapped when you leave it, a stretch of about 1,500 words at a
time, and a stretch already recapped isn't read again. Once every chapter of an
act has a recap, the act gets one of its own. A writing request is told the
story so far from these: the latest chapters whole, older acts by their own
recap, then older chapters by their first sentence, and the oldest left out
when even that doesn't fit. Writing late in a long chapter is also told what
happened earlier in it, and passages from earlier chapters that the scene calls
back to.

### The context window

Ollama quietly drops the start of a prompt that outgrows the model's context
window, which loses the system prompt and the bible first. So each request is
measured and given a window that fits it (`num_ctx`), up to the model's own
limit (from `/api/show`) and the "largest context window" setting. Windows only
grow, in powers of two, because a new size makes Ollama reload the model. A
writing request that still doesn't fit gives up the oldest of the story so far,
then prose before the cursor, then lore, and says so on the suggestion; anything
else that can't fit is refused with a `too_long` error instead of being cut.
The AI panel shows how much of the window the next request will use, and what
it would leave out, before it's sent.

Ollama reuses its work on a prompt up to the first change, so a writing prompt
puts what stays put first (the book, the story so far, the chapter's plan) and
the bible, focused on the scene, just before the text it's for. Opening a
chapter warms the writing model: it's loaded with the window Continue will use
and reads the prompt Continue would send (one token asked for and thrown away),
so the first Continue reads only what has changed since. Models stay loaded for
30 minutes between requests.

### Cached readings

Continuity, the first reader, arcs, bible changes, chapter plans, the dialogue
check and the submission kit keep their result by a hash of everything they
were made from (beside the settings, not in the book's folder), so asking again
about an unchanged chapter answers at once. Asking again from the panel when
nothing has changed reads it fresh.

### Saves and conflicts

Each file the author edits has a version, a hash of its bytes, listed under
`versions` in `GET /api/books/{id}`. Saves send it back as `If-Match`; if the
file has changed since, the server answers `409` with code `conflict` and the
current content, and the UI asks whether to keep yours or take the other
version. Returning to the window loads anything that changed elsewhere and has
no unsaved edits here. Saves without `If-Match` behave as they always did.

## Development

```bash
pnpm serve
```

```bash
pnpm dev
```

`pnpm serve` runs the API on :4321 and `pnpm dev` runs Vite on :5173, proxying
`/api` to it.

Everything CI should run (format check, lint, typecheck, frontend and Rust
tests):

```bash
pnpm check
```

End-to-end tests drive the real server and the built UI in Chromium, against a
stand-in Ollama (`e2e/fake-ollama.mjs`) that records what each request sent to
the model. Install the browser once, then run them:

```bash
pnpm exec playwright install chromium
```

```bash
pnpm e2e
```

They use ports 4399 for the server and 11555 for the stand-in. To run two
checkouts' tests at once, give one of them other ports:

```bash
E2E_PORT=4499 FAKE_OLLAMA_PORT=11655 pnpm e2e
```

The stand-in can't show how a real model behaves. To run the planning and
writing flow against one (interview, outline and bible, refine to a chapter
target, a streamed continuation, a fold, a page design, a picture book's
spreads), with Ollama running and the model pulled:

```bash
MODEL=hermes3:8b pnpm live
```

It starts its own server on a throwaway folder and reports each step's time and
anything unusable that came back. It isn't part of CI. Ollama can run on
another machine: set `OLLAMA_HOST` to it, or forward its port over SSH
(`ssh -N -L 11434:localhost:11434 <host>`) and leave the default.

To pull the models first, on whichever machine runs Ollama:

```bash
pnpm models hermes3:8b gemma3:4b
```

`scripts/pull-models.sh` uses Ollama's HTTP API and needs only curl, so it also
runs on a Mac or another machine without the repo's tooling. Without arguments
it pulls `$PULL_MODELS`; `ENV_FILE=<file>` reads `OLLAMA_HOST` and
`PULL_MODELS` from a file, such as the one you start Ollama with.

Linting is [oxlint](https://oxc.rs) with type-aware rules plus `cargo clippy`;
formatting is [oxfmt](https://oxc.rs) for the frontend and `rustfmt` for Rust.
Fix formatting with:

```bash
pnpm format
```

The README's screenshots come from two sample books
(`scripts/demo-books.mjs`). This starts a server and the stand-in Ollama on
an empty folder, fills it, takes them and stops both:

```bash
pnpm screenshots
```

Contributor and coding-agent conventions are in [AGENTS.md](AGENTS.md).

### CI and releases

CI (`.github/workflows/ci.yml`) runs `pnpm check`, the end-to-end tests and a
Docker build on every push and pull request. `.github/workflows/audit.yml`
checks for known vulnerabilities in the crates (`cargo deny`, with ignored
advisories and their reasons in `deny.toml`), the UI's npm packages
(`pnpm audit --prod`) and the image (trivy), on every change and once a
month. Renovate opens nothing by itself: updates, security fixes included,
wait on its Dependency Dashboard until ticked. Pushing a `v*` tag runs
`.github/workflows/release.yml`, which publishes a multi-arch image to
`ghcr.io/kelsos/sagaloom` and drafts a GitHub release with desktop installers
for Linux, macOS and Windows. The draft's notes are the version's section of
[CHANGELOG.md](CHANGELOG.md) (`scripts/release-notes.sh`).

Before anything is built, `scripts/check-release.sh` checks that the tag's
version is the one in `package.json`, `Cargo.toml` and `tauri.conf.json`,
and that the changelog has a section for it; if not, nothing is published.
Run it yourself before tagging: `scripts/check-release.sh v0.1.0`. Only
`kelsos/sagaloom` publishes: in a fork, tags build nothing and only pull
requests run CI.

The image's amd64 and arm64 halves are each built natively, on GitHub's x86
and Arm runners, then joined and tagged as the git tag is (`v0.1.0`) and
with its minor version (`v0.1`). `latest` moves only when you publish the
draft release (`.github/workflows/latest.yml`), and not for a pre-release or
a fix to an older line. The joined image is signed with cosign, keyless, by
the release workflow's GitHub identity, and each half carries build
provenance and two SBOMs: one for the base's packages and the server's crates
(the binary is built with `cargo auditable`, so scanners can read them too),
and one for the UI's npm packages, which the bundle hides. Each installer is
listed in the release's `SHA256SUMS` and has a provenance attestation. The desktop
apps aren't code-signed, so macOS and Windows warn on first launch; the
attestation is how to check them.

### Verifying a release

The image (replace the version):

```bash
cosign verify ghcr.io/kelsos/sagaloom:v0.1.0 \
  --certificate-identity-regexp '^https://github\.com/kelsos/sagaloom/\.github/workflows/release\.yml@refs/tags/v' \
  --certificate-oidc-issuer https://token.actions.githubusercontent.com
```

```bash
gh attestation verify oci://ghcr.io/kelsos/sagaloom:v0.1.0 --repo kelsos/sagaloom
```

A downloaded installer, from the folder it's in:

```bash
sha256sum --check --ignore-missing SHA256SUMS
```

```bash
gh attestation verify <installer> --repo kelsos/sagaloom
```

### Dependencies and supply chain

- Everything is pinned: exact npm versions with a committed lockfile, pnpm by
  version and hash (`packageManager`), Node in `.node-version`, Rust in
  `rust-toolchain.toml`, Cargo builds with `--locked`, Docker base images and
  the Ollama image by digest, and GitHub Actions by commit SHA.
- `pnpm-workspace.yaml` applies to every install, CI included: nothing
  published less than 7 days ago, no trust downgrades in a package's publish
  provenance, no git or tarball sub-dependencies, and install scripts only by
  explicit allowlist.
- [Renovate](https://docs.renovatebot.com) (`renovate.json`) proposes updates
  with the same 7-day cooldown, keeps pins and digests pinned, groups packages
  that must move together, and holds major updates for approval on the
  dependency dashboard.
- Workflows are checked with `actionlint` and `zizmor`.

## License and credits

MIT. See [LICENSE](LICENSE).

The ideas Sagaloom builds on come from
[Inkwell](https://github.com/joshuaopel/inkwell) by Joshua Opel (MIT).
Sagaloom re-implements them in its own code.

The interface is set in [Inter](https://rsms.me/inter/) and
[Source Serif 4](https://github.com/adobe-fonts/source-serif) (both SIL Open
Font License 1.1, bundled through Fontsource so they look the same in every
browser and in the desktop app), with icons from
[Phosphor](https://phosphoricons.com) (MIT). The four themes are the flavours
of [Catppuccin](https://catppuccin.com) (MIT), Frappé by default, with the
colours that carry text adjusted where needed to reach WCAG AA contrast.

The app icon, a plain weave with one gold thread across it, is Sagaloom's own.
