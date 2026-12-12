//! The story so far, built from a recap of each chapter.
//!
//! Each chapter keeps its own `recap` in outline.json, written from the
//! whole chapter (see `fold_chapter` in api.rs). The story so far for a
//! chapter is put together from the recaps of the chapters before it, so
//! writing or checking chapter 3 never sees what happens in chapter 7, and
//! editing one chapter only rewrites that chapter's recap.
//!
//! For a given chapter the text is the same from request to request until a
//! recap changes, which lets Ollama reuse its work on that part of a prompt.

use std::collections::{HashMap, HashSet};

use crate::domain::Outline;

/// One chapter's recap, with its title and the id of its act.
#[derive(Debug, Clone, PartialEq)]
pub struct Recap {
    pub title: String,
    pub text: String,
    pub act: String,
}

/// An act's recap, good for the chapters it was written from.
#[derive(Debug, Clone, PartialEq)]
pub struct ActRecap {
    pub id: String,
    pub title: String,
    pub text: String,
    /// How many chapters it tells: all of the act's.
    pub chapters: usize,
}

/// A hash of an act's chapter recaps, in order, as its recap saw them.
pub fn act_print(recaps: &[&str]) -> String {
    part_print(&recaps.join("\n"))
}

/// How long an act's recap may be, in words, for chapter recaps of `total`
/// words: a quarter of them, within reason.
pub fn act_words(total: usize) -> usize {
    (total / 4).clamp(40, 150)
}

/// Whether an act recap of `recap` is short enough to stand in for chapter
/// recaps of `total` words. Models asked for a quarter often give more; one
/// that's half as long as what it stands for saves too little.
pub fn act_recap_fits(recap: &str, total: usize) -> bool {
    let n = words(recap);
    n > 0 && n <= act_words(total) * 2 && n * 2 <= total
}

/// The recaps of `act`'s chapters, in order, if every one has a recap and
/// there's more than one (a one-chapter act's recap is its chapter's).
pub fn act_material<'a>(outline: &'a Outline, act: &str) -> Option<Vec<(&'a str, &'a str)>> {
    let chapters: Vec<_> = outline.chapters.iter().filter(|c| c.act_id == act).collect();
    let all = chapters.len() > 1 && chapters.iter().all(|c| !c.recap.trim().is_empty());
    all.then(|| chapters.iter().map(|c| (c.title.trim(), c.recap.trim())).collect())
}

/// The acts whose recap still tells their chapters as they stand.
pub fn act_recaps(outline: &Outline) -> Vec<ActRecap> {
    outline
        .acts
        .iter()
        .filter(|a| !a.recap.trim().is_empty())
        .filter_map(|a| {
            let material = act_material(outline, &a.id)?;
            let recaps: Vec<&str> = material.iter().map(|(_, r)| *r).collect();
            (a.recap_print == act_print(&recaps)).then(|| ActRecap {
                id: a.id.clone(),
                title: act_label(a),
                text: a.recap.trim().to_string(),
                chapters: material.len(),
            })
        })
        .collect()
}

/// "Act 2, Winter": the act's heading as the board shows it.
pub fn act_label(a: &crate::domain::Act) -> String {
    let title = a.title.trim();
    match a.subtitle.trim() {
        "" => title.to_string(),
        sub => format!("{title}, {sub}"),
    }
}

/// How long a stretch of a chapter one recap call reads, in words. Small
/// models summarise the start of a long text well and skim the rest.
pub const PART_WORDS: usize = 1500;

/// The recaps of every chapter in the outline before `chapter`, in order,
/// skipping those without one. An unknown `chapter` means the whole book.
pub fn recaps_before(outline: &Outline, chapter: &str) -> Vec<Recap> {
    outline
        .before(chapter)
        .iter()
        .filter_map(|c| {
            let text = c.recap.trim().to_string();
            (!text.is_empty()).then(|| Recap { title: c.title.trim().to_string(), text, act: c.act_id.clone() })
        })
        .collect()
}

fn words(text: &str) -> usize {
    text.split_whitespace().count()
}

/// A chapter's paragraphs as a recap saw them: one short hash each, of the
/// paragraph in lower case with its spacing evened out. Stored with the
/// recap, so the editor can tell when a chapter was rewritten without
/// growing (`src/lib/fingerprint.ts` computes the same hash).
pub fn fingerprint(text: &str) -> Vec<String> {
    text.split("\n")
        .collect::<Vec<_>>()
        .split(|line| line.trim().is_empty())
        .map(|lines| plain(&lines.join(" ")))
        .filter(|p| !p.is_empty())
        .map(|p| format!("{:08x}", fnv1a(p.as_bytes())))
        .collect()
}

