// Run the planning and writing flow against a real model, end to end.
//
//   MODEL=hermes3:8b pnpm live
//   MODEL=hermes3:8b ONLY=Greek pnpm live    (just the steps whose name has it)
//
// Starts its own server (cargo) on a free port with a throwaway data folder,
// talks to Ollama at OLLAMA_HOST (default 127.0.0.1:11434), and checks that
// what comes back is usable: questions breadth-first, outlines with real
// titles, a refine that honours the chapter target, streamed prose, a
// summary, a page design. Nothing here runs in CI: answers vary with the
// model, and this is how problems the stand-in model can't produce are found.

import { spawn } from 'node:child_process';
import { mkdtempSync, openSync, rmSync, writeFileSync } from 'node:fs';
import { createServer } from 'node:net';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
// The app trims a continuation's copy of the text before it; so does this.
import { continuationClean } from '../src/lib/splice.ts';

const MODEL = process.env.MODEL;
if (!MODEL) {
  console.error('Set MODEL to an installed Ollama model, e.g. MODEL=hermes3:8b pnpm live');
  process.exit(2);
}

const port = await new Promise((resolve) => {
  const s = createServer().listen(0, '127.0.0.1', () => {
    const { port: free } = s.address();
    s.close(() => resolve(free));
  });
});
const data = mkdtempSync(join(tmpdir(), 'sagaloom-live-'));
const server = spawn('cargo', ['run', '-q', '--locked', '-p', 'sagaloom-server'], {
  env: { ...process.env, PORT: String(port), SAGALOOM_HOST: '127.0.0.1', SAGALOOM_DATA: data },
  stdio: ['ignore', process.env.LIVE_LOG ? openSync(`${process.env.LIVE_LOG}-server.log`, 'w') : 'ignore', 'inherit'],
});
const stop = () => {
  server.kill();
  rmSync(data, { recursive: true, force: true });
};
process.on('SIGINT', () => (stop(), process.exit(130)));

const base = `http://127.0.0.1:${port}/api`;
const results = [];
let failed = 0;

async function call(method, path, body) {
  const r = await fetch(base + path, { method, headers: { 'content-type': 'application/json' }, body: body && JSON.stringify(body) });
  const text = await r.text();
  const json = text ? JSON.parse(text) : null;
  if (!r.ok) throw new Error(`${method} ${path} → ${r.status}: ${json?.error ?? text}`);
  return json;
}

/** A streamed job (build, refine): its stages and result. */
async function job(path, body) {
  const r = await fetch(base + path, { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify(body) });
  if (!r.ok) throw new Error(`${path} → ${r.status}: ${(await r.json()).error}`);
  const lines = (await r.text())
    .trim()
    .split('\n')
    .map((l) => JSON.parse(l));
  const last = lines.at(-1);
  if (last.error) throw new Error(`${path}: ${last.error}`);
  return { stages: lines.filter((l) => l.stage).map((l) => l.stage), result: last.result };
}

/** One step: time it, run its checks, record what failed. */
async function step(name, fn) {
  if (process.env.ONLY && !name.includes(process.env.ONLY)) return;
  const t = Date.now();
  const problems = [];
  const check = (ok, what) => ok || problems.push(what);
  let note = '';
  try {
    note = (await fn(check)) ?? '';
  } catch (e) {
    problems.push(e.message);
  }
  const ms = Date.now() - t;
  failed += problems.length ? 1 : 0;
  results.push({ name, ms, problems, note });
  console.log(`${problems.length ? '✗' : '✓'} ${name} (${(ms / 1000).toFixed(1)}s)${note ? `: ${note}` : ''}`);
  for (const p of problems) console.log(`    ${p}`);
}

