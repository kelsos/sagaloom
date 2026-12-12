//! The interview before there's a plan: the areas a book's plan is built
//! from, what the author has settled in each, and which are still open.
//!
//! An area counts as settled by what the author said, not by what was asked:
//! each answer carries the facts it settled (`noted`, on the author's message
//! in plan.json), so "I'm not sure" leaves an area open. An answer from
//! before notes existed counts its question's area as settled, as it always
//! did, except the newest: that one is being read for its notes now.

use std::collections::HashSet;

use serde::Serialize;
use serde_json::Value;

use crate::json::{clip, s};
use crate::kinds::Kind;
use crate::model::answers::Question;

/// Something a plan needs from the author, and the part of the plan it feeds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Area {
    pub id: &'static str,
    /// For the author, in the interview's sidebar.
    pub label: &'static str,
    /// For the model: what the plan needs to know.
    pub needs: &'static str,
}

const fn area(id: &'static str, label: &'static str, needs: &'static str) -> Area {
    Area { id, label, needs }
}

/// A novel's, each feeding a part of what's built from the interview.
pub const NOVEL: &[Area] = &[
    area("hero", "The hero", "who the story follows, what they want, and what they need instead (the brief, their arc)"),
    area("obstacle", "What's in the way", "the person or force against them, and what it wants (the conflict every act turns on)"),
    area("people", "The people around them", "who else matters to the hero, and how (the bible's relationships)"),
    area("place", "The world", "where and when it happens, and any rules the world keeps (places and lore)"),
    area("shape", "How it unfolds", "what sets it moving, the turn at the middle, how it ends (the acts)"),
    area("heart", "What it's about", "the question underneath the plot, and what the ending says about it (the theme)"),
    area("sound", "How it sounds", "the voice and mood of the telling (the style guide and tone)"),
];

/// A picture book's: read aloud to a small child, the pictures carrying half of it.
pub const PICTURE: &[Area] = &[
    area("child", "The hero", "who the listening child gets to be, and what they want, said the way a five-year-old would"),
    area("problem", "What goes wrong", "the trouble, its funniest moment and its scariest"),
    area("friends", "Who else is there", "a friend, a grown-up, a creature: who helps and who gets in the way"),
    area("refrain", "The line that comes back", "words repeated page after page that the child can say along with"),
    area("pictures", "What the pictures show", "what the pictures tell that the words leave out, and how they look"),
    area("ending", "The last page turn", "what the final turn of the page reveals, and why it's worth the wait"),
];

/// Genres that need one more thing settled, found by a word in the book's genre.
pub(crate) const GENRE: &[(&[&str], Area)] = &[
    (
        &["mystery", "detective", "crime", "whodunit", "cozy", "cosy"],
        area("puzzle", "The mystery", "who did it and why, and the trail of clues and false leads to the answer"),
    ),
    (&["romance", "romantic", "love"], area("pair", "The pair", "what draws the two together, and what keeps them apart until the end")),
    (
        &["fantasy", "magic", "science fiction", "sci-fi", "scifi", "space"],
        area("rules", "What power costs", "what magic or technology can do, what it costs, and who pays"),
    ),
    (&["thriller", "suspense", "horror"], area("clock", "The clock", "the threat or deadline, and how it tightens chapter by chapter")),
];

/// The areas a book's interview covers: its kind's, and one more for a genre that needs it.
pub fn areas(kind: &Kind, genre: &str) -> Vec<Area> {
    if kind.id == "picture" {
        return PICTURE.to_vec();
    }
    let genre = genre.to_lowercase();
    let mut out = NOVEL.to_vec();
    out.extend(GENRE.iter().filter(|(words, _)| words.iter().any(|w| genre.contains(w))).map(|(_, a)| *a));
    out
}

/// What older interviews called each area, a novel's and a picture book's.
pub(crate) const OLD: &[(&str, &str, &str)] = &[
    ("character", "hero", "child"),
    ("relationships", "people", "friends"),
    ("conflict", "obstacle", "problem"),
    ("world", "place", "pictures"),
    ("structure", "shape", "ending"),
    ("meaning", "heart", "ending"),
    ("voice", "sound", "refrain"),
];