/// Text in lower case with its spacing evened out, as hashes see it.
fn plain(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase()
}

pub use crate::domain::PartRecap;

/// A hash of one stretch's text, whatever its spacing or case.
pub fn part_print(part: &str) -> String {
    format!("{:08x}", fnv1a(plain(part).as_bytes()))
}

/// What happened in the chapter before word `before` of `prior` (the text
/// before the cursor): the stored recap of each stretch that starts before
/// it and hasn't changed since it was recapped. A stretch without one is
/// skipped; an empty list means there's nothing to tell.
pub fn earlier_in_chapter(prior: &str, stored: &[PartRecap], before: usize) -> Vec<String> {
    if stored.is_empty() || before == 0 {
        return Vec::new();
    }
    let mut start = 0;
    let mut out = Vec::new();
    for part in parts(prior, PART_WORDS) {
        if start >= before {
            break;
        }
        let print = part_print(&part);
        if let Some(p) = stored.iter().find(|p| p.print == print && !p.recap.trim().is_empty()) {
            out.push(p.recap.trim().to_string());
        }
        start += words(&part);
    }
    out
}

/// 32-bit FNV-1a: small, and the same in TypeScript.
fn fnv1a(bytes: &[u8]) -> u32 {
    bytes.iter().fold(0x811c_9dc5, |h: u32, b| (h ^ u32::from(*b)).wrapping_mul(0x0100_0193))
}

/// A passage of an earlier chapter that the scene calls back to.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Passage {
    /// The chapter's title.
    pub chapter: String,
    pub text: String,
}

/// Common words long enough to look like content. A passage is found by the
/// rarer words it shares with the scene, so these would only add noise.
const COMMON: &[&str] = &[
    "about",
    "after",
    "again",
    "against",
    "also",
    "away",
    "back",
    "been",
    "before",
    "being",
    "come",
    "could",
    "didn",
    "does",
    "down",
    "each",
    "even",
    "ever",
    "every",
    "face",
    "felt",
    "from",
    "full",
    "gave",
    "give",
    "going",
    "gone",
    "good",
    "great",
    "hand",
    "hands",
    "have",
    "head",
    "hear",
    "heard",
    "here",
    "herself",
    "himself",
    "into",
    "just",
    "keep",
    "kept",
    "knew",
    "know",
    "last",
    "left",
    "like",
    "little",
    "long",
    "look",
    "looked",
    "made",
    "make",
    "many",
    "might",
    "more",
    "most",
    "much",
    "must",
    "never",
    "nothing",
    "once",
    "only",
    "other",
    "over",
    "said",
    "same",
    "seem",
    "seemed",
    "should",
    "since",
    "some",
    "something",
    "still",
    "such",
    "take",
    "than",
    "that",
    "their",
    "them",
    "then",
    "there",
    "these",
    "they",
    "thing",
    "think",
    "this",
    "those",
    "though",
    "thought",
    "through",
    "time",
    "told",
    "took",
    "turn",
    "turned",
    "under",
    "until",
    "upon",
    "very",
    "want",
    "wanted",
    "well",
    "went",
    "were",
    "what",
    "when",
    "where",
    "which",
    "while",
    "will",
    "with",
    "without",
    "would",
    "your",
    "yours",
];

/// The distinct content words of a text, stemmed.
fn content_words(text: &str) -> HashSet<String> {
    text.to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| w.chars().count() >= 4 && !COMMON.contains(w))
        .map(|w| crate::plan::bible::stem(w).to_string())
        .collect()
}

/// How long one recalled passage may be, in words.
const PASSAGE_WORDS: usize = 70;

