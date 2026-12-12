// Fill a running Sagaloom with two sample books for screenshots and demos: a
// novel about the March sisters and a picture book about Peter Rabbit. Both
// stories are in the public domain; the prose here is written for Sagaloom.
//
//   node scripts/demo-books.mjs [http://localhost:4321]
//
// Point it at a server with an empty data folder (SAGALOOM_DATA), not at your
// own books.

const base = (process.argv[2] ?? process.env.SAGALOOM_URL ?? 'http://localhost:4321').replace(/\/$/, '');

async function call(method, path, body) {
  const res = await fetch(`${base}/api${path}`, {
    method,
    headers: { 'content-type': 'application/json' },
    body: body === undefined ? undefined : JSON.stringify(body),
  });
  if (!res.ok) throw new Error(`${method} ${path}: ${res.status} ${await res.text()}`);
  return res.json();
}

const words = (text) => (text ?? '').split(/\s+/).filter(Boolean).length;

const ACTS = [
  { id: 'act-1', title: 'The garret', subtitle: 'Four sisters and a winter without money', color: '#8caaee' },
  { id: 'act-2', title: 'The boy next door', subtitle: 'Laurie crosses the hedge', color: '#a6d189' },
  { id: 'act-3', title: 'The letter', subtitle: 'Word comes from Washington', color: '#e5c890' },
  { id: 'act-4', title: 'Spring', subtitle: 'What the year has made of them', color: '#f4b8e4' },
];