/// The area a label names: an id, an older interview's dimension, or a
/// model's near miss ("the hero's arc"). None if it names none of `areas`.
pub fn area_of<'a>(label: &str, areas: &'a [Area]) -> Option<&'a Area> {
    let label = label.trim().to_lowercase();
    if label.is_empty() {
        return None;
    }
    let by_id = |id: &str| areas.iter().find(|a| a.id == id);
    by_id(&label)
        .or_else(|| {
            let picture = areas.iter().any(|a| a.id == "child");
            OLD.iter().find(|(old, ..)| label == *old).and_then(|(_, novel, pic)| by_id(if picture { pic } else { novel }))
        })
        .or_else(|| areas.iter().find(|a| label.contains(a.id)))
}

/// The areas for the UI's catalog, so it never keeps its own copy.
pub fn catalog() -> Value {
    serde_json::json!({
        "novel": NOVEL,
        "picture": PICTURE,
        "genres": GENRE.iter().map(|(words, area)| serde_json::json!({ "words": words, "area": area })).collect::<Vec<_>>(),
        "older": OLD.iter().map(|(old, novel, picture)| serde_json::json!({ "old": old, "novel": novel, "picture": picture })).collect::<Vec<_>>(),
    })
}

/// One thing the author settled, and the area it belongs to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Note {
    pub area: &'static str,
    pub fact: String,
}

/// The facts an answer settled, as plan.json keeps them on the author's message.
fn noted(m: &Value, areas: &[Area]) -> Vec<Note> {
    m["noted"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|n| {
            let fact = s(n, "fact").trim().to_string();
            let area = area_of(&s(n, "area"), areas)?;
            (!fact.is_empty()).then_some(Note { area: area.id, fact })
        })
        .collect()
}

/// Everything the author has settled so far, in the order they said it.
pub fn notes(transcript: &[Value], areas: &[Area]) -> Vec<Note> {
    transcript.iter().filter(|m| m["role"] == "user").flat_map(|m| noted(m, areas)).collect()
}

/// The ids of the areas the author has said something usable about.
pub fn settled(transcript: &[Value], areas: &[Area]) -> HashSet<&'static str> {
    let mut out = HashSet::new();
    for (i, m) in transcript.iter().enumerate() {
        if m["role"] != "user" || s(m, "content").trim().is_empty() {
            continue;
        }
        if m.get("noted").is_some() {
            out.extend(noted(m, areas).into_iter().map(|n| n.area));
        } else if i + 1 == transcript.len() {
            // Not read yet: its notes come with the next question.
        } else if let Some(q) = i.checked_sub(1).map(|p| &transcript[p]).filter(|q| q["role"] == "assistant") {
            // From before notes: the question's area, as it always counted.
            out.extend(area_of(&s(q, "probing"), areas).map(|a| a.id));
        }
    }
    out
}

/// The areas the next question may be about: those not settled yet, or all
/// of them once every one is. An area asked twice running without being
/// settled is set aside while there are others: one follow-up, then move on.
pub fn open(transcript: &[Value], areas: &[Area]) -> Vec<&'static str> {
    let done = settled(transcript, areas);
    let asked: Vec<&str> = transcript.iter().filter(|m| m["role"] == "assistant").map(|m| m["probing"].as_str().unwrap_or("")).collect();
    let stuck = match asked.as_slice() {
        [.., a, b] if a == b => area_of(b, areas).map(|a| a.id),
        _ => None,
    };
    let open: Vec<&str> = areas.iter().map(|a| a.id).filter(|id| !done.contains(id)).collect();
    let moving_on: Vec<&str> = open.iter().copied().filter(|id| Some(*id) != stuck).collect();
    if !moving_on.is_empty() {
        moving_on
    } else if !open.is_empty() {
        open
    } else {
        areas.iter().map(|a| a.id).collect()
    }
}