/** No JSON spilled into a title, no empty or absurd one. */
const cleanTitle = (t) => typeof t === 'string' && t.trim() && t.length < 120 && !/[{}[\]"“”]\s*[}\]]|"\w+"\s*:/.test(t);

/**
 * The interview as the app runs it: each turn's notes go on the answer they
 * read, its read-back and options on the question. A substantive answer
 * must be noted and said back; a shrug must settle nothing. Every turn is
 * written to $LIVE_LOG, if set, to read what the model made of the answers
 * (and the server's own log beside it, with RUST_LOG=sagaloom_core=debug).
 */
async function interview(id, answers, check) {
  const messages = [];
  const turns = [];
  const log = () => process.env.LIVE_LOG && writeFileSync(`${process.env.LIVE_LOG}-${id}.json`, JSON.stringify(turns, null, 2));
  try {
    await ask();
  } finally {
    log();
  }
  return turns.map((t) => t.probing).join(', ');

  async function ask() {
    for (const answer of [...answers, null]) {
      const q = await call('POST', `/books/${id}/plan/next-question`, { model: MODEL }).catch((e) => {
        turns.push({ answer: messages.at(-1)?.content ?? null, error: e.message });
        throw e;
      });
      turns.push({ answer: messages.at(-1)?.content ?? null, ...q });
      check(q.question?.trim(), 'an empty question');
      check(q.options?.length >= 2, `only ${q.options?.length ?? 0} answers offered`);
      const last = messages.at(-1);
      if (last) {
        const shrug = /not sure/i.test(last.content);
        if (shrug) check(!q.noted.length, `a shrug was noted as settled: ${JSON.stringify(q.noted)}`);
        else {
          check(q.noted.length, `nothing noted from "${last.content}"`);
          check(q.readBack?.trim(), 'no read-back of a real answer');
        }
        last.noted = q.noted;
      }
      if (answer === null) break;
      messages.push(
        { role: 'assistant', content: q.question, probing: q.probing, options: q.options, readBack: q.readBack },
        { role: 'user', content: answer },
      );
      await call('PUT', `/books/${id}/plan`, { messages, suggested: null });
    }
  }
}

try {
  for (let i = 0; ; i++) {
    try {
      await call('GET', '/info');
      break;
    } catch {
      if (i > 600) throw new Error('the server did not start');
      await new Promise((r) => setTimeout(r, 500));
    }
  }
  const status = await call('GET', '/status');
  if (!status.health.ollama) throw new Error(`Ollama isn't answering: ${status.health.reason}`);
  if (!status.models.some((m) => m.name === MODEL || m.name === `${MODEL}:latest`))
    throw new Error(`${MODEL} isn't installed. Run: ollama pull ${MODEL}`);
  console.log(`Checking ${MODEL} against Ollama at ${status.health.host}\n`);

  const novel = await call('POST', '/books', {
    title: 'Live check',
    kind: 'novel',
    genre: 'literary',
    premise:
      'A lighthouse keeper on a drowned coast finds letters from her missing sister washing up in bottles, each dated a year in the future.',
  });
  await step('interview (novel)', (check) =>
    interview(
      novel.id,
      [
        'Jo Bhaer, 34, stubborn, guilty about leaving her sister Beth behind when the town flooded.',
        'The sea itself, and Laurie, the postmaster who wants the lighthouse closed.',
        'Not sure yet.',
        'She learns Beth chose to stay; the letters are Beth forgiving her. Bittersweet.',
      ],
      check,
    ),
  );

  let chapters = [];
  await step('build outline and bible', async (check) => {
    const { stages, result } = await job(`/books/${novel.id}/plan/build`, { model: MODEL });
    check(stages.join() === 'structure,bible,saving', `stages were ${stages.join(', ')}`);
    chapters = result.book.outline.chapters;
    check(chapters.length >= 3, `only ${chapters.length} chapters`);
    check(result.book.outline.acts.length === 4, `${result.book.outline.acts.length} acts`);
    for (const c of chapters) check(cleanTitle(c.title), `a broken chapter title: ${JSON.stringify(c.title)}`);
    for (const a of result.book.outline.acts) check(cleanTitle(a.subtitle), `a broken act name: ${JSON.stringify(a.subtitle)}`);
    check(result.book.meta.synopsis?.trim(), 'no synopsis');
    check(result.book.bible.characters?.length, 'no characters in the bible');
    return `${chapters.length} chapters`;
  });

  await step('refine to a chapter target', async (check) => {
    const target = Math.max(3, chapters.length - 1);
    const { result } = await job(`/books/${novel.id}/plan/refine-outline`, {
      model: MODEL,
      notes: 'Merge the first two chapters and add a storm chapter near the end.',
      targetChapters: target,
    });
    check(result.chapters.length === target, `${result.chapters.length} chapters, asked for ${target}`);
    for (const c of result.chapters) check(cleanTitle(c.title), `a broken chapter title: ${JSON.stringify(c.title)}`);
    return `${result.chapters.length} of ${target}`;
  });

  await step('write a continuation (streamed)', async (check) => {
    const ch = chapters[0];
    await call('PUT', `/books/${novel.id}/chapters/${ch.id}`, {
      content: 'The bottle came in on the morning tide, green glass furred with weed. Jo knelt in the wet sand.',
    });
    const r = await fetch(`${base}/books/${novel.id}/write`, {
      method: 'POST',
      headers: { 'content-type': 'application/json' },
      body: JSON.stringify({ model: MODEL, chapterId: ch.id, action: 'continue', instruction: '' }),
    });
    const lines = (await r.text())
      .trim()
      .split('\n')
      .map((l) => JSON.parse(l));
    const error = lines.find((l) => l.error);
    check(!error, error?.error);
    check(
      lines[0]?.context?.bible?.some((n) => /jo/i.test(n)),
      `the bible sent didn't include Jo: ${JSON.stringify(lines[0]?.context)}`,
    );
    const text = lines.map((l) => l.message?.content ?? '').join('');
    check(text.trim().split(/\s+/).length > 20, `only ${text.trim().length} characters came back`);
    const kept = continuationClean(text, 'The bottle came in on the morning tide, green glass furred with weed. Jo knelt in the wet sand.');
    check(!kept.includes('green glass furred with weed'), `it repeats the text before it: ${kept.slice(0, 120)}`);
    return `${kept.split(/\s+/).length} words${kept.length < text.trim().length ? ', its copy of the text before cut' : ''}`;
  });

  // The second chapter's text: read for its plan, then for the bible.
  const council = [
    'Laurie came at noon, cap in his hands, and said the council had voted to close the light by spring.',
    'Jo laughed at him. Then she showed him the letters, all eleven, laid out on the chart table by date.',
    'He read the last one twice. It was signed by his own brother, who had drowned with the town.',
    'They sat without speaking until the lamp needed lighting, and he stayed to help her wind it.',
  ].join('\n\n');

  await step("read a chapter's plan from its text", async (check) => {
    const ch = chapters[1];
    await call('PUT', `/books/${novel.id}/chapters/${ch.id}`, { content: council });
    const r = await call('POST', `/books/${novel.id}/chapters/${ch.id}/plan`, { model: MODEL });
    check(r.summary?.trim(), 'an empty summary');
    check(r.beats?.length >= 2 && r.beats.length <= 8, `${r.beats?.length} beats`);
    check(/Laurie|letters|brother/i.test(r.summary), `the summary doesn't describe the text: ${r.summary}`);
    for (const b of r.beats ?? []) check(cleanTitle(b) || b.length < 300, `a broken beat: ${JSON.stringify(b)}`);
    return `${r.beats.length} beats`;
  });

  await step('read a chapter for bible changes', async (check) => {
    const { stages: readStages, result: r } = await job(`/books/${novel.id}/chapters/${chapters[1].id}/bible-updates`, { model: MODEL });
    check(readStages.includes('reading'), `no progress: ${readStages.join(', ')}`);
    const p = r.proposals ?? [];
    check(p.length > 0 && p.length <= 24, `${p.length} proposals`);
    const entries = p.filter((x) => x.kind !== 'event');
    const said = (x) => (x.kind === 'event' ? x.what : x.facts.map((f) => f.fact).join(' '));
    check(
      p.some((x) => /brother|letter|council|light/i.test(said(x))),
      `nothing from the text: ${JSON.stringify(p).slice(0, 300)}`,
    );
    for (const x of entries) {
      check(cleanTitle(x.name), `a broken name: ${JSON.stringify(x.name)}`);
      // Every fact must point at a sentence really in the chapter.
      for (const f of x.facts) check(council.includes(f.source), `a source not in the text: ${f.source}`);
    }
    return `${p.filter((x) => x.kind !== 'event').length} entries, ${p.filter((x) => x.kind === 'event').length} events`;
  });

  await step('check continuity against the bible', async (check) => {
    const { bible } = await call('GET', `/books/${novel.id}`);
    const jo = bible.characters.find((c) => /jo/i.test(c.name));
    check(jo, 'no Jo in the bible');
    if (jo) jo.description = `${jo.description} She cannot read: she never learned, and hides it.`;
    await call('PATCH', `/books/${novel.id}/bible`, { characters: bible.characters });
    const ch = chapters[2];
    const text = [
      'The storm took the jetty in the night.',
      'In the morning Jo sat by the window and read the newest letter aloud, slowly, every word, her finger under each line.',
      'Then she folded it into the tin with the others.',
    ].join('\n\n');
    await call('PUT', `/books/${novel.id}/chapters/${ch.id}`, { content: text });
    const { result: r } = await job(`/books/${novel.id}/chapters/${ch.id}/continuity`, { model: MODEL });
    const issues = r.issues ?? [];
    check(
      issues.some((i) => /read/i.test(i.quote)),
      `missed that she can't read: ${JSON.stringify(issues)}`,
    );
    for (const i of issues) check(text.includes(i.quote), `a quote not in the text: ${i.quote}`);
    return `${issues.length} issue${issues.length === 1 ? '' : 's'}`;
  });

  await step('a first reader on a chapter', async (check) => {
    const { result: r } = await job(`/books/${novel.id}/chapters/${chapters[1].id}/critique`, { model: MODEL });
    const notes = r.notes ?? [];
    check(notes.length >= 1, 'no notes');
    check(
      notes.some((n) => n.kind === 'works'),
      `nothing that works: ${JSON.stringify(notes.map((n) => n.kind))}`,
    );
    for (const n of notes) check(council.includes(n.quote), `a quote not in the text: ${n.quote}`);
    check(r.ending?.why?.trim(), 'no word on the ending');
    return `${notes.length} notes (${notes.map((n) => n.kind).join(', ')}), ending ${r.ending?.pull}`;
  });

  await step('character arcs from the text', async (check) => {
    const { bible } = await call('GET', `/books/${novel.id}`);
    if (!bible.characters.some((c) => /laurie/i.test(c.name)))
      await call('PATCH', `/books/${novel.id}/bible`, {
        characters: [...bible.characters, { name: 'Laurie', description: 'Of the council.' }],
      });
    const { result: r } = await job(`/books/${novel.id}/chapters/${chapters[1].id}/arcs`, { model: MODEL });
    const steps = r.steps ?? [];
    check(steps.length >= 1, 'no one read');
    check(
      steps.some((x) => /jo|laurie/i.test(x.name)),
      `not Jo or Laurie: ${JSON.stringify(steps)}`,
    );
    for (const x of steps) check(council.includes(x.quote), `a quote not in the text: ${x.quote}`);
    return steps.map((x) => `${x.name}: ${x.stands}`).join(' | ');
  });

  await step('three versions of a line', async (check) => {
    const line = 'Jo laughed at him.';
    const start = council.indexOf(line);
    const r = await call('POST', `/books/${novel.id}/write/versions`, {
      model: MODEL,
      chapterId: chapters[1].id,
      start,
      end: start + line.length,
      instruction: '',
    });
    const v = r.versions ?? [];
    check(v.length >= 2, `${v.length} versions`);
    check(!v.some((x) => x.trim() === line), 'a version is the line itself');
    check(
      !v.some((x) => x.includes('Laurie came at noon') || x.includes('She showed him the letters, all eleven')),
      'a version repeats the text around it',
    );
    check(
      v.every((x) => x.split(/\s+/).length <= 40),
      `a version runs on: ${JSON.stringify(v)}`,
    );
    return v.join(' / ');
  });

  // A note on one phrase changes one sentence: the app keeps the first
  // paragraph, which should be about the sentence's length.
  await step('revise a sentence from a prose note', async (check) => {
    const line = 'They sat without speaking until the lamp needed lighting, and he stayed to help her wind it.';
    const start = council.indexOf(line);
    const r = await fetch(`${base}/books/${novel.id}/write`, {
      method: 'POST',
      headers: { 'content-type': 'application/json' },
      body: JSON.stringify({
        model: MODEL,
        chapterId: chapters[1].id,
        action: 'revise',
        start,
        end: start + line.length,
        instruction: '',
        notes:
          '“without speaking” is a phrase I use too often. Say the same thing another way.\nChange only that; keep the rest of the sentence as it is.',
      }),
    });
    const lines = (await r.text())
      .trim()
      .split('\n')
      .map((l) => JSON.parse(l));
    const error = lines.find((l) => l.error);
    check(!error, error?.error);
    const text = lines
      .map((l) => l.message?.content ?? '')
      .join('')
      .trim();
    const first = text.split(/\n\s*\n/)[0];
    const words = (t) => t.split(/\s+/).filter(Boolean).length;
    check(words(first) <= 2 * words(line), `the revision runs on: ${JSON.stringify(text)}`);
    check(words(text) <= 4 * words(line), `${words(text)} words came back for ${words(line)}`);
    check(!/without speaking/i.test(first), `the phrase is still there: ${first}`);
    return first;
  });

  await step('warming: the first continuation starts sooner', async (check) => {
    const ch = chapters[1].id;
    const t = Date.now();
    const w = await call('POST', `/books/${novel.id}/warm`, { model: MODEL, chapterId: ch });
    check(w.ok, JSON.stringify(w));
    const warmed = Date.now() - t;
    const began = Date.now();
    const r = await fetch(`${base}/books/${novel.id}/write`, {
      method: 'POST',
      headers: { 'content-type': 'application/json' },
      body: JSON.stringify({ model: MODEL, chapterId: ch, action: 'continue', instruction: '' }),
    });
    // Time to the first words of prose, then let the rest go.
    const reader = r.body.getReader();
    const dec = new TextDecoder();
    let first = 0;
    let buf = '';
    while (!first) {
      const { done, value } = await reader.read();
      if (done) break;
      buf += dec.decode(value, { stream: true });
      if (/"content":"[^"]+/.test(buf)) first = Date.now() - began;
    }
    await reader.cancel();
    check(first > 0, 'no words came');
    check(first < 20_000, `the first words took ${first}ms`);
    return `warmed in ${(warmed / 1000).toFixed(1)}s, first words ${(first / 1000).toFixed(1)}s after`;
  });

  await step('an unchanged chapter is not read again', async (check) => {
    const began = Date.now();
    const { stages, result: r } = await job(`/books/${novel.id}/chapters/${chapters[1].id}/critique`, { model: MODEL });
    check(r.cached === true, 'read again');
    check(!stages.length, `it worked: ${stages.join(', ')}`);
    return `${Date.now() - began}ms`;
  });

  await step('what if: three directions from here', async (check) => {
    const r = await call('POST', `/books/${novel.id}/what-if`, { model: MODEL, chapterId: chapters[1].id });
    const d = r.directions ?? [];
    check(d.length >= 2, `${d.length} directions`);
    for (const x of d) check(x.title?.trim() && x.what?.trim().split(/\s+/).length >= 6, `a thin direction: ${JSON.stringify(x)}`);
    for (const x of d) check(!/[”"]\s*[“{}\],]/.test(x.what), `JSON left in a direction: ${x.what.slice(-120)}`);
    check(new Set(d.map((x) => x.title.toLowerCase())).size === d.length, 'the same title twice');
    check(
      d.some((x) => /jo|laurie|brother|letter|council|light/i.test(`${x.title} ${x.what}`)),
      `nothing from the story: ${JSON.stringify(d)}`,
    );
    return d.map((x) => x.title).join(' / ');
  });

  await step('dialogue: catch a line out of voice', async (check) => {
    const { bible } = await call('GET', `/books/${novel.id}`);
    const voiced = (name, voice) => {
      const c = bible.characters.find((x) => new RegExp(name, 'i').test(x.name));
      if (c) c.voice = voice;
      else bible.characters.push({ name, description: 'Of the town.', voice });
    };
    voiced('Jo', 'Blunt and plain: short sentences, few words, never formal or flowery.');
    voiced('Laurie', 'Gentle and hesitant; apologises often.');
    await call('PATCH', `/books/${novel.id}/bible`, { characters: bible.characters });
    const text = [
      'Laurie stood in the doorway, dripping. “I’m sorry. I didn’t know where else to go,” he said.',
      '“Sit,” Jo said. “Eat.”',
      '“The council, I fear, is a convocation of the most perfidious and venal souls ever to disgrace this blessed coast,” Jo said, pouring the tea.',
      '“I know,” Laurie said. “I’m sorry. I should have told you.”',
    ].join('\n\n');
    await call('PUT', `/books/${novel.id}/chapters/${chapters[3].id}`, { content: text });
    const { result: r } = await job(`/books/${novel.id}/chapters/${chapters[3].id}/voices`, { model: MODEL });
    const slips = r.slips ?? [];
    check(
      slips.some((s) => /convocation/.test(s.quote)),
      `missed the flowery line: ${JSON.stringify(slips)}`,
    );
    check(!slips.some((s) => /^Sit|Eat|I know/.test(s.quote)), `a line that fits: ${JSON.stringify(slips)}`);
    return `${slips.length} of ${r.lines} lines: ${slips.map((s) => `${s.speaker}: ${s.why}`).join(' | ')}`;
  });

  await step('names for someone new', async (check) => {
    const { bible } = await call('GET', `/books/${novel.id}`);
    const taken = [...bible.characters, ...bible.locations].map((e) => e.name.toLowerCase());
    const r = await call('POST', `/books/${novel.id}/names`, { model: MODEL, kind: 'character', for: 'the new coachman' });
    const names = r.names ?? [];
    check(names.length >= 6, `${names.length} names`);
    check(!names.some((n) => taken.includes(n.toLowerCase())), `a name the book has: ${names.join(', ')}`);
    const initials = new Set(taken.map((t) => t[0]));
    const same = names.filter((n) => initials.has(n[0].toLowerCase()));
    return `${names.join(', ')} (${same.length} share a first letter with the cast)`;
  });

  await step('a submission kit from the outline', async (check) => {
    const { stages, result: r } = await job(`/books/${novel.id}/kit`, { model: MODEL });
    check(stages.includes('checking'), `not checked: ${stages.join(', ')}`);
    const piece = (p) => r.pieces?.find((x) => x.piece === p);
    const words = (p) => piece(p)?.text.trim().split(/\s+/).length ?? 0;
    check(words('synopsis') >= 200 && words('synopsis') <= 900, `a synopsis of ${words('synopsis')} words`);
    check(words('blurb') >= 50 && words('blurb') <= 300, `a blurb of ${words('blurb')} words`);
    check(words('query') >= 100, `a query of ${words('query')} words`);
    check(/jo/i.test(piece('synopsis')?.text ?? ''), 'the synopsis never names Jo');
    const strangers = r.pieces.flatMap((p) => p.strangers);
    const issues = r.pieces.flatMap((p) => p.issues);
    return `${words('synopsis')}/${words('blurb')}/${words('query')} words; strangers: ${strangers.join(', ') || 'none'}; issues: ${issues.length}`;
  });

  await step("learn the author's voice", async (check) => {
    // About 550 words in one voice: short sentences, weather, few adverbs.
    const voice = [
      'The fog came in before noon. It came the way it always did, low and grey, over the shingle and up the steps of the light.',
      'Jo watched it from the gallery. She did not light the lamp. Not yet. The council paid for oil by the barrel, and the barrels were few.',
      'Below her the town went on as if nothing had happened. Smoke rose from the bakery. A dog barked twice and stopped. Somebody was hammering a roof.',
      '“You’ll catch your death up there,” Beth called from the yard.',
      '“Then I’ll catch it,” Jo said.',
      'Beth laughed, but not much. She had brought bread, wrapped in a cloth that smelled of the oven, and she set it on the bottom step and did not come up.',
      'That was how it was between them now. Bread on the step. A word or two. Nothing about the letters.',
      'Jo went down when the fog thickened. The stairs were cold under her hand. She counted them, as she had counted them as a girl: ninety-one, and the last one loose.',
      'In the keeper’s room she lit the stove and sat by it with the bread in her lap. She did not eat. She thought about the brass key, and where it might be, and who might have it.',
      'Her father had kept it on a nail by the door. Everyone knew that. Everyone in the town had seen it there, hanging, catching the light from the window.',
      'Now the nail was bare. Three days bare.',
      'She had asked Laurie. He had looked at the nail and then at her and said he did not know. He was a poor liar. He always had been. When they were children he had lied about the gull’s egg, and his ears had gone red, and they had gone red again on Tuesday.',
      'The fog pressed at the window. Somewhere out on the water a bell was ringing, slow, the way the bell rang when the tide turned over the reef.',
      'Jo got up. She put on her father’s coat, which was too big, and her own boots, which were not. She took the lantern from its hook.',
      'The path to the garret ran along the cliff, then down through the gorse. In the fog it was a path of sound: the sea on the left, the gorse on the right, her own breath in front.',
      'At the bottom she stopped. There was a light on in the postmaster’s hut. There was never a light on in the postmaster’s hut, not since the old man died, not since the council had stopped paying anyone to sit in it.',
      'She put the lantern down on the wall. She went the rest of the way in the dark.',
      'Through the glass she saw Beth. Beth at the table, with a ledger open, and beside the ledger, catching what little light there was, the key.',
      'Jo did not knock. She stood in the fog and watched her sister read, and turn a page, and read, and she felt the cold come up through her boots and settle in her, the way the fog settled on the garret, and stay.',
    ].join('\n\n');
    await call('PUT', `/books/${novel.id}/chapters/${chapters[0].id}`, { content: voice });
    const { result: r } = await job(`/books/${novel.id}/voice`, { model: MODEL });
    check(r.rules?.length >= 3, `${r.rules?.length} rules`);
    const shown = r.rules.filter((x) => x.example).length;
    check(shown >= 2, `only ${shown} rules shown by an example from the text`);
    // Examples come from passages across the book, so look in every chapter,
    // as the server does: ignoring case, spacing and curly versus straight quotes.
    const plain = (t) => t.toLowerCase().replace(/[“”]/g, '"').replace(/[‘’]/g, "'").replace(/\s+/g, ' ');
    const { outline } = await call('GET', `/books/${novel.id}`);
    const book = plain(outline.chapters.map((c) => c.content).join('\n\n'));
    const quoteless = (t) => plain(t).replace(/["']/g, '');
    for (const x of r.rules)
      if (x.example)
        check(
          book.includes(plain(x.example)) || quoteless(book).includes(quoteless(x.example)),
          `an example not in the book: ${x.example}`,
        );
    return `${r.rules.length} rules, ${shown} with examples: ${r.rules
      .map((x) => x.rule)
      .join(' / ')
      .slice(0, 220)}`;
  });

  // Fan fiction: a book where Snape lives, and a chapter that slides back to canon.
  const fanfic = await call('POST', '/books', { title: 'Live check (fan fiction)', premise: 'Snape lives.', kind: 'novel' });
  const [ffChapter] = (await call('PUT', `/books/${fanfic.id}/outline`, { chapters: [{ title: 'Autumn' }] })).chapters;
  await call('PATCH', `/books/${fanfic.id}/bible`, {
    fandom: 'Harry Potter',
    divergence: 'Snape is alive and teaches at Hogwarts.',
    wiki: 'harrypotter.fandom.com',
    characters: [
      {
        name: 'Severus Snape',
        description: 'Potions master, sharp and private.',
        divergence: 'Alive; teaches Defence Against the Dark Arts.',
      },
    ],
  });

  await step('fan fiction: catch a slide back to canon', async (check) => {
    const drift = 'Harry came back to Hogwarts in the autumn. He stood a long time at Snape’s grave by the lake, and laid the lilies down.';
    await call('PUT', `/books/${fanfic.id}/chapters/${ffChapter.id}`, { content: drift });
    const { result: r } = await job(`/books/${fanfic.id}/chapters/${ffChapter.id}/continuity`, { model: MODEL });
    check(
      r.issues?.some((i) => /grave/i.test(i.quote)),
      `missed Snape's grave: ${JSON.stringify(r.issues)}`,
    );
    return `${r.issues.length} issue${r.issues.length === 1 ? '' : 's'}`;
  });

  await step('point of view: catch a slip, not a look', async (check) => {
    const pov = await call('POST', '/books', { title: 'Live check (point of view)', premise: 'x', kind: 'novel' });
    const [c] = (await call('PUT', `/books/${pov.id}/outline`, { chapters: [{ title: 'The Light', pov: 'Jo' }] })).chapters;
    await call('PATCH', `/books/${pov.id}/bible`, {
      characters: [
        { name: 'Jo', description: 'Lighthouse keeper.' },
        { name: 'Laurie', description: 'Postmaster.' },
      ],
    });
    const run = async (text) => {
      await call('PUT', `/books/${pov.id}/chapters/${c.id}`, { content: text });
      return (await job(`/books/${pov.id}/chapters/${c.id}/continuity`, { model: MODEL })).result.issues;
    };
    const slip = await run(
      'Jo lit the lamp. Behind her, Laurie felt a cold shame he had never admitted to anyone, and he wished he had never come.',
    );
    check(
      slip.some((i) => /shame|wished/.test(i.quote)),
      `missed Laurie's feelings: ${JSON.stringify(slip)}`,
    );
    const shown = await run('Jo lit the lamp. Behind her, Laurie looked at the floor, his face red, and said nothing for a long time.');
    check(!shown.length, `flagged what Jo could see: ${JSON.stringify(shown)}`);
    return `slip ${slip.length}, shown ${shown.length}`;
  });

  await step('import a character from a wiki', async (check) => {
    const { results: found } = await call('GET', `/wiki/search?wiki=harrypotter.fandom.com&q=${encodeURIComponent('Severus Snape')}`);
    check(
      found.some((r) => r.title === 'Severus Snape'),
      `search didn't find him: ${JSON.stringify(found).slice(0, 200)}`,
    );
    const { result: r } = await job(`/books/${fanfic.id}/wiki/read`, {
      wiki: 'harrypotter.fandom.com',
      title: 'Severus Snape',
      kind: 'character',
      model: MODEL,
    });
    const p = r.proposal;
    check(p?.existing, 'not matched to the bible’s Severus Snape');
    check(p?.link?.includes('/wiki/Severus_Snape'), `no source link: ${p?.link}`);
    const read = (p?.facts ?? []).filter((f) => f.source !== 'From the infobox');
    check(read.length >= 3, `only ${read.length} facts read from the page`);
    for (const f of read) check(!f.fact.startsWith('...'), `a fact without its subject: ${f.fact}`);
    check((p?.relationships?.length ?? 0) >= 1, `no relationships: ${JSON.stringify(p?.relationships)}`);
    // His infobox fills his own fields: his parents as relationships (past a
    // maiden name), his look, his other names.
    const rel = (who) => p?.relationships?.find((x) => x.with === who)?.is ?? '';
    check(/father/.test(rel('Tobias Snape')) && /mother/.test(rel('Eileen Snape')), `parents: ${JSON.stringify(p?.relationships)}`);
    check(/black/i.test(p?.look ?? ''), `no look: ${p?.look}`);
    check(p?.aliases?.includes('Half-Blood Prince'), `aliases: ${JSON.stringify(p?.aliases)}`);
    check(p?.lines?.length, 'no lines he says');
    // Take it all, for the next step.
    await call('PATCH', `/books/${fanfic.id}/bible`, {
      characters: [
        {
          name: 'Severus Snape',
          description: `${p.before} ${p.facts.map((f) => f.fact).join(' ')}`,
          divergence: 'Alive; teaches Defence Against the Dark Arts.',
        },
      ],
    });
    return `${p?.facts.length ?? 0} facts (${read.length} from the text), ${p?.relationships?.length ?? 0} relationships, ${p?.lines?.length ?? 0} lines`;
  });

  await step('tidy a long entry', async (check) => {
    const { result: r } = await job(`/books/${fanfic.id}/bible/tidy`, { kind: 'character', name: 'Severus Snape', model: MODEL });
    check(r.after.length < r.before.length, 'not shorter');
    check(/snape|potions/i.test(r.after), `lost who he is: ${r.after.slice(0, 120)}`);
    return `${r.before.length} → ${r.after.length} characters${r.dropped.length ? `, dropped ${r.dropped.slice(0, 4).join(', ')}` : ''}`;
  });

  await step('fold a chapter into memory', async (check) => {
    const r = await call('POST', `/books/${novel.id}/summary`, { model: MODEL, chapterId: chapters[0].id });
    check(r.runningSummary?.trim(), 'an empty summary');
  });

  await step('design the pages', async (check) => {
    const r = await call('POST', `/books/${novel.id}/design/suggest`, { model: MODEL, brief: 'salt-worn, a little old-fashioned' });
    check(r.rationale?.trim(), 'no rationale');
    check(r.design?.preset === 'custom', 'the design was not applied');
    return `${r.design.type.fontId}, ${r.design.trim.id}`;
  });

  await step('model report card', async (check) => {
    const { result: r } = await job('/models/report', { model: MODEL });
    const c = r.report;
    check(c.reading.ok, `reading: ${c.reading.note}`);
    check(c.writing.ok, `writing: ${c.writing.note}`);
    return ['checking', 'reading', 'writing'].map((k) => `${k} ${c[k].ok ? 'ok' : 'no'} (${c[k].note})`).join('; ');
  });

  const picture = await call('POST', '/books', {
    title: 'Live check (picture)',
    kind: 'picture',
    ageBand: 'picture',
    premise: 'A small rabbit who squeezes under the gate learns that the garden is full of danger.',
  });
  await step('interview (picture book)', (check) =>
    interview(
      picture.id,
      ['Peter, a small rabbit in a blue jacket, very brave until the gate shuts.', 'A sparrow, a cat and his cousin all help him.'],
      check,
    ),
  );
  await step('plan the spreads', async (check) => {
    const { result } = await job(`/books/${picture.id}/plan/build`, { model: MODEL });
    const spreads = result.book.outline.chapters;
    check(spreads.length >= 8, `only ${spreads.length} spreads`);
    check(result.book.outline.acts.length === 1, `${result.book.outline.acts.length} acts in a picture book`);
    for (const s of spreads) check(cleanTitle(s.title), `a broken spread title: ${JSON.stringify(s.title)}`);
    check(
      spreads.some((s) => s.content?.trim()),
      'no words written on any spread',
    );
    return `${spreads.length} spreads${result.refrain ? `, refrain “${result.refrain}”` : ''}`;
  });

  // A book in Greek: the prompts stay in English and say what to write in.
  // Small models drift back to English, so every answer is measured.
  const greekShare = (s) => {
    const letters = s.match(/\p{L}/gu) ?? [];
    return letters.length ? letters.filter((c) => /\p{Script=Greek}/u.test(c)).length / letters.length : 0;
  };
  const greek = await call('POST', '/books', {
    title: 'Ο φάρος',
    kind: 'novel',
    genre: 'λογοτεχνία',
    language: 'el',
    premise: 'Μια φύλακας φάρου σε μια βουλιαγμένη ακτή βρίσκει γράμματα από τη χαμένη αδελφή της μέσα σε μπουκάλια.',
  });
  await step('a book in Greek: the interview asks in Greek', async (check) => {
    const q = await call('POST', `/books/${greek.id}/plan/next-question`, { model: MODEL });
    check(greekShare(q.question ?? '') > 0.8, `not in Greek: ${q.question}`);
    return q.question;
  });
  const { outline: gOutline } = await call('GET', `/books/${greek.id}`);
  gOutline.chapters = [{ id: 'ch-gr-1', title: 'Το πρώτο μπουκάλι', summary: 'Η Τζο βρίσκει το πρώτο γράμμα.' }];
  await call('PUT', `/books/${greek.id}/outline`, gOutline);
  await call('PUT', `/books/${greek.id}/chapters/ch-gr-1`, {
    content: 'Το μπουκάλι ήρθε με την πρωινή παλίρροια, πράσινο γυαλί γεμάτο φύκια. Η Τζο γονάτισε στην υγρή άμμο.',
  });
  await step('a book in Greek: a continuation in Greek', async (check) => {
    const r = await fetch(`${base}/books/${greek.id}/write`, {
      method: 'POST',
      headers: { 'content-type': 'application/json' },
      body: JSON.stringify({ model: MODEL, chapterId: 'ch-gr-1', action: 'continue', instruction: '' }),
    });
    const text = (await r.text())
      .trim()
      .split('\n')
      .map((l) => JSON.parse(l).message?.content ?? '')
      .join('');
    check(text.trim().split(/\s+/).length > 20, `only ${text.trim().length} characters came back`);
    const kept = continuationClean(
      text,
      'Το μπουκάλι ήρθε με την πρωινή παλίρροια, πράσινο γυαλί γεμάτο φύκια. Η Τζο γονάτισε στην υγρή άμμο.',
    );
    check(!kept.includes('γυαλί γεμάτο φύκια'), `it repeats the text before it: ${kept.slice(0, 120)}`);
    check(greekShare(kept) > 0.9, `${Math.round(greekShare(kept) * 100)}% Greek: ${kept.slice(0, 120)}`);
    const cut = kept.length < text.trim().length ? ', its copy of the text before cut' : '';
    return `${Math.round(greekShare(kept) * 100)}% Greek${cut}: ${kept.slice(0, 80)}`;
  });
  await step('a book in Greek: what if, in Greek JSON', async (check) => {
    const r = await call('POST', `/books/${greek.id}/what-if`, { model: MODEL, chapterId: 'ch-gr-1' });
    const d = r.directions ?? [];
    check(d.length >= 2, `${d.length} directions`);
    for (const x of d) check(!/[”"]\s*[“{}\],]/.test(x.what), `JSON left in a direction: ${x.what.slice(-120)}`);
    const all = d.map((x) => `${x.title} ${x.what}`).join(' ');
    check(greekShare(all) > 0.9, `${Math.round(greekShare(all) * 100)}% Greek: ${all.slice(0, 120)}`);
    return d.map((x) => x.title).join(' / ');
  });
} catch (e) {
  console.error(`\n${e.message}`);
  failed++;
} finally {
  stop();
}

const total = results.reduce((n, r) => n + r.ms, 0);
console.log(`\n${results.length} steps, ${failed} with problems, ${(total / 1000).toFixed(0)}s in all.`);
process.exit(failed ? 1 : 0);