const CHAPTERS = [
  {
    act: 'act-1',
    title: 'Four Pairs of Boots by the Fire',
    summary: 'On a cold Christmas Eve the March sisters count what they lack and decide what to do about it.',
    beats: ['Jo complains that Christmas will be no Christmas', 'Beth suggests they each buy Marmee a gift', 'The slippers by the fire'],
    status: 'done',
    pov: 'Jo',
    prose: `Jo lay on the rug with her boots toward the fire and announced, to nobody in particular, that a Christmas without presents was only a Tuesday with carols.

"It's Wednesday," said Amy, who was drawing the cat and did not look up.

"Then it's a Wednesday with carols, which is worse." Jo rolled onto her back. The ceiling had a crack in it shaped like the coast of Maine, and she had sailed it many times. "Meg, tell her it's worse."

Meg was mending a glove by the lamp, holding the seam close to the light, and she did not tell anyone anything. She had been to the Moffats' that afternoon and had seen a silk dress laid over a chair as carelessly as a coat, and she was still deciding how she felt about it.

Beth sat on the footstool nearest the fire, warming Marmee's slippers one at a time. The left one had worn through at the toe. She turned it over in her hands and said, quietly, "We each have a dollar."

The room went still in the way it did when Beth spoke, because she so seldom did.

"We were going to spend them on ourselves," Amy said.

"I know." Beth set the slipper down. "But Marmee's slippers are worn through, and she'll never buy new ones while we need anything."

Jo sat up. The fire had made one side of her face very red. She looked at the slipper, then at her sisters, and then she laughed, the short surprised laugh she gave when someone else had got to an idea first.

"Gloves," Meg said, before anyone could ask. "Good ones."

"A handkerchief," said Amy, after a struggle. "Hemmed."

"Slippers," said Jo. "The best in Concord. And we won't say a word until the morning."

Beth smiled and went back to warming the one that had a hole in it.`,
  },
  {
    act: 'act-1',
    title: 'The Play in the Garret',
    summary: 'Jo stages her melodrama for an audience of neighbours, and the tower falls down at the worst moment.',
    beats: ['Rehearsal with too few actors', 'The cardboard tower collapses', 'Jo takes a bow anyway'],
    status: 'done',
    pov: 'Jo',
    prose: `The garret was the only room in the house where Jo could shout, so it was where the play lived.

It had five parts and four sisters. Jo had solved this by giving herself the villain and the hero both, and by writing a scene in which the two never met, which had cost her a week and most of a pencil. Meg was the heroine, because she could faint convincingly. Amy was the witch, because she wanted to be the heroine and this was the nearest thing with a costume. Beth worked the curtain and was, by general agreement, the only member of the company who never missed a cue.

The tower was the problem. Jo had built it from two hatboxes, a broom and a great deal of brown paper, and it leaned. When Meg climbed onto the trunk behind it to deliver her last speech, the whole thing swayed like a drunk at a wedding.

"Hold still," hissed Jo, from inside her villain's cloak.

"I am holding still. It's the tower."

The audience, which was six girls from the lane and a dog, leaned forward. Meg raised her arms. The broom gave way. The hatboxes went one way and the heroine the other, and for one long moment there was nothing on stage but brown paper drifting down like snow.

Somewhere under it, Meg began to laugh.

Jo stood in the wreckage with her moustache half off and considered her position. Then she swept off her hat, bowed very low, and said, "The tower has fallen. So, alas, has the second act." The dog barked, and the six girls clapped until the rafters shook, and Beth, who had not been told what to do in this case, closed the curtain on all of them.`,
  },
  {
    act: 'act-2',
    title: 'Over the Hedge',
    summary: 'Jo shovels a path to the Laurence house and meets the lonely boy who watches from the window.',
    beats: ['Snow, and a face at the window', 'Jo throws a snowball', 'An invitation to come up'],
    status: 'drafting',
    pov: 'Jo',
    prose: `There was a boy in the big house next door, and he spent most of the winter at one particular window.

Jo had seen him there three days running. He looked out at the snow the way Beth looked at a piano in a shop: politely, without hope. On the fourth day she took the shovel out to the hedge and began to dig a path that led nowhere in particular, so that she would have an excuse to stand under his window.

He did not come down. He did, after a quarter of an hour, open the window.

"Are you digging to China?" he called.

"I'm digging to you," said Jo, and threw a snowball at the glass.`,
  },
  {
    act: 'act-2',
    title: 'Beth and the Piano',
    summary: 'Old Mr. Laurence offers Beth the use of his piano, and she finds the courage to cross the hedge alone.',
    beats: [
      'Beth hears the piano through the wall',
      'Mr. Laurence makes the offer gruffly',
      'Beth plays when she thinks no one is listening',
    ],
    status: 'outlined',
    pov: 'Beth',
  },
  {
    act: 'act-2',
    title: 'Amy Falls Through the Ice',
    summary: 'Jo, still angry over her burned manuscript, lets Amy skate after her, and the river nearly takes her.',
    beats: ['Amy burns the manuscript', 'The cold walk to the river', 'Laurie and Jo pull her out'],
    status: 'outlined',
    pov: 'Jo',
  },
  {
    act: 'act-3',
    title: 'The Telegram',
    summary: 'A telegram says Father is ill in Washington, and Marmee must leave that night.',
    beats: ['The knock at the door', 'Twenty-five dollars by morning', 'Jo comes home with her hair cut off'],
    status: 'outlined',
    pov: 'Meg',
  },
  {
    act: 'act-3',
    title: 'Scarlet Fever',
    summary: 'Beth nurses the Hummels and brings the fever home with her.',
    beats: ['The Hummel baby', 'Amy is sent to Aunt March', 'The long night'],
    status: 'outlined',
    pov: 'Jo',
  },
  {
    act: 'act-4',
    title: "Meg's Answer",
    summary: 'John Brooke asks Meg a question, and Aunt March tries to answer it for her.',
    beats: ['The umbrella and the glove', "Aunt March's warning", 'Meg chooses'],
    status: 'outlined',
    pov: 'Meg',
  },
  {
    act: 'act-4',
    title: 'Christmas Again',
    summary: 'A year after the slippers, Father comes home and the family counts what it has.',
    beats: ['Laurie brings the surprise to the door', 'Beth by the window', 'Four sisters, one year older'],
    status: 'outlined',
    pov: 'Jo',
  },
];

