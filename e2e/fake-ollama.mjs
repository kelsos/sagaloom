// A stand-in Ollama for end-to-end tests. It speaks just enough of the API
// (/api/tags, /api/chat streaming and JSON) to drive every flow, answering
// from canned replies keyed off the prompt, and records each chat request so
// tests can check what Sagaloom actually sent to the model.
//
//   GET  /__requests   the recorded /api/chat bodies
//   GET  /__warmed     the warm-ups (one token asked for), kept apart so
//                      they don't shift what the other tests count
//   POST /__reset      clear the records and the question counter
//
// The model "broken:1b" answers every chat with Ollama's model-not-found
// error, for testing how failures reach the UI.
import http from 'node:http';

const PORT = Number(process.env.FAKE_OLLAMA_PORT ?? 11555);
export const STREAMED = 'The tide came in sideways that morning, carrying the smell of ink and something older.';

let questions = 0;

/**
 * An interview turn: the latest answer noted under the area its question
 * asked about (nothing for "Not sure"), said back, and a question about the
 * first open area with two answers to pick.
 */
const ASKS = ['what matters most here?', 'which way would you lean, if you had to pick?', 'what would surprise you about it?'];
function interviewTurn(text) {
  const open = text.match(/about an open area: ([^.]+)\./)?.[1].split(', ') ?? ['hero'];
  const asked = [...text.matchAll(/^YOU \[(\w+)\]:/gm)].at(-1)?.[1];
  const latest = text.match(/^AUTHOR \(latest answer\): (.*)$/m)?.[1];
  const shrug = !latest || /not sure/i.test(latest);
  const fact = latest === 'You decide.' ? `Chosen for the author: the first answer offered.` : latest;
  const noted = shrug || !asked ? [] : [{ area: asked, fact }];
  const area = open.find((a) => !noted.some((n) => n.area === a)) ?? open[0];
  // Worded afresh each time an area comes back, as a real model would: the
  // server sends back a question it has already asked.
  const times = [...text.matchAll(new RegExp(`^YOU \\[${area}\\]:`, 'gm'))].length;
  questions++;
  return {
    noted,
    readBack: noted.length ? `So: ${fact}` : '',
    question: `Question ${questions} about ${area}: ${ASKS[times % ASKS.length]}`,
    area,
    options: [`An answer about ${area}`, `Another answer about ${area}`],
  };
}
let requests = [];
let warmed = [];

const outline = {
  synopsis: 'A young writer learns her stories come true, and must choose between her sister and the truth.',
  acts: [
    { n: 1, title: 'The Cover' },
    { n: 2, title: 'The Discrepancy' },
    { n: 3, title: 'The Gauntlet' },
    { n: 4, title: 'The True Map' },
  ],
  chapters: [
    'Playing Pilgrims',
    'Little Women',
    'Sister Tide',
    'A Missing Garret',
    'The Club Hearing',
    'A Merry Christmas',
    'Burning the Atlas',
    'The Laurence Boy',
  ].map((title, i) => ({
    title: `${i + 1}. ${title}`,
    summary: `Part ${i + 1}: the coast answers.`,
    beats: ['Jo arrives', 'A choice is made'],
    act: Math.floor(i / 2) + 1,
  })),
};

const bible = {
  characters: [
    { name: 'Jo March', role: 'protagonist', description: 'A writer of plays.', arc: 'From hiding to telling.' },
    { name: 'Beth March', role: 'supporting', description: 'Her sister.' },
  ],
  locations: [{ name: 'Concord', description: 'A garret town that keeps moving.' }],
  lore: [],
  themes: ['truth', 'family'],
  styleGuide: 'Spare, salt-bitten prose.',
};

const spreads = {
  refrain: 'Not yet!',
  synopsis: 'A bear checks under the bed.',
  spreads: Array.from({ length: 8 }, (_, i) => ({
    title: `Spread ${i + 1}`,
    text: `Peter looks. Not yet! (${i + 1})`,
    art: `Peter by the gate, ${i + 1}`,
  })),
};

/** The JSON a planning prompt asks for, chosen by what the prompt contains. */
/**
 * A character chat's reply: a whole draft under the headings, older when
 * the author's latest turn asks for it. Null for any other stream.
 */