/// Passages from earlier chapters that `scene` calls back to: sentences that
/// share at least two rare words with it (an object, a place, a promise
/// named again), weighted by how rare each word is across those chapters,
/// so a name on every page counts for little. Each comes with the sentence
/// after it, in the same paragraph, for context. The best `max` are given in
/// the order they appear in the book, at most two from a chapter.
pub fn recall(earlier: &[(String, String)], scene: &str, max: usize) -> Vec<Passage> {
    struct Line<'a> {
        chapter: usize,
        sentence: &'a str,
        next: Option<&'a str>,
        words: HashSet<String>,
    }
    let mut lines: Vec<Line> = Vec::new();
    for (i, (_, text)) in earlier.iter().enumerate() {
        for para in text.split("\n\n") {
            let sentences = crate::plan::bible::sentences(para);
            for (j, sentence) in sentences.iter().enumerate() {
                lines.push(Line { chapter: i, sentence, next: sentences.get(j + 1).copied(), words: content_words(sentence) });
            }
        }
    }
    let wanted = content_words(scene);
    if lines.is_empty() || wanted.is_empty() {
        return Vec::new();
    }
    let mut seen: HashMap<&str, usize> = HashMap::new();
    for l in &lines {
        for w in &l.words {
            *seen.entry(w.as_str()).or_default() += 1;
        }
    }
    let n = lines.len() as f64;
    // Rare: in at most one sentence in fifty (and never fewer than three).
    let rare_at = (lines.len() / 50).max(3);
    let mut scored: Vec<(f64, usize)> = lines
        .iter()
        .enumerate()
        .filter_map(|(i, l)| {
            let shared: Vec<usize> =
                l.words.iter().filter(|w| wanted.contains(*w)).map(|w| seen[w.as_str()]).filter(|df| *df <= rare_at).collect();
            (shared.len() >= 2).then(|| (shared.iter().map(|df| (n / *df as f64).ln()).sum(), i))
        })
        .collect();
    scored.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
    let mut picked: Vec<usize> = Vec::new();
    for (_, i) in scored {
        let from_chapter = picked.iter().filter(|p| lines[**p].chapter == lines[i].chapter).count();
        // Not the sentence another passage already carries along.
        let carried = picked.iter().any(|p| *p + 1 == i || i + 1 == *p);
        if from_chapter < 2 && !carried {
            picked.push(i);
        }
        if picked.len() == max {
            break;
        }
    }
    picked.sort_unstable();
    picked
        .into_iter()
        .map(|i| {
            let l = &lines[i];
            let text = match l.next {
                Some(next) if words(l.sentence) + words(next) <= PASSAGE_WORDS => format!("{} {next}", l.sentence),
                _ => head(l.sentence, PASSAGE_WORDS),
            };
            Passage { chapter: earlier[l.chapter].0.clone(), text }
        })
        .collect()
}

/// The first `n` words of `text`, marked if cut.
fn head(text: &str, n: usize) -> String {
    let w: Vec<&str> = text.split_whitespace().collect();
    if w.len() <= n { text.to_string() } else { format!("{}…", w[..n].join(" ")) }
}

/// Words a full stop follows without ending the sentence.
const ABBREVIATIONS: &[&str] = &["Mr", "Mrs", "Ms", "Dr", "St", "Jr", "Sr", "Prof", "Capt", "Col", "Gen", "Lt", "Rev", "Mt"];

/// A recap's opening sentence: recaps lead with what matters most.
fn first_sentence(text: &str) -> &str {
    let mut chars = text.char_indices().peekable();
    while let Some((i, c)) = chars.next() {
        if matches!(c, '.' | '!' | '?') {
            // Take closing quotes and brackets with it.
            let mut end = i + c.len_utf8();
            while let Some(&(j, q)) = chars.peek() {
                if !matches!(q, '"' | '”' | '’' | '\'' | ')') {
                    break;
                }
                end = j + q.len_utf8();
                chars.next();
            }
            let word = text[..i].rsplit(|c: char| !c.is_alphabetic()).next().unwrap_or("");
            let abbreviation = c == '.' && (ABBREVIATIONS.contains(&word) || (word.len() == 1 && word.chars().all(char::is_uppercase)));
            if !abbreviation && chars.peek().is_none_or(|&(_, n)| n.is_whitespace()) {
                return &text[..end];
            }
        }
    }
    text
}