const BIBLE = {
  characters: [
    {
      name: 'Jo March',
      aliases: ['Jo', 'Josephine'],
      role: 'Protagonist',
      description:
        'Fifteen, tall and restless, the second of the four sisters. Writes plays and stories in the garret and hates being told to act like a lady.',
      arc: 'Learns to turn her temper into work, without giving up her ambition.',
      voice: 'Quick and slangy, given to exaggeration. Says what she thinks, then wishes she had thought first.',
      lines: ['Then it is a Wednesday with carols, which is worse.', "I'm digging to you."],
      relationships: [
        { with: 'Laurie', is: 'Her best friend, and the first person outside the family who takes her writing seriously.' },
        { with: 'Beth', is: 'The sister she protects, and the one she confides in.' },
        { with: 'Amy', is: 'Her rival in everything; they fight hardest because they are most alike.' },
      ],
      always: true,
    },
    {
      name: 'Meg March',
      aliases: ['Meg', 'Margaret'],
      role: 'Eldest sister',
      description: 'Sixteen, pretty and conscientious. Works as a governess and minds that the family is poor more than she lets on.',
      arc: 'Gives up wanting to be admired for wanting to be happy.',
      voice: 'Gentle and a little formal, the voice of someone practising being grown up.',
      relationships: [{ with: 'John Brooke', is: "Laurie's tutor, who notices her glove." }],
    },
    {
      name: 'Beth March',
      aliases: ['Beth', 'Elizabeth'],
      role: 'Third sister',
      description: 'Thirteen, shy, happiest at home. Plays a tuneless old piano and keeps the house quiet and warm.',
      arc: 'Finds courage outside the house, and pays for it.',
      voice: 'Speaks seldom and briefly; when she does, everyone listens.',
    },
    {
      name: 'Amy March',
      aliases: ['Amy'],
      role: 'Youngest sister',
      description: 'Twelve, artistic and vain about her nose. Draws everything and wants very much to be a lady.',
      arc: 'Learns that good manners and a good heart are different things, and keeps both.',
      voice: 'Uses long words slightly wrong, with great confidence.',
    },
    {
      name: 'Laurie',
      aliases: ['Theodore Laurence', 'Teddy'],
      role: 'The boy next door',
      description: "Mr. Laurence's grandson, raised abroad, lonely in the big house until he meets the Marches.",
      arc: 'From watching the family through a window to belonging in it.',
      voice: 'Teasing and charming, with a sad edge he hides.',
    },
    {
      name: 'Marmee',
      aliases: ['Mrs. March'],
      role: 'Mother',
      description: "Holds the family together while Father is at the war. Admits to having a temper as bad as Jo's.",
    },
  ],
  locations: [
    {
      name: 'The garret',
      description: "The attic of the March house: a trunk, a sofa with a broken spring, rats, and Jo's manuscripts in a tin kitchen.",
    },
    {
      name: 'The March house',
      description: 'A small brown house in Concord, worn but kept bright. The sitting room fire is the centre of everything.',
    },
    { name: 'The Laurence house', description: 'The big stone house beyond the hedge, full of books and a grand piano nobody plays.' },
  ],
  lore: [
    'Father is a chaplain with the Union army, away for the whole of the first year.',
    'The family lost its money when Father helped a friend who could not pay him back.',
  ],
  themes: ['Work as a way of being good', 'What it costs to grow up', 'Sisters as rivals and allies'],
  threads: [
    { id: 'thread-play', name: "Jo's writing", note: 'From garret plays to a story in the newspaper.', chapters: {} },
    { id: 'thread-laurie', name: 'Laurie and the Marches', note: 'The boy at the window becomes family.', chapters: {} },
  ],
  styleGuide: 'Close third person, past tense. Warm but not sentimental; let the jokes land and the sad moments stay short.',
  tone: 'Warm, wry, domestic',
  runningSummary: '',
};

const PLAN = {
  messages: [
    { role: 'assistant', content: 'Whose story is this, and what does she want most?', probing: 'character' },
    { role: 'user', content: 'Jo March. She wants to be a writer, and to keep her sisters together while Father is away.' },
    { role: 'assistant', content: 'What stands in her way, besides money?', probing: 'conflict' },
    { role: 'user', content: 'Her own temper, mostly. And the idea that a girl should want smaller things.' },
    { role: 'assistant', content: 'Where does the story feel most like itself?', probing: 'world' },
    { role: 'user', content: 'In the garret, where the plays happen. And by the sitting-room fire.' },
  ],
  suggested: null,
};

const SPREADS = [
  [
    'The Rabbit Hole',
    'Under the fir tree lived four little rabbits. Three were good. One was Peter.',
    'A sandy burrow under a big fir root; four rabbits, one already looking out of the door.',
  ],
  [
    'Mother Goes Out',
    '"Stay out of Mr. McGregor\'s garden," said their mother, and took her basket to the baker\'s.',
    'Mother rabbit in a shawl, basket on her arm, waving from the path.',
  ],
  ['Under the Gate', 'Peter went straight under the gate.', 'Peter squeezing under a wooden gate, tail first, into rows of green.'],
  [
    'Lettuces',
    'He ate some lettuces. He ate some beans. Then he felt rather sick.',
    'Peter sitting among lettuces, cheeks full, a radish in his paw.',
  ],
  [
    'Mr. McGregor',
    'And round the end of a cucumber frame, who should he meet but Mr. McGregor!',
    'A tall gardener with a rake, mid-stride; Peter frozen, ears straight up.',
  ],
  [
    'The Jacket',
    'Peter ran. His shoes came off. His jacket caught in a net.',
    'Peter wriggling out of a blue jacket tangled in gooseberry netting.',
  ],
  [
    'Home',
    'He did not stop running until he was home under the fir tree.',
    'Peter collapsed on the burrow floor; the blue jacket hangs on a scarecrow in the distance.',
  ],
  [
    'Camomile Tea',
    'Peter went to bed with camomile tea. His sisters had bread and milk and blackberries.',
    'Peter in bed with a cup; three sisters at the table, smug, with blackberries.',
  ],
];