/** A story brief: a darker ending when the latest turn asks for one. */
function storyBrief(body) {
  if (!body.messages[0]?.content.startsWith('You are a story developer')) return null;
  const darker = /darker/i.test(body.messages.at(-1).content);
  return [
    'Logline: A lighthouse keeper reads letters from a drowned town and must choose between the light and the truth.',
    'Premise: Jo March keeps the last light on a dying coast. When letters from the drowned start washing in, she has to decide whether to tell the council who sank the town.',
    'The story: Jo finds the first bottle at low tide. The letters name the club. She hides them, then cannot.',
    'In the end she reads them aloud in the council hall.',
    'Main characters:',
    'Jo March: wants the light kept; stands in her way: the club',
    'Central conflict: Jo against the club that drowned the town.',
    darker ? 'Ending: The light goes dark, and Jo goes with it.' : 'Ending: The light stays lit, and the club falls.',
    'Themes and tone: Grief and duty; quiet, salt-worn.',
    '',
    'Should Beth know about the letters?',
  ].join('\n');
}

function characterDraft(body) {
  if (body.messages[0]?.content.startsWith('Create a place for my novel'))
    return [
      "Name: St Bride's",
      'Kind: a drowned chapel',
      'Description: Under the bay since the flood took the old town.',
      'Senses: Green light through the water; a bell at low tide.',
      'Details:',
      'a bell rope',
      'pews furred with weed',
      'People:',
      'Jo: where her mother is buried',
      '',
      'Should anyone still go there?',
    ].join('\n');
  if (!body.messages[0]?.content.startsWith('Create a character for my novel')) return null;
  const last = body.messages.at(-1).content;
  const age = /older/i.test(last) ? 'in her fifties' : 'in her thirties';
  return [
    'Name: Sallie Gardiner',
    'Role: a smuggler who owes the club',
    `Description: A garret smuggler ${age}, sharp and tired. She wants out of the club's debt and fears the sea.`,
    'Look: Salt-grey coat, a scar through one eyebrow.',
    'Voice: Clipped and dry; never says please.',
    'Lines:',
    '"Not tonight."',
    '"Pay me first."',
    'Arc: From owing everyone to owing no one.',
    'Relationships:',
    'Jo: owes her a favour',
    '',
    'Should she know about the letters?',
  ].join('\n');
}