/// A next question that fits, ready for the author.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Turn {
    /// What the latest answer settled, for its message in plan.json.
    pub noted: Vec<NoteOut>,
    /// The latest answer said back in a sentence; empty when it settled nothing.
    pub read_back: String,
    pub question: String,
    /// The area asked about, stored as the question's `probing`.
    pub probing: &'static str,
    /// Answers the author can pick instead of typing.
    pub options: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct NoteOut {
    pub area: &'static str,
    pub fact: String,
}

/// The words of a fact or question, lower-cased, for telling repeats apart.
fn words(text: &str) -> HashSet<String> {
    text.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(str::to_lowercase).collect()
}

/// Whether two texts say the same thing: nearly all the words of the shorter
/// are in the longer. Small models copy earlier notes and questions with a
/// word or two changed ("Peter is very brave" for "Peter, very brave").
fn repeats(a: &str, b: &str) -> bool {
    let (a, b) = (words(a), words(b));
    let small = a.len().min(b.len());
    small > 0 && a.intersection(&b).count() * 5 >= small * 4
}

/// Whether a "fact" is only a shrug ("Not sure yet.", "I don't know"):
/// small models copy one into the notes, and it would settle an area. A
/// real fact that mentions doubt has other words in it and is kept.
fn says_nothing(fact: &str) -> bool {
    const SHRUG: &[&str] = &[
        "i",
        "m",
        "am",
        "im",
        "the",
        "author",
        "is",
        "it",
        "s",
        "that",
        "this",
        "still",
        "yet",
        "for",
        "now",
        "to",
        "be",
        "not",
        "no",
        "don",
        "t",
        "dont",
        "do",
        "sure",
        "unsure",
        "know",
        "idea",
        "undecided",
        "decided",
        "settled",
        "unknown",
        "maybe",
        "perhaps",
        "hmm",
        "tbd",
        "open",
        "doesn",
        "doesnt",
        "does",
        "haven",
        "havent",
        "have",
        "decide",
        "chosen",
    ];
    words(fact).iter().all(|w| SHRUG.contains(&w.as_str()))
}

/// Whether the interview has an answer waiting to be read: the last message is the author's.
pub fn has_new_answer(transcript: &[Value]) -> bool {
    transcript.last().is_some_and(|m| m["role"] == "user" && !s(m, "content").trim().is_empty())
}

/// Check a model's turn against the interview: the question must be new and
/// about an open area, and a real answer must be noted, once. Ok carries it
/// tidied: notes in known areas only, shrugs and repeats dropped, options
/// distinct and few. Err says what was wrong, for the second try.
pub fn check(q: &Question, transcript: &[Value], areas: &[Area]) -> Result<Turn, String> {
    checked(q, transcript, areas, true)
}

/// The second try, after `check` sent `first` back: only a question that
/// can't be asked fails. A follow-up on what was just settled, or a missed
/// note, beats an error the author can do nothing about. Small models
/// "fix" a turn by dropping its notes, so the first try's notes stand in
/// when the second has none; failing both, a real answer is noted in the
/// author's own words under the area asked, as answers from before notes
/// count.
pub fn check_again(q: &Question, first: &Question, transcript: &[Value], areas: &[Area]) -> Result<Turn, String> {
    let mut turn = checked(q, transcript, areas, false)?;
    if !turn.noted.is_empty() || !has_new_answer(transcript) {
        return Ok(turn);
    }
    let (noted, _) = notes_from(first, transcript, areas);
    if !noted.is_empty() {
        turn.read_back = clip(first.read_back.trim(), 300);
        turn.noted = noted;
        return Ok(turn);
    }
    let n = transcript.len();
    let answer = s(&transcript[n - 1], "content");
    let asked =
        n.checked_sub(2).map(|i| &transcript[i]).filter(|m| m["role"] == "assistant").and_then(|m| area_of(&s(m, "probing"), areas));
    if let Some(area) = asked.filter(|_| !says_nothing(&answer)) {
        turn.noted = vec![NoteOut { area: area.id, fact: clip(answer.trim(), 300) }];
        let said = if q.read_back.trim().is_empty() { &first.read_back } else { &q.read_back };
        turn.read_back = clip(said.trim(), 300);
    }
    Ok(turn)
}