/// The story so far in at most `budget` words (roughly; a single recap
/// longer than the budget is cut to its first sentence). The latest
/// chapters go in whole. Older ones go by their act's recap when the whole
/// act is among them and has one (see [`act_recaps`]), else by their first
/// sentence, and the oldest are left out when even that doesn't fit. Each
/// line is "Title: recap".
pub fn story_so_far(recaps: &[Recap], acts: &[ActRecap], budget: usize) -> String {
    let line = |r: &Recap, text: &str| if r.title.is_empty() { text.to_string() } else { format!("{}: {text}", r.title) };
    let full: Vec<usize> = recaps.iter().map(|r| words(&r.text) + words(&r.title)).collect();
    if full.iter().sum::<usize>() <= budget {
        return recaps.iter().map(|r| line(r, &r.text)).collect::<Vec<_>>().join("\n");
    }
    // Whole recaps from the newest back, while they take no more than
    // two thirds of the room; the newest always, if it fits at all.
    let mut used = 0;
    let mut whole = 0;
    for (i, n) in full.iter().enumerate().rev() {
        let limit = if whole == 0 { budget } else { budget * 2 / 3 };
        if used + n > limit {
            break;
        }
        used += n;
        whole = recaps.len() - i;
    }
    let split = recaps.len() - whole;
    // Older ones by their act or their first sentence, newest first, until
    // the room runs out.
    let mut short: Vec<String> = Vec::new();
    let mut left = split;
    while left > 0 {
        let r = &recaps[left - 1];
        let start = recaps[..left].iter().rposition(|x| x.act != r.act).map_or(0, |i| i + 1);
        let act = acts.iter().find(|a| a.id == r.act).filter(|a| {
            // All of the act, and none of it among the chapters told whole.
            a.chapters == left - start && recaps[split..].iter().all(|x| x.act != r.act)
        });
        let (l, from) = match act {
            Some(a) => (format!("{}: {}", a.title, a.text), start),
            None => (line(r, first_sentence(&r.text)), left - 1),
        };
        let n = words(&l);
        if used + n > budget {
            break;
        }
        used += n;
        short.push(l);
        left = from;
    }
    let dropped = left;
    let mut out: Vec<String> = Vec::new();
    if dropped > 0 {
        out.push(format!("(The first {dropped} {} left out.)", if dropped == 1 { "chapter is" } else { "chapters are" }));
    }
    out.extend(short.into_iter().rev());
    out.extend(recaps[split..].iter().map(|r| line(r, &r.text)));
    out.join("\n")
}

/// A chapter cut into stretches of about `size` words at paragraph breaks,
/// for recapping one at a time. A paragraph longer than `size` is a stretch
/// of its own.
pub fn parts(text: &str, size: usize) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut cur: Vec<&str> = Vec::new();
    let mut n = 0;
    for para in text.split("\n\n").map(str::trim).filter(|p| !p.is_empty()) {
        let w = words(para);
        if n > 0 && n + w > size {
            out.push(cur.join("\n\n"));
            cur.clear();
            n = 0;
        }
        cur.push(para);
        n += w;
    }
    if !cur.is_empty() {
        out.push(cur.join("\n\n"));
    }
    // A short last stretch reads better joined to the one before it.
    if out.len() > 1 && words(out.last().unwrap()) < size / 4 {
        let last = out.pop().unwrap();
        let prev = out.last_mut().unwrap();
        prev.push_str("\n\n");
        prev.push_str(&last);
    }
    out
}