function reply(body) {
  const text = body.messages.map((m) => m.content).join('\n');
  // A suggestion fixed with notes: one change, cutting the draft's last clause.
  if (body.format?.properties?.changes) {
    const draft = text.match(/# THE DRAFT\n([\s\S]*?)\n\n# THE AUTHOR'S NOTES/)?.[1] ?? '';
    const clause = draft.match(/(, [^,]+)[.!?]$/)?.[1];
    return { changes: clause ? [{ find: clause, replace: '' }] : [] };
  }
  // A place draft read into bible fields.
  if (text.includes('Fill the story-bible entry for this place'))
    return {
      name: "St Bride's",
      kind: 'a drowned chapel',
      description: 'Under the bay since the flood took the old town.',
      senses: 'Green light through the water; a bell at low tide.',
      details: ['a bell rope', 'pews furred with weed'],
      people: [{ with: 'Jo', is: 'where her mother is buried' }],
    };
  // A character draft read into bible fields: from its own headings.
  if (text.includes('Fill the story-bible entry for this character')) {
    // The latest draft: the last one quoted.
    const quoted = text.split('"""').filter((_, i) => i % 2);
    const draft = quoted.at(-1) ?? '';
    const field = (h) => draft.match(new RegExp(`^${h}: (.*)$`, 'm'))?.[1] ?? '';
    return {
      name: field('Name'),
      role: field('Role'),
      description: field('Description'),
      look: field('Look'),
      voice: field('Voice'),
      lines: [...draft.matchAll(/^"(.+)"$/gm)].map((m) => m[1]),
      arc: field('Arc'),
      relationships: [{ with: 'Jo', is: 'owes her a favour' }],
    };
  }
  // Asked with a rewrite's whole prompt, so first: it holds the chapter.
  if (text.includes('Rewrite the passage three different ways'))
    return { versions: ['The pen went into the ink.', 'Jo wet the nib.', 'She inked the pen and waited.'] };
  // Asked with a continuation's whole prompt, so first: it holds the chapter.
  if (text.includes('Offer three different directions'))
    return {
      directions: [
        { title: 'The map was never wrong', what: 'Beth redrew it. Jo finds her hand in the margins.' },
        { title: 'The club comes early', what: 'They arrive before the tide turns, and Jo has nothing to show them.' },
        { title: 'Concord moves again', what: 'The garret slides a mile north overnight, and someone saw her do it.' },
      ],
    };
  // Who says each line, and then, line by line, whether it sounds like them:
  // the ornate one doesn't sound like Jo.
  if (text.includes("THE CHAPTER'S DIALOGUE, paragraph by paragraph")) {
    const lines = [...text.matchAll(/^\[(\d+)\] /gm)].map((m) => Number(m[1]));
    return { lines: lines.map((n) => ({ line: n, speaker: 'Jo March' })) };
  }
  if (text.includes('TALKS:'))
    return /benediction/.test(text) ? { heard: 'ornate and formal', soundsLikeThem: false } : { heard: 'plain', soundsLikeThem: true };
  if (text.includes('Write a one-page synopsis'))
    return {
      text: 'Jo March writes plays in Concord until her sister Beth finds the truth. With help from Brooke, she burns the manuscript.',
    };
  if (text.includes('Write a back-cover blurb'))
    return { text: 'Every map Jo draws comes true. What happens when she draws her way home?' };
  if (text.includes('Write a query letter')) return { text: 'Jo March has one night to save the family. [comparable titles]' };
  if (text.includes('Suggest twelve names')) return { names: ['Joy Holt', 'Tobiah Wren', 'Ysolde Carr', 'Betty Dunmore', 'Corrin Bale'] };
  if (text.includes('"readBack":"..."')) return interviewTurn(text);
  if (text.includes('Build the story bible')) return bible;
  if (text.includes('for a writer who will carry the story on')) return { summary: 'Jo wrote a play; the play came true. Beth noticed.' };
  if (text.includes('WHAT TO CHANGE'))
    return { ...outline, chapters: [...outline.chapters, { title: 'Coda', summary: 'After.', beats: [], act: 4 }] };
  if (text.includes('Lay out this picture book')) return spreads;
  if (text.includes('"synopsis":"..."')) return outline;
  if (text.includes('WHAT THIS CHAPTER ADDS TO THE BIBLE'))
    // The seeded chapter's sentences: [1] Jo dipped the pen. [2] The garret 😀 was colder than the club had promised.
    return {
      sentences: [
        {
          n: 1,
          facts: [
            // Not in the text's words, so it's dropped as made up.
            { about: 'Jo', kind: 'character', fact: 'Jo is a duchess.' },
            // Something that happens here, so true from this chapter on.
            { about: 'Jo', kind: 'character', fact: 'Jo dipped the pen.', change: true },
            { about: 'Ink', kind: 'rule', fact: 'The pen dipped in ink.' },
            // No proper name, so it's dropped.
            { about: 'the pen', kind: 'location', fact: 'Jo dipped the pen.' },
          ],
        },
        {
          n: 2,
          facts: [
            { about: 'Jo', kind: 'character', fact: 'The club had promised Jo the garret.' },
            { about: 'Laurie', kind: 'character', fact: 'Laurie found the garret colder than promised.' },
          ],
        },
      ],
      events: [{ when: 'Dawn', what: 'The garret freezes over.' }],
    };
  if (text.includes('Which of these threads does this chapter really touch'))
    // The seeded chapter: [1] Jo dipped the pen. [2] The garret 😀 was colder than the club had promised.
    return {
      touches: [
        { thread: 1, role: 'advance', sentence: 2 },
        // Once per thread, and only real threads and sentences.
        { thread: 1, role: 'payoff', sentence: 1 },
        { thread: 9, role: 'setup', sentence: 1 },
        { thread: 2, role: 'setup', sentence: 40 },
      ],
    };
  if (text.includes('List the plot threads'))
    // The seeded outline: [1] Playing Pilgrims [2] A Merry Christmas [3] The Laurence Boy.
    return {
      threads: [
        {
          name: 'The stolen ledger',
          note: 'Who took it?',
          chapters: [
            { n: 1, role: 'setup' },
            { n: 3, role: 'payoff' },
          ],
        },
        // Only one chapter, or chapters that aren't there: dropped.
        { name: 'A passing storm', note: '', chapters: [{ n: 2, role: 'setup' }] },
        {
          name: 'A ghost',
          note: '',
          chapters: [
            { n: 1, role: 'setup' },
            { n: 9, role: 'payoff' },
          ],
        },
      ],
    };
  // Asked before the facts: this prompt starts the same way.
  if (text.includes('what it says about the people in their life')) return { relationships: [{ n: 1, is: 'her younger sister' }] };
  if (text.includes('From the wiki page about Beth March'))
    return {
      sentences: [
        { n: 1, facts: ['Beth March is the archivist of Concord.'] },
        { n: 2, facts: ['Beth March keeps every chart the town has lost.'] },
      ],
      voice: '',
    };
  if (text.includes('From the wiki page about'))
    // [1] Jo March is a writer of plays in Concord. [2] She learned the trade from her mother. [3] She is stubborn and never lies to her sister. [4] She speaks rarely and plainly.
    return {
      sentences: [
        { n: 1, facts: ['Jo March is a writer of plays in Concord.', 'Jo March is a queen.'] },
        { n: 2, facts: ['Jo March learned the trade from her mother.'] },
        { n: 3, facts: ['Jo March is stubborn.'] },
      ],
      voice: 'Jo March speaks rarely and plainly.',
    };
  if (text.includes('built up fact by fact'))
    // Shorter, in the entry's own words, and without the year it was born.
    return { description: 'Jo March is a writer of plays in Concord. Her sister is Beth.' };
  if (text.includes('CHECK THIS CHAPTER AGAINST THE BIBLE'))
    return {
      facts: ['The garret never freezes.'],
      issues: [
        // Kept: real words, a real fact, and the check agrees.
        {
          quote: 'The garret 😀 was colder',
          contradicts: 'The story bible states that the garret never freezes.',
          problem: 'The garret never freezes.',
        },
        // Dropped: not in the text.
        { quote: 'a line that is not in the text', contradicts: 'The garret never freezes.', problem: 'Invented.' },
        // Dropped: the yes/no check disagrees.
        { quote: 'Jo dipped the pen', contradicts: 'The garret never freezes.', problem: 'A stretch.' },
        // Dropped: only says something is new.
        { quote: 'Jo dipped the pen', contradicts: 'The bible does not mention a pen.', problem: 'New detail.' },
        // No fact: a slip in the telling, asked about on its own when the chapter has a point of view.
        { quote: 'Laurie felt ashamed of the lie.', contradicts: '', problem: 'Inside Laurie.' },
      ],
    };
  if (text.includes('This chapter is told from inside'))
    return /SENTENCE: "[^"]*felt/.test(text) ? { innerWords: 'felt ashamed', whose: 'Laurie' } : { innerWords: '', whose: '' };
  if (text.includes('SENTENCE from the novel') && text.includes('canBothBeTrue'))
    return { sentenceSays: '…', factSays: '…', canBothBeTrue: !/SENTENCE from the novel: "[^"]*garret/.test(text) };
  if (text.includes('SENTENCE from the novel'))
    return { sentenceSays: '…', factSays: '…', contradiction: /SENTENCE from the novel: "[^"]*garret/.test(text) };
  if (text.includes('say in one sentence where they stand by its end'))
    return { characters: [{ name: 'Jo', stands: 'She knows the garret lied to her.', sentence: 2 }] };
  // The model report card: one wrong answer on checking, the rest right.
  if (text.includes('Does the sentence contradict the fact?')) return { contradiction: true };
  if (text.includes('List every named person and every named place'))
    return { people: [{ name: 'Laurie', fact: 'her friend' }], places: [{ name: 'Plumfield', fact: 'where he walked' }] };
  if (text.includes('Continue from here.'))
    return 'The wick took at last. She watched the flame climb and steady, and she turned to the window. '.repeat(5);
  if (text.includes("Describe this author's voice"))
    return {
      rules: [
        { rule: 'Short, plain sentences that land on a concrete noun.', example: 'Jo dipped the pen.' },
        { rule: 'Cold as a measure of trust.', example: 'colder than the club had promised' },
      ],
    };
  if (text.includes('Read this chapter as a keen reader'))
    return {
      notes: [
        { kind: 'works', sentence: 2, note: 'The cold garret lands; I can feel it.' },
        { kind: 'pacing', sentence: 1, note: 'A quiet start.' },
      ],
      ending: { pull: 'some', why: 'The club is a promise I want kept.' },
    };
  if (text.includes('THE CHAPTER AS IT IS NOW WRITTEN'))
    return { summary: 'Jo finds the garret colder than promised.', beats: ['She dips the pen', 'The garret is cold'] };
  if (text.includes('Set the pages of this book'))
    return {
      closestPreset: 'paperback',
      trim: '5x8',
      font: 'baskerville',
      size: 10.5,
      leading: 1.4,
      align: 'justify',
      indent: 1.2,
      spacing: 0,
      firstLine: 'raised',
      openerStyle: 'rule',
      numbering: 'words',
      ornament: '✦',
      sceneBreak: '⁂',
      runningHead: 'title',
      folio: 'bottom-outer',
      margins: { top: 0.6, bottom: 0.65, inner: 0.7, outer: 0.5 },
      tint: '#f6efe0',
      ink: '#26221c',
      accent: '#9a3b2c',
      texture: 'paper',
      rationale: 'Dense and quick, like a paperback read on a train.',
    };
  if (text.includes('Decide how this book looks'))
    return { style: 'soft watercolour', palette: ['ochre'], characters: [{ name: 'Peter', look: 'small, brown, blue jacket' }] };
  return {};
}