/// The notes a turn gives the latest answer: in known areas, shrugs,
/// questions and facts already noted dropped, with how many were repeats.
/// An answer that is itself a shrug settles nothing, whatever was noted:
/// small models fill the gap from earlier answers or their own question.
fn notes_from(q: &Question, transcript: &[Value], areas: &[Area]) -> (Vec<NoteOut>, usize) {
    if transcript.last().is_some_and(|m| says_nothing(&s(m, "content"))) {
        return (Vec::new(), 0);
    }
    let earlier = notes(transcript, areas);
    let mut repeated = 0;
    let noted = q
        .noted
        .iter()
        .filter_map(|n| {
            let fact = n.fact.trim();
            let a = area_of(&n.area, areas)?;
            if earlier.iter().any(|e| repeats(&e.fact, fact)) {
                repeated += 1;
                return None;
            }
            (!says_nothing(fact) && !fact.ends_with('?')).then(|| NoteOut { area: a.id, fact: clip(fact, 300) })
        })
        .take(6)
        .collect();
    (noted, repeated)
}

fn checked(q: &Question, transcript: &[Value], areas: &[Area], strict: bool) -> Result<Turn, String> {
    // Every problem is named at once: told only that the question repeats,
    // a small model fixes that and still leaves the answer unnoted.
    let mut wrong: Vec<String> = Vec::new();
    let answered = has_new_answer(transcript);
    let (noted, repeated) = if answered { notes_from(q, transcript, areas) } else { (Vec::new(), 0) };
    let latest = if answered { transcript.last().map(|m| s(m, "content")).unwrap_or_default() } else { String::new() };
    let latest = clip(latest.trim(), 300);
    if strict && noted.is_empty() && repeated > 0 {
        wrong.push(format!("Those notes repeat what earlier answers settled. Note only what the latest answer says (\"{latest}\"), or nothing if it settles nothing."));
    } else if strict && noted.is_empty() && answered && !says_nothing(&latest) {
        wrong.push(format!("The latest answer (\"{latest}\") says something the plan can use, but nothing was noted. Note what it settles, under the areas it's about."));
    }
    let open = open(transcript, areas);
    let question = q.question.trim();
    let area = area_of(&q.area, areas);
    let mut hard = true;
    if question.is_empty() {
        wrong.push("The question was empty.".into());
    } else if let Some(area) = area.filter(|a| !open.contains(&a.id)) {
        wrong.push(format!("The question went back to \"{}\" while these areas are still open: {}.", area.id, open.join(", ")));
    } else if area.is_none() {
        wrong.push("The question named no area from the list.".into());
    } else {
        hard = false;
        let just: HashSet<&str> = noted.iter().map(|n| n.area).collect();
        let rest: Vec<&str> = open.iter().copied().filter(|id| !just.contains(id)).collect();
        let id = area.map(|a| a.id).unwrap_or_default();
        if strict && transcript.iter().any(|m| m["role"] == "assistant" && repeats(&s(m, "content"), question)) {
            wrong.push(format!("That question was asked before. Ask something new about one of the open areas: {}.", open.join(", ")));
        } else if strict && just.contains(id) && !rest.is_empty() {
            // Settled by this very answer: ask about it only when nothing else is open.
            wrong.push(format!("The answer you just noted settles \"{id}\"; ask about one of these instead: {}.", rest.join(", ")));
        }
    }
    if !wrong.is_empty() && (strict || hard) {
        return Err(wrong.join(" "));
    }
    let Some(area) = area else { return Err("The question named no area from the list.".into()) };
    let mut options: Vec<String> = Vec::new();
    for o in &q.options {
        let o = clip(o.trim(), 200);
        if !o.is_empty() && !options.iter().any(|x| x.eq_ignore_ascii_case(&o)) && !o.eq_ignore_ascii_case(question) {
            options.push(o);
        }
    }
    options.truncate(3);
    let read_back = if answered && !noted.is_empty() { clip(q.read_back.trim(), 300) } else { String::new() };
    Ok(Turn { noted, read_back, question: clip(question, 1000), probing: area.id, options })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::kinds::kind_by_id as kind;
    use crate::model::answers::Noted;
    use serde_json::json;

    fn novel() -> Vec<Area> {
        areas(kind("novel"), "")
    }

    #[test]
    fn a_genre_that_needs_more_gets_its_area() {
        let ids = |g: &str| areas(kind("novel"), g).iter().map(|a| a.id).collect::<Vec<_>>();
        assert_eq!(ids("Literary").len(), 7);
        assert_eq!(ids("Cosy mystery").last(), Some(&"puzzle"));
        assert_eq!(ids("Romantic fantasy")[7..], ["pair", "rules"]);
        assert_eq!(areas(kind("picture"), "mystery").len(), 6, "picture books keep their own");
    }

    #[test]
    fn older_interviews_map_onto_the_new_areas() {
        let n = novel();
        assert_eq!(area_of("character", &n).map(|a| a.id), Some("hero"));
        assert_eq!(area_of("Conflict", &n).map(|a| a.id), Some("obstacle"));
        assert_eq!(area_of("the hero's arc", &n).map(|a| a.id), Some("hero"));
        assert_eq!(area_of("plot", &n), None);
        let p = areas(kind("picture"), "");
        assert_eq!(area_of("character", &p).map(|a| a.id), Some("child"));
        assert_eq!(area_of("voice", &p).map(|a| a.id), Some("refrain"));
    }

    #[test]
    fn an_area_is_settled_by_what_was_said_not_what_was_asked() {
        let n = novel();
        let t = vec![
            json!({ "role": "assistant", "content": "Who is she?", "probing": "hero" }),
            json!({ "role": "user", "content": "Jo, who writes plays in the garret.", "noted": [{ "area": "hero", "fact": "Jo writes plays in the garret." }] }),
            json!({ "role": "assistant", "content": "Who stands in her way?", "probing": "obstacle" }),
            json!({ "role": "user", "content": "I'm not sure yet.", "noted": [] }),
        ];
        assert_eq!(settled(&t, &n), HashSet::from(["hero"]));
        assert!(open(&t, &n).contains(&"obstacle"), "a shrug leaves it open");
        assert_eq!(notes(&t, &n), [Note { area: "hero", fact: "Jo writes plays in the garret.".into() }]);
    }

    #[test]
    fn an_answer_from_before_notes_counts_its_question() {
        let t = vec![
            json!({ "role": "assistant", "content": "Who is she?", "probing": "character" }),
            json!({ "role": "user", "content": "Jo, a writer." }),
            json!({ "role": "assistant", "content": "Who stands in her way?", "probing": "conflict" }),
        ];
        assert_eq!(settled(&t, &novel()), HashSet::from(["hero"]));
    }

    #[test]
    fn the_answer_being_read_settles_nothing_until_its_notes_come() {
        let t = vec![
            json!({ "role": "assistant", "content": "Who stands in her way?", "probing": "obstacle" }),
            json!({ "role": "user", "content": "Not sure yet." }),
        ];
        assert!(settled(&t, &novel()).is_empty());
        assert!(open(&t, &novel()).contains(&"obstacle"));
    }

    #[test]
    fn a_question_skips_what_its_own_notes_just_settled() {
        let t = vec![
            json!({ "role": "assistant", "content": "What keeps Jo from her plays?", "probing": "obstacle" }),
            json!({ "role": "user", "content": "Aunt March, who holds the purse." }),
        ];
        let err = check(&q("obstacle", &[("obstacle", "Aunt March holds the purse.")], &[]), &t, &novel()).unwrap_err();
        assert!(err.contains("ask about one of these instead: hero"), "{err}");
        let shrug = [t[0].clone(), json!({ "role": "user", "content": "Hmm, not sure." })];
        assert!(check(&q("obstacle", &[], &[]), &shrug, &novel()).is_ok(), "a shrug may be asked again");
    }

    #[test]
    fn one_follow_up_then_move_on() {
        let n = novel();
        let shrug = |q: &str| {
            vec![
                json!({ "role": "assistant", "content": q, "probing": "obstacle" }),
                json!({ "role": "user", "content": "Hmm.", "noted": [] }),
            ]
        };
        let once = shrug("Who stands in her way?");
        assert!(open(&once, &n).contains(&"obstacle"), "may ask again once");
        let twice = [once, shrug("Is it Aunt March?")].concat();
        assert!(!open(&twice, &n).contains(&"obstacle"), "not a third time running");
    }

    fn q(area: &str, noted: &[(&str, &str)], options: &[&str]) -> Question {
        Question {
            noted: noted.iter().map(|(a, f)| Noted { area: a.to_string(), fact: f.to_string() }).collect(),
            read_back: "So Jo writes to get out of the garret.".into(),
            question: "Who stands in her way?".into(),
            area: area.into(),
            options: options.iter().map(|o| o.to_string()).collect(),
        }
    }

    #[test]
    fn a_turn_is_tidied_and_checked() {
        let n = novel();
        let t = vec![
            json!({ "role": "assistant", "content": "Who is she?", "probing": "hero" }),
            json!({ "role": "user", "content": "Jo, who writes to get out of the garret." }),
        ];
        let turn = check(
            &q(
                "obstacle",
                &[("hero", " Jo writes to escape the garret. "), ("plot", "dropped"), ("hero", "")],
                &["Aunt March", "aunt march", "Her own temper", "Money", "Meg"],
            ),
            &t,
            &n,
        )
        .unwrap();
        assert_eq!(turn.noted, [NoteOut { area: "hero", fact: "Jo writes to escape the garret.".into() }]);
        assert_eq!(turn.options, ["Aunt March", "Her own temper", "Money"]);
        assert_eq!(turn.probing, "obstacle");
        assert!(!turn.read_back.is_empty());

        assert!(check(&q("hero", &[("hero", "Jo writes.")], &[]), &t, &n).unwrap_err().contains("just noted"), "hero is settled now");
        let older = [t.clone(), vec![json!({ "role": "assistant", "content": "What blocks her?", "probing": "obstacle" })]].concat();
        assert!(check(&q("hero", &[], &[]), &older, &n).unwrap_err().contains("still open"), "an older answer settled it");
        assert!(check(&q("plot", &[], &[]), &t, &n).is_err());
    }

    #[test]
    fn notes_that_repeat_an_earlier_answer_are_dropped() {
        let n = novel();
        let t = vec![
            json!({ "role": "assistant", "content": "Who is she?", "probing": "hero" }),
            json!({ "role": "user", "content": "Jo, who writes plays in the garret.", "noted": [{ "area": "hero", "fact": "Jo writes plays in the garret." }] }),
            json!({ "role": "assistant", "content": "What keeps Jo from her plays?", "probing": "obstacle" }),
            json!({ "role": "user", "content": "Aunt March, who holds the purse." }),
        ];
        let err = check(&q("place", &[("hero", "Jo writes her plays in the garret")], &[]), &t, &n).unwrap_err();
        assert!(err.contains("repeat what earlier answers settled") && err.contains("Aunt March"), "{err}");
        let turn =
            check(&q("place", &[("hero", "Jo writes plays in the garret."), ("obstacle", "Aunt March holds the purse.")], &[]), &t, &n)
                .unwrap();
        assert_eq!(
            turn.noted,
            [NoteOut { area: "obstacle", fact: "Aunt March holds the purse.".into() }],
            "the repeat goes, the new note stays"
        );
    }

    #[test]
    fn a_shrug_copied_into_the_notes_settles_nothing() {
        let t = vec![
            json!({ "role": "assistant", "content": "What keeps Jo from her plays?", "probing": "obstacle" }),
            json!({ "role": "user", "content": "Not sure yet." }),
        ];
        let shrugs = [("obstacle", "Not sure yet."), ("obstacle", "The author doesn't know yet"), ("obstacle", "Undecided.")];
        let turn = check(&q("place", &shrugs, &[]), &t, &novel()).unwrap();
        assert!(turn.noted.is_empty() && turn.read_back.is_empty(), "{turn:?}");
        let filled = [("obstacle", "Laurie wants the lighthouse closed."), ("heart", "What does Jo hope to find?")];
        assert!(check(&q("place", &filled, &[]), &t, &novel()).unwrap().noted.is_empty(), "a shrug settles nothing, whatever was noted");
        let answer = [t[0].clone(), json!({ "role": "user", "content": "She isn't sure Beth is alive." })];
        let doubt =
            check(&q("place", &[("hero", "Jo is not sure Beth is alive."), ("heart", "Is Beth alive?")], &[]), &answer, &novel()).unwrap();
        assert_eq!(
            doubt.noted,
            [NoteOut { area: "hero", fact: "Jo is not sure Beth is alive.".into() }],
            "doubt is a fact; a question isn't"
        );
    }

    #[test]
    fn a_real_answer_must_be_noted() {
        let t = vec![
            json!({ "role": "assistant", "content": "Who is she?", "probing": "hero" }),
            json!({ "role": "user", "content": "Jo, who writes plays in the garret." }),
        ];
        let err = check(&q("obstacle", &[], &[]), &t, &novel()).unwrap_err();
        assert!(err.contains("nothing was noted") && err.contains("garret"), "{err}");
    }

    #[test]
    fn the_second_try_lets_a_soft_miss_through() {
        let n = novel();
        let t = vec![
            json!({ "role": "assistant", "content": "Who stands in Jo's way?", "probing": "obstacle" }),
            json!({ "role": "user", "content": "Aunt March, who holds the purse." }),
        ];
        let first = q("obstacle", &[("obstacle", "Aunt March holds the purse.")], &[]);
        let again = |q: &Question| check_again(q, &first, &t, &n);
        let kept = again(&q("obstacle", &[], &[])).unwrap();
        assert_eq!(
            kept.noted,
            [NoteOut { area: "obstacle", fact: "Aunt March holds the purse.".into() }],
            "the first try's notes stand in"
        );
        assert!(again(&q("obstacle", &[("obstacle", "Aunt March holds the purse.")], &[])).is_ok(), "asks about what it just noted");
        assert!(again(&q("plot", &[], &[])).is_err(), "an area that doesn't exist still fails");

        let none = q("place", &[], &[]);
        let own = check_again(&none, &none, &t, &n).unwrap();
        assert_eq!(
            own.noted,
            [NoteOut { area: "obstacle", fact: "Aunt March, who holds the purse.".into() }],
            "noted in the author's words"
        );
        let shrug = [t[0].clone(), json!({ "role": "user", "content": "Not sure." })];
        assert!(check_again(&none, &none, &shrug, &n).unwrap().noted.is_empty(), "a shrug still settles nothing");
    }

    #[test]
    fn every_problem_is_named_at_once() {
        let t = vec![
            json!({ "role": "assistant", "content": "Who stands in her way?", "probing": "obstacle" }),
            json!({ "role": "user", "content": "Aunt March, who holds the purse." }),
        ];
        let err = check(&q("obstacle", &[], &[]), &t, &novel()).unwrap_err();
        assert!(err.contains("nothing was noted") && err.contains("asked before"), "{err}");
    }

    #[test]
    fn a_question_is_never_asked_twice() {
        let t = vec![
            json!({ "role": "assistant", "content": "Who stands in Jo's way?", "probing": "obstacle" }),
            json!({ "role": "user", "content": "Not sure yet.", "noted": [] }),
        ];
        let err = check(&q("obstacle", &[], &[]), &t, &novel()).unwrap_err();
        assert!(err.contains("asked before"), "{err}");
    }

    #[test]
    fn the_first_question_has_nothing_to_note_or_say_back() {
        let turn = check(&q("hero", &[("hero", "Invented.")], &[]), &[], &novel()).unwrap();
        assert!(turn.noted.is_empty() && turn.read_back.is_empty());
    }
}