async function novel() {
  const meta = await call('POST', '/books', {
    title: 'The Garret Club',
    author: 'Sample Author',
    genre: 'Historical family drama',
    premise: 'Four sisters in a cold Concord winter, with their father at the war, decide what kind of women they want to be.',
    pov: 'Third person limited',
    tense: 'Past',
    kind: 'novel',
    wordTarget: 60000,
  });
  const id = meta.id;
  await call('PATCH', `/books/${id}/meta`, {
    synopsis:
      'Jo March writes plays in the garret, fights with Amy, guards Beth, and finds a friend in the lonely boy next door, in the year the family learns what it can do without.',
    tags: ['sample', 'series: Concord'],
    // The outline was built from the whole interview below.
    outlineBuiltAnswers: PLAN.messages.filter((m) => m.role === 'user').length,
  });
  const outline = await call('PUT', `/books/${id}/outline`, {
    acts: ACTS,
    // A summary written against the prose it has, so none reads as behind.
    chapters: CHAPTERS.map(({ act, prose, ...c }) => ({ ...c, actId: act, summaryWords: words(prose), x: null, y: null })),
  });
  const ids = outline.chapters.map((c) => c.id);
  const threads = BIBLE.threads.map((t) => ({ ...t }));
  threads[0].chapters = { [ids[1]]: 'setup', [ids[4]]: 'advance', [ids[8]]: 'payoff' };
  threads[1].chapters = { [ids[2]]: 'setup', [ids[3]]: 'advance', [ids[8]]: 'payoff' };
  await call('PUT', `/books/${id}/bible`, { ...BIBLE, threads });
  for (const [i, c] of CHAPTERS.entries()) {
    if (c.prose) await call('PUT', `/books/${id}/chapters/${ids[i]}`, { content: c.prose });
  }
  await call('PUT', `/books/${id}/plan`, PLAN);
  await call('PUT', `/books/${id}/notes`, {
    notes:
      "- Beth's piano: the tuneless one at home, then the grand at the Laurence house.\n- Keep Father off the page until the last chapter.\n- Amy's nose and the clothespin: one line, no more.",
  });
  return id;
}

async function picture() {
  const meta = await call('POST', '/books', {
    title: 'Peter and the Garden Gate',
    author: 'Sample Author',
    premise: 'A rabbit told never to go into Mr. McGregor’s garden goes in anyway, and comes home without his jacket.',
    kind: 'picture',
    ageBand: 'picture',
  });
  const id = meta.id;
  const outline = await call('PUT', `/books/${id}/outline`, {
    acts: [],
    chapters: SPREADS.map(([title, , art]) => ({ title, summary: '', beats: [], art, x: null, y: null })),
  });
  for (const [i, [, words]] of SPREADS.entries()) {
    await call('PUT', `/books/${id}/chapters/${outline.chapters[i].id}`, { content: words });
  }
  await call('PATCH', `/books/${id}/bible`, {
    characters: [
      {
        name: 'Peter',
        description: 'A small, disobedient rabbit.',
        look: 'Young brown rabbit, white tail, a blue jacket with brass buttons.',
      },
      { name: 'Mr. McGregor', description: 'The gardener.', look: 'Tall old man in shirtsleeves and a flat cap, carrying a rake.' },
    ],
    visualStyle: 'Soft watercolour on cream paper, with fine ink lines and plenty of white space.',
    palette: ['#7a8f5a', '#c9b37e', '#4f6d8f', '#f2ead8'],
    refrain: 'Peter ran.',
  });
  return id;
}

const ids = { novel: await novel(), picture: await picture() };
console.log(JSON.stringify(ids));