// A tiny MediaWiki, served at /wiki/api.php, for importing from a wiki.
const WIKI_PAGES = {
  'Jo March': `{{Character infobox
|image = Jo.png
|name = Jo March
|eyes = Grey
|family = *[[Beth March]] (sister)
}}
'''Jo March''' is a writer of plays in [[Concord]].<ref>Book 1</ref> She learned the trade from her mother.

==Biography==
A long plot history that is never read.

==Personality==
She is stubborn and never lies to her sister. She speaks rarely and plainly.

==Relationships==
===Beth March===
{{Dialogue a-b|Jo March|The coast moves. I don't.|Beth March|Then come home.}}
Beth is her younger sister, who stayed in Concord when Jo left.
===March family===
The family kept to itself for many long years.`,
  'Beth March': `'''Beth March''' is the archivist of [[Concord]]. She keeps every chart the town has lost.`,
};

function wiki(url) {
  const q = url.searchParams;
  if (q.get('list') === 'search')
    return {
      query: {
        search: [
          { title: 'Jo March', snippet: 'A <span class="searchmatch">writer</span> of plays' },
          { title: 'Beth March', snippet: 'The archivist' },
        ],
      },
    };
  if (q.get('prop') === 'info')
    return {
      query: { pages: [{ title: q.get('titles'), fullurl: `http://127.0.0.1:${PORT}/wiki/${q.get('titles').replaceAll(' ', '_')}` }] },
    };
  if (q.get('action') === 'parse') {
    const page = q.get('page');
    if (!WIKI_PAGES[page]) return { error: { code: 'missingtitle', info: "The page you specified doesn't exist." } };
    return { parse: { title: page, wikitext: WIKI_PAGES[page] } };
  }
  return { error: { code: 'badvalue', info: 'Unrecognised request.' } };
}