/// The whole book's story so far, as kept in bible.json's `runningSummary`
/// for the bible screen and for older builds.
pub const BOOK_WORDS: usize = 1200;

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn recap(title: &str, text: &str) -> Recap {
        Recap { title: title.into(), text: text.into(), act: String::new() }
    }

    #[test]
    fn a_scene_recalls_the_earlier_sentences_it_shares_rare_words_with() {
        let filler = |who: &str, n: usize| (0..n).map(|i| format!("{who} walked to the shop on day {i}.")).collect::<Vec<_>>().join(" ");
        let one = format!(
            "{} Jo hid the manuscript under the loose floorboard by the chimney. Nobody saw her do it.\n\n{}",
            filler("Meg", 40),
            filler("Jo", 40)
        );
        let two = format!("{} Amy burned a notebook in the grate. Jo wept.", filler("Beth", 40));
        let earlier = vec![("The Garret".to_string(), one), ("Burdens".to_string(), two)];

        let got = recall(&earlier, "Jo knelt by the chimney and pried at the floorboard.", 4);
        assert_eq!(
            got,
            [Passage {
                chapter: "The Garret".into(),
                text: "Jo hid the manuscript under the loose floorboard by the chimney. Nobody saw her do it.".into()
            }]
        );
        assert!(recall(&earlier, "Jo walked to the shop.", 4).is_empty(), "common words and names recall nothing");
        assert!(recall(&earlier, "The chimney smoked.", 4).is_empty(), "one shared word isn't enough");
        assert!(recall(&[], "Jo knelt by the chimney and the floorboard.", 4).is_empty());
    }

    #[test]
    fn the_start_of_a_long_chapter_is_told_from_its_stretch_recaps() {
        let stretch = |who: &str| {
            (0..3).map(|p| format!("{who} {}", (0..600).map(|i| format!("w{p}x{i}")).collect::<Vec<_>>().join(" "))).collect::<Vec<_>>()
        };
        let paras: Vec<String> = [stretch("Jo"), stretch("Meg"), stretch("Beth")].concat();
        let text = paras.join("\n\n");
        let cut = parts(&text, PART_WORDS);
        assert!(cut.len() >= 3, "{}", cut.len());
        let stored: Vec<PartRecap> =
            cut.iter().enumerate().map(|(i, p)| PartRecap { print: part_print(p), recap: format!("Stretch {}.", i + 1) }).collect();
        let total = words(&text);
        let first = words(&cut[0]);

        assert_eq!(earlier_in_chapter(&text, &stored, first), ["Stretch 1."], "only stretches that start before the window");
        assert_eq!(earlier_in_chapter(&text, &stored, first + 1), ["Stretch 1.", "Stretch 2."]);
        assert!(earlier_in_chapter(&text, &stored, 0).is_empty());
        assert!(earlier_in_chapter(&text, &[], total).is_empty());

        // The first stretch rewritten: its recap no longer counts; re-spacing doesn't matter.
        let changed = text.replacen("Jo ", "Laurie ", 1);
        assert_eq!(earlier_in_chapter(&changed, &stored, first + 1), ["Stretch 2."]);
        assert_eq!(earlier_in_chapter(&text.replace("\n\n", "\n\n\n"), &stored, first), ["Stretch 1."]);
    }

    #[test]
    fn paragraphs_are_fingerprinted_regardless_of_spacing_and_case() {
        let print = fingerprint("Jo sat in the garret.\n\n  Meg called   from below.\n\n\n");
        assert_eq!(print.len(), 2);
        assert_eq!(print[0], "46a59fdf", "the same value src/lib/fingerprint.test.ts expects");
        assert_eq!(print, fingerprint("jo sat in the\ngarret.\n \nMeg called from below."));
        assert_ne!(print[1], fingerprint("Beth called from below.")[0]);
    }

    #[test]
    fn only_the_chapters_before_count() {
        let outline = Outline::read(&json!({ "chapters": [
            { "id": "a", "title": "Playing Pilgrims", "recap": "Jo writes a play." },
            { "id": "b", "title": "A Merry Christmas", "recap": " " },
            { "id": "c", "title": "The Laurence Boy", "recap": "Jo meets Laurie." },
            { "id": "d", "title": "Burdens", "recap": "Meg goes to work." },
        ] }));
        assert_eq!(recaps_before(&outline, "c"), [recap("Playing Pilgrims", "Jo writes a play.")]);
        assert_eq!(recaps_before(&outline, "a"), []);
        assert_eq!(recaps_before(&outline, "nope").len(), 3);
    }

    #[test]
    fn a_long_story_keeps_the_latest_whole_and_the_rest_short() {
        let long = |i: usize| format!("Chapter {i} turns. {}", "Then more happens. ".repeat(10));
        let recaps: Vec<Recap> = (1..=10).map(|i| recap(&format!("C{i}"), &long(i))).collect();
        let all = story_so_far(&recaps, &[], 10_000);
        assert_eq!(all.lines().count(), 10);
        assert!(all.starts_with("C1: Chapter 1 turns. Then"));

        let some = story_so_far(&recaps, &[], 200);
        assert!(words(&some) <= 200, "{some}");
        assert!(some.ends_with(&format!("C10: {}", long(10))), "the latest is whole: {some}");
        assert!(some.contains("C9: Chapter 9 turns.\n") || some.contains(&format!("C9: {}", long(9))));
        assert!(some.contains("C2: Chapter 2 turns.\n"), "older ones by their first sentence: {some}");

        let tight = story_so_far(&recaps, &[], 60);
        assert!(tight.starts_with("(The first "), "{tight}");
        assert!(words(&tight) <= 60 + 8);
        // The same recaps and room give the same text.
        assert_eq!(story_so_far(&recaps, &[], 200), some);
    }

    #[test]
    fn a_finished_act_is_told_by_its_recap_before_chapters_are_cut() {
        let long = |i: usize| format!("Chapter {i} turns. {}", "Then more happens. ".repeat(10));
        let recaps: Vec<Recap> =
            (1..=9).map(|i| Recap { act: format!("act-{}", (i - 1) / 3 + 1), ..recap(&format!("C{i}"), &long(i)) }).collect();
        let acts = [
            ActRecap { id: "act-1".into(), title: "Act 1, Spring".into(), text: "The March girls make do.".into(), chapters: 3 },
            // Act 2 has four chapters, so its recap tells one these recaps don't reach yet.
            ActRecap { id: "act-2".into(), title: "Act 2".into(), text: "Beth falls ill.".into(), chapters: 4 },
        ];
        let told = story_so_far(&recaps, &acts, 150);
        assert!(told.starts_with("Act 1, Spring: The March girls make do.\n"), "{told}");
        assert!(!told.contains("C1:"), "the act stands for its chapters: {told}");
        assert!(told.contains("C4: Chapter 4 turns.\n"), "an act not wholly told goes by first sentences: {told}");
        assert!(told.ends_with(&format!("C9: {}", long(9))));
        assert!(!told.contains("Beth falls ill"));
        // With room for everything, every chapter is told whole.
        assert!(!story_so_far(&recaps, &acts, 10_000).contains("Act 1"));
    }

    #[test]
    fn an_act_recap_must_be_much_shorter_than_its_chapters() {
        assert_eq!((act_words(100), act_words(400), act_words(5000)), (40, 100, 150));
        let words = |n: usize| vec!["w"; n].join(" ");
        assert!(act_recap_fits(&words(150), 1000));
        assert!(!act_recap_fits(&words(301), 1000), "over twice the limit");
        assert!(!act_recap_fits(&words(110), 210), "more than half of what it stands for");
        assert!(!act_recap_fits("", 1000));
    }

    #[test]
    fn an_act_recap_counts_only_while_its_chapters_stand() {
        let mut outline = Outline::read(&json!({
            "acts": [{ "id": "act-1", "title": "Act 1", "subtitle": "Spring" }, { "id": "act-2", "title": "Act 2" }],
            "chapters": [
                { "id": "a", "actId": "act-1", "title": "Playing Pilgrims", "recap": "Jo writes a play." },
                { "id": "b", "actId": "act-1", "title": "A Merry Christmas", "recap": "The girls give away breakfast." },
                { "id": "c", "actId": "act-2", "title": "The Laurence Boy", "recap": "" },
                { "id": "d", "actId": "act-2", "title": "Burdens", "recap": "Meg goes to work." },
            ],
        }));
        assert_eq!(act_material(&outline, "act-2"), None, "a chapter without a recap");
        let print = act_print(&act_material(&outline, "act-1").unwrap().iter().map(|(_, r)| *r).collect::<Vec<_>>());
        outline.acts[0].recap = "The March girls make do.".into();
        outline.acts[0].recap_print = print;
        let acts = act_recaps(&outline);
        assert_eq!((acts.len(), acts[0].title.as_str(), acts[0].chapters), (1, "Act 1, Spring", 2));
        outline.chapters[1].recap = "The girls give away their breakfast to the Hummels.".into();
        assert!(act_recaps(&outline).is_empty(), "a chapter recap changed since");
    }

    #[test]
    fn first_sentences_keep_their_quotes() {
        assert_eq!(first_sentence("She said “Go.” Then left."), "She said “Go.”");
        assert_eq!(first_sentence("Mr. Brooke came at 3.30 to tea. Later he left."), "Mr. Brooke came at 3.30 to tea.");
        assert_eq!(first_sentence("J. March wrote it. Then"), "J. March wrote it.");
        assert_eq!(first_sentence("No full stop"), "No full stop");
    }

    #[test]
    fn a_chapter_splits_at_paragraphs() {
        let para = |n: usize| vec!["word"; n].join(" ");
        let text = [para(700), para(700), para(700), para(100)].join("\n\n");
        let p = parts(&text, 1500);
        assert_eq!(p.len(), 2);
        assert_eq!(words(&p[0]), 1400);
        assert_eq!(words(&p[1]), 800, "the short tail joins the stretch before it");
        assert_eq!(parts("", 1500), Vec::<String>::new());
        assert_eq!(parts(&para(3000), 1500).len(), 1);
    }
}