function send(res, status, body, type = 'application/json') {
  res.writeHead(status, { 'content-type': type });
  res.end(typeof body === 'string' ? body : JSON.stringify(body));
}

http
  .createServer((req, res) => {
    let data = '';
    req.on('data', (c) => (data += c));
    req.on('end', async () => {
      if (req.url.startsWith('/wiki/api.php')) return send(res, 200, wiki(new URL(req.url, 'http://x')));
      if (req.url === '/__requests') return send(res, 200, requests);
      if (req.url === '/__warmed') return send(res, 200, warmed);
      if (req.url === '/__reset') {
        requests = [];
        warmed = [];
        questions = 0;
        return send(res, 200, { ok: true });
      }
      if (req.url === '/api/tags') {
        return send(res, 200, {
          models: ['fake:1b', 'broken:1b', 'slow:1b', 'small:1b', 'thinker:1b', 'cutoff:1b', 'echo:1b', 'gemma4:e4b'].map((name) => ({
            name,
            size: 1,
            details: { family: 'fake' },
          })),
        });
      }
      // A model's own context length; `small:1b` has very little.
      if (req.url === '/api/show') {
        const { model } = JSON.parse(data);
        return send(res, 200, {
          model_info: { 'fake.context_length': model === 'small:1b' ? 6000 : 131072 },
          capabilities: model === 'thinker:1b' ? ['completion', 'thinking'] : ['completion'],
        });
      }
      // Installing a model: its download in four lines; `nope:1b` doesn't exist.
      if (req.url === '/api/pull') {
        const { model } = JSON.parse(data);
        if (model === 'nope:1b') return send(res, 200, { error: 'pull model manifest: file does not exist' });
        res.writeHead(200, { 'content-type': 'application/x-ndjson' });
        for (const l of [
          { status: 'pulling manifest' },
          { status: 'pulling 6a07', total: 4_000_000_000, completed: 2_000_000_000 },
          { status: 'pulling 6a07', total: 4_000_000_000, completed: 4_000_000_000 },
          { status: 'success' },
        ])
          res.write(`${JSON.stringify(l)}\n`);
        res.end();
        return;
      }
      if (req.url !== '/api/chat') return send(res, 404, { error: 'not found' });

      const body = JSON.parse(data);
      if (!body.stream && body.options?.num_predict === 1) {
        warmed.push(body);
        return send(res, 200, { message: { role: 'assistant', content: 'T' }, done: true, done_reason: 'length' });
      }
      requests.push(body);
      if (body.model === 'small:1b' && body.options?.num_ctx > 6000)
        return send(res, 500, { error: 'fake ollama: window beyond the model' });
      if (body.model === 'broken:1b') return send(res, 404, { error: 'model "broken:1b" not found, try pulling it first' });
      // A model that takes its time, and notes whether the caller hung up first.
      if (body.model === 'slow:1b') {
        res.on('close', () => (body.hungUp = !res.writableEnded));
        await new Promise((r) => setTimeout(r, 8000));
        if (res.destroyed) return;
      }
      if (!body.stream || body.format) {
        const answer = reply(body);
        // Like real Ollama with a schema in `format`, never answer outside it:
        // a canned reply missing a required field means the app and its
        // schemas have drifted, so fail loudly.
        const missing = typeof answer === 'string' ? [] : (body.format?.required ?? []).filter((k) => !(k in answer));
        if (missing.length) return send(res, 500, { error: `fake ollama: reply is missing ${missing.join(', ')} required by the schema` });
        // A string is prose (a call without a schema); anything else is JSON.
        const content = typeof answer === 'string' ? answer : JSON.stringify(answer);
        if (!body.stream) return send(res, 200, { message: { role: 'assistant', content }, done: true });
        // Structured answers are streamed, so the app can cut one that runs on.
        res.writeHead(200, { 'content-type': 'application/x-ndjson' });
        res.write(JSON.stringify({ message: { role: 'assistant', content }, done: false }) + '\n');
        return res.end(JSON.stringify({ message: { role: 'assistant', content: '' }, done: true, done_reason: 'stop' }) + '\n');
      }

      res.writeHead(200, { 'content-type': 'application/x-ndjson' });
      // A thinking model left to think puts its reasoning first.
      if (body.model === 'thinker:1b' && body.think !== false)
        res.write(JSON.stringify({ message: { role: 'assistant', content: '<think>Pondering the garret.</think>' }, done: false }) + '\n');
      // `cutoff:1b` runs out of room part way through a sentence, as a real
      // model does at its token limit; `echo:1b` first writes out the last
      // sentence of the text before, as small models often do.
      const before = body.messages.at(-1).content.split("# THE TEXT JUST BEFORE (don't repeat it)\n")[1]?.split('\n\n# ')[0] ?? '';
      const lastSentence =
        before
          .trim()
          .match(/[^.!?]+[.!?]["”’]*$/)?.[0]
          .trim() ?? '';
      const words =
        storyBrief(body) ??
        characterDraft(body) ??
        (body.model === 'cutoff:1b'
          ? `${STREAMED} She turned to the`
          : body.model === 'echo:1b'
            ? `${lastSentence} ${STREAMED}`
            : STREAMED);
      for (const word of words.split(' ')) {
        res.write(JSON.stringify({ message: { role: 'assistant', content: word + ' ' }, done: false }) + '\n');
        await new Promise((r) => setTimeout(r, 10));
      }
      res.end(
        JSON.stringify({
          message: { role: 'assistant', content: '' },
          done: true,
          done_reason: body.model === 'cutoff:1b' ? 'length' : 'stop',
        }) + '\n',
      );
    });
  })
  .listen(PORT, '127.0.0.1', () => console.log(`fake ollama on ${PORT}`));
