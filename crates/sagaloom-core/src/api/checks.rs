//! Reading a chapter against the bible and itself: continuity, a first
//! reader's notes, point of view, who sounds unlike themselves and names that
//! look misspelled.

use super::ai::{ask, chapter, check_options, job_stream, keep_result, kept_result, result_key, story_meta, written};
use super::bible::thread_touches;
use super::bodies;
use super::extract::{Json, Path};
use super::{ApiResult, Id, env_host};
use crate::domain::Bible;
use crate::json::{clip, or, s};
use crate::model::providers::{ChatRequest, provider_for};
use crate::model::schemas;
use crate::review::{INNER, VOICE_ASKED, VOICE_LINES, VOICE_MIN_WORDS, chapter_frame, facts_to_confirm, speech, story_before, voice_of};
use crate::store;
use crate::writing::context;
use crate::{AppState, Error, Result, domain::structure, model::answers, model::prompts, writing::relevance};
use axum::extract::State;
use axum::response::Response;
use futures::future::join_all;
use serde_json::{Value, json};
use std::collections::HashSet;

/// Check a chapter against the bible and the story so far. Each issue points
/// at the words it's about, as UTF-16 offsets into the saved text.
///
/// Small models both miss contradictions and invent them, so this is in
/// stages: the model sees only the entries the chapter names and writes down
/// the facts that apply before listing issues; an issue must point at real
/// words and a fact that's really in the bible; then each sentence quoted
/// is put as a yes/no question, best of three.
pub(super) async fn continuity(
    State(st): State<AppState>,
    Path((id, chapter_id)): Path<(String, String)>,
    Json(body): Json<bodies::Ask>,
) -> Result<Response> {
    let ((meta, ch, bible), outline) = tokio::try_join!(written(&st, &id, &chapter_id), async { Ok(st.store.outline(&id).await) })?;
    Ok(job_stream(move |progress| async move {
        let model = body.model.clone();
        let text = ch.content.clone();
        let (bible, later) = relevance::as_of(&bible, &outline, &chapter_id);
        let bible = relevance::named(&bible, &text, &later);
        let frame = chapter_frame(&outline, &chapter_id);
        let pov = ch.pov.trim().to_string();
        let key = result_key(
            "continuity",
            &chapter_id,
            &json!({ "model": model, "meta": story_meta(&meta), "text": text, "bible": bible, "frame": frame, "pov": pov }),
        );
        // Kept with the chapter, tagged with the draft it was about. Saved in
        // a task of its own, so stopping now can't leave half a write.
        let record = |check: Value| {
            let (keeper, id, chapter_id) = (st.clone(), id.clone(), chapter_id.clone());
            async move { tokio::spawn(async move { keeper.store.record_continuity(&id, &chapter_id, check).await }).await? }
        };
        if let Some(mut check) = kept_result(&st, &id, &key, body.fresh).await {
            check.as_object_mut().map(|o| o.remove("cached"));
            record(check.clone()).await?;
            check["cached"] = json!(true);
            return Ok(check);
        }
        let source =
            format!("{}\n{}\n{}", context::bible_block(&bible), context::canon_block(&bible).unwrap_or_default(), bible.running_summary);
        progress.say("reading", "Reading the chapter against the bible…");
        let source = format!("{source}\n{frame}");
        let d = ask(&st, &id, &model, &prompts::continuity_messages(&meta, &bible, &ch, &frame), &schemas::CONTINUITY).await?;
        let (mut found, mut loose) = crate::plan::bible::split_candidates(&text, &source, &d);
        // In fan fiction a small model sometimes finds nothing it can tie to a
        // fact in a chapter that names what this story changed: one more look.
        let nothing = found.is_empty() && (pov.is_empty() || loose.is_empty());
        if nothing && !relevance::departures(&bible, &text).is_empty() {
            progress.say("reading", "Reading it once more against what this story changes…");
            let again = ask(&st, &id, &model, &prompts::continuity_messages(&meta, &bible, &ch, &frame), &schemas::CONTINUITY).await?;
            (found, loose) = crate::plan::bible::split_candidates(&text, &source, &again);
        }
        // In fan fiction a small model sees a slide back to canon but cites
        // canon itself, which isn't in the bible. A quote naming what this
        // story changes is checked against that change instead.
        if !bible.fandom.trim().is_empty() {
            for mut i in std::mem::take(&mut loose) {
                match relevance::departures(&bible, &s(&i, "quote")).into_iter().next() {
                    Some(change) => {
                        i["fact"] = json!(change);
                        found.push(i);
                    }
                    None => loose.push(i),
                }
            }
            found.truncate(8);
        }
        let n = found.len() + if pov.is_empty() { 0 } else { loose.len() };
        if n > 0 {
            progress.say("confirming", &format!("Double-checking {n} finding{}…", if n == 1 { "" } else { "s" }));
        }
        let mut issues = confirmed(&st, &model, &bible, found).await?;
        if !pov.is_empty() {
            issues.extend(pov_slips(&st, &model, &pov, loose).await?);
        }
        // Threads the board says this chapter sets up or pays off, which the
        // text doesn't touch at all. Moving one on is too loose to hold to.
        let threads = &bible.threads;
        let planned: Vec<usize> =
            (0..threads.len()).filter(|i| matches!(threads[*i].role(&chapter_id), Some("setup" | "payoff"))).collect();
        let mut missing = Vec::new();
        if !planned.is_empty() {
            progress.say("threads", "Looking for the plot threads it should carry…");
            let numbered = crate::plan::bible::sentences(&text);
            let touched = thread_touches(&st, &id, &model, &meta, threads, &ch, &numbered).await?;
            for i in planned.into_iter().filter(|i| touched.iter().all(|(j, ..)| j != i)) {
                missing.push(json!({ "name": threads[i].name, "role": threads[i].role(&chapter_id) }));
            }
        }
        let check = json!({
            "version": store::version(text.as_bytes()),
            "issues": issues,
            "threads": missing,
            "checked": chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true),
        });
        record(check.clone()).await?;
        keep_result(&st, &id, &key, &check).await;
        Ok(check)
    }))
}

/// Fix a suggestion with the author's notes, keeping the rest of it word
/// for word: `{model, draft, notes, start}`, `start` being where the draft
/// goes in the saved chapter (UTF-16), for the text before it. Answers
/// `{text, missed}`, `missed` counting changes the model asked for that
/// weren't in the draft. Nothing is stored.
pub(super) async fn fix_draft(
    State(st): State<AppState>,
    Path((id, chapter_id)): Path<(String, String)>,
    Json(body): Json<bodies::FixDraft>,
) -> ApiResult {
    let draft = body.draft.clone();
    let notes = body.notes.clone();
    if draft.trim().is_empty() || notes.trim().is_empty() {
        return Err(Error::BadRequest("Say what needs fixing.".into()));
    }
    let ch = chapter(&st, &id, &chapter_id).await?;
    let text = ch.content.clone();
    let at = body.start.map_or(text.len(), |n| structure::byte_index(&text, n.max(0.0) as usize));
    let messages = crate::plan::fix::messages(&ch, &text[..at], &draft, &notes);
    let changes = ask(&st, &id, &body.model, &messages, &schemas::FIXES).await?;
    let (fixed, missed) = crate::plan::fix::apply(&draft, &changes);
    Ok(Json(json!({ "text": fixed, "missed": missed })))
}

/// How a chapter reads to a first reader: notes on what works, what drags,
/// confuses or loses interest, each pointing at its sentence in the text
/// (UTF-16 offsets), and whether the ending pulls the reader on. Nothing
/// is stored.
pub(super) async fn critique(
    State(st): State<AppState>,
    Path((id, chapter_id)): Path<(String, String)>,
    Json(body): Json<bodies::Ask>,
) -> Result<Response> {
    let ((meta, ch, bible), outline) = tokio::try_join!(written(&st, &id, &chapter_id), async { Ok(st.store.outline(&id).await) })?;
    Ok(job_stream(move |progress| async move {
        let text = ch.content.clone();
        let sentences = crate::plan::bible::sentences(&text);
        let frame = chapter_frame(&outline, &chapter_id);
        let messages = prompts::critique_messages(&meta, &ch, &sentences, &story_before(&bible, &outline, &chapter_id), &frame);
        let key = result_key("critique", &chapter_id, &json!({ "model": body.model, "messages": messages }));
        if let Some(hit) = kept_result(&st, &id, &key, body.fresh).await {
            return Ok(hit);
        }
        progress.say("reading", &format!("Reading “{}”…", ch.title.clone()));
        let d: answers::Critique = ask(&st, &id, &body.model, &messages, &schemas::CRITIQUE).await?;
        let mut notes: Vec<(usize, Value)> = Vec::new();
        for n in &d.notes {
            let kind = n.kind.clone();
            let note = n.note.trim().to_string();
            let Some((at, quote)) = answers::index(n.sentence, sentences.len()).map(|i| (i, sentences[i])) else { continue };
            let known = ["works", "pacing", "clarity", "interest", "dialogue", "character"].contains(&kind.as_str());
            if !known || note.is_empty() || notes.iter().any(|(i, v)| *i == at && s(v, "kind") == kind) {
                continue;
            }
            let Some((start, end)) = crate::plan::bible::locate(&text, quote) else { continue };
            notes.push((at, json!({ "kind": kind, "note": note, "quote": quote, "start": start, "end": end })));
        }
        // In the order they come in the chapter; the model lists them as it likes.
        notes.sort_by_key(|(i, _)| *i);
        notes.truncate(10);
        let pull = &d.ending.pull;
        let ending = ["strong", "some", "weak"].contains(&pull.as_str()).then(|| json!({ "pull": pull, "why": d.ending.why.trim() }));
        if notes.is_empty() && ending.is_none() {
            return Err(Error::Upstream("The model gave no usable notes on this chapter. Try again, or use a bigger model.".into()));
        }
        let result = json!({ "notes": notes.into_iter().map(|(_, v)| v).collect::<Vec<_>>(), "ending": ending });
        keep_result(&st, &id, &key, &result).await;
        Ok(result)
    }))
}

/// The continuity issues that hold up: each sentence quoted is put to the
/// model as a yes/no question, best of three.
pub(super) async fn confirmed(st: &AppState, model: &str, bible: &Bible, found: Vec<Value>) -> Result<Vec<Value>> {
    let checks = join_all(found.iter().map(|i| async {
        let facts = facts_to_confirm(bible, &s(i, "quote"), &s(i, "fact"));
        // A quote of several sentences is judged one sentence at a time: asked
        // about all of them at once, a small model judges the harmless one.
        for sentence in crate::plan::bible::sentences(&s(i, "quote")) {
            for fact in &facts {
                // Asked both ways round (see `prompts::compatible_messages`),
                // and the first way twice: a harmless sentence is usually
                // cleared by the first answer, so it costs one question.
                if contradicts(st, model, fact, sentence).await?
                    && !compatible(st, model, fact, sentence).await?
                    && contradicts(st, model, fact, sentence).await?
                {
                    return Ok::<_, Error>(true);
                }
            }
        }
        Ok(false)
    }))
    .await;
    let mut issues = Vec::new();
    for (issue, ok) in found.into_iter().zip(checks) {
        if ok? {
            issues.push(issue);
        }
    }
    Ok(issues)
}

/// Of issues that name no fact, the sentences that slip out of `pov`: each
/// sentence quoted is asked about on its own, best of three, and the answer
/// must name inner words really in the sentence, felt by someone else.
pub(super) async fn pov_slips(st: &AppState, model: &str, pov: &str, loose: Vec<Value>) -> Result<Vec<Value>> {
    let checks = join_all(loose.iter().map(|i| async move {
        for sentence in crate::plan::bible::sentences(&s(i, "quote")) {
            let (a, b) = (slip(st, model, pov, sentence).await?, slip(st, model, pov, sentence).await?);
            let who = match (&a, &b) {
                (Some(w), Some(_)) => Some(w.clone()),
                (Some(w), None) | (None, Some(w)) => slip(st, model, pov, sentence).await?.map(|_| w.clone()),
                (None, None) => None,
            };
            if let Some(who) = who {
                return Ok::<_, Error>(Some(who));
            }
        }
        Ok(None)
    }))
    .await;
    let mut out = Vec::new();
    for (mut issue, who) in loose.into_iter().zip(checks) {
        if let Some(who) = who? {
            issue["problem"] =
                json!(format!("Tells what {who} thinks or feels from inside, in a chapter told from {pov}'s point of view."));
            issue["fact"] = json!(format!("This chapter is told from {pov}'s point of view."));
            out.push(issue);
        }
    }
    Ok(out)
}

/// Whose inner thoughts `sentence` tells, if someone other than `pov`'s
/// and the words are really there; None otherwise.
pub(super) async fn slip(st: &AppState, model: &str, pov: &str, sentence: &str) -> Result<Option<String>> {
    let settings = st.store.settings().await;
    let provider = provider_for(model, &settings, env_host(st))?;
    let options = check_options(&settings, 200);
    let messages = prompts::pov_messages(pov, sentence);
    let text =
        provider.chat_once(&st.http, ChatRequest { model, messages: &messages, schema: Some(&schemas::POV), options: &options }).await?;
    // An answer that can't be read finds no slip.
    let d: answers::Pov = answers::read(&text).unwrap_or_default();
    let (words, whose) = (d.inner_words, d.whose);
    let words = words.trim().trim_matches(|c: char| !c.is_alphanumeric());
    let theirs = whose.trim().is_empty() || whose.to_lowercase().contains(&pov.to_lowercase());
    let there = !words.is_empty() && sentence.to_lowercase().contains(&words.to_lowercase());
    // An inner state, not something seen ("his face red").
    let inner = words.to_lowercase().split(|c: char| !c.is_alphanumeric()).any(|w| INNER.iter().any(|i| w.starts_with(i)));
    Ok((there && inner && !theirs).then(|| whose.trim().to_string()))
}

/// Whether `sentence` really contradicts `fact`: one short, low-temperature
/// question, so it's cheap to ask twice.
pub(super) async fn contradicts(st: &AppState, model: &str, fact: &str, sentence: &str) -> Result<bool> {
    let settings = st.store.settings().await;
    let provider = provider_for(model, &settings, env_host(st))?;
    let options = check_options(&settings, 300);
    let messages = prompts::contradiction_messages(fact, sentence);
    let text = provider
        .chat_once(&st.http, ChatRequest { model, messages: &messages, schema: Some(&schemas::CONTRADICTION), options: &options })
        .await?;
    // An answer that can't be read confirms nothing.
    Ok(answers::read::<answers::Contradiction>(&text).is_ok_and(|d| d.contradiction))
}

/// Whether `sentence` and `fact` can both be true: [`contradicts`] asked the
/// other way round. An answer that can't be read, or doesn't say, clears it.
pub(super) async fn compatible(st: &AppState, model: &str, fact: &str, sentence: &str) -> Result<bool> {
    let settings = st.store.settings().await;
    let provider = provider_for(model, &settings, env_host(st))?;
    let options = check_options(&settings, 300);
    let messages = prompts::compatible_messages(fact, sentence);
    let text = provider
        .chat_once(&st.http, ChatRequest { model, messages: &messages, schema: Some(&schemas::COMPATIBLE), options: &options })
        .await?;
    Ok(answers::read::<answers::Compatible>(&text).map_or(true, |d| d.can_both_be_true.unwrap_or(true)))
}

/// Lines of dialogue that don't sound like the character who says them,
/// going by the voice notes in the bible. The model first says who speaks
/// each paragraph with speech in it. Then each line of six words or more
/// that a voiced character says is put to it on its own: does this sound
/// like them? A line it says doesn't is asked about twice more, and needs
/// two of the three. (Asked about all the lines at once, a small model
/// says every one fits, even one it calls ornate from a plain speaker.)
/// Each slip points at its words in the text (UTF-16 offsets).
pub(super) async fn voices(
    State(st): State<AppState>,
    Path((id, chapter_id)): Path<(String, String)>,
    Json(body): Json<bodies::Ask>,
) -> Result<Response> {
    let ((meta, ch, bible), outline) = tokio::try_join!(written(&st, &id, &chapter_id), async { Ok(st.store.outline(&id).await) })?;
    let text = ch.content.clone();
    let (as_of, later) = relevance::as_of(&bible, &outline, &chapter_id);
    let cast: Vec<(String, String)> = relevance::named(&as_of, &text, &later)
        .characters
        .iter()
        .map(|c| (c.name.trim().to_string(), voice_of(c)))
        .filter(|(name, voice)| !name.is_empty() && !voice.is_empty())
        .take(8)
        .collect();
    if cast.is_empty() {
        return Err(Error::BadRequest(
            "No one this chapter names has a voice in the bible yet. Add how they talk to their entries first.".into(),
        ));
    }
    let lines: Vec<(String, String)> = text
        .split('\n')
        .map(str::trim)
        .filter_map(|p| {
            let said = speech(p);
            (!said.is_empty()).then(|| (p.to_string(), said.join(" ")))
        })
        .take(VOICE_LINES)
        .collect();
    if lines.is_empty() {
        return Err(Error::BadRequest("This chapter has no dialogue to listen to.".into()));
    }
    Ok(job_stream(move |progress| async move {
        let model = body.model.clone();
        let paragraphs: Vec<String> = lines.iter().map(|(p, _)| p.clone()).collect();
        let messages = prompts::speakers_messages(&meta, &cast, &paragraphs);
        let key = result_key("voices", &chapter_id, &json!({ "model": model, "messages": messages }));
        if let Some(hit) = kept_result(&st, &id, &key, body.fresh).await {
            return Ok(hit);
        }
        progress.say("reading", &format!("Reading who says each of {} lines…", lines.len()));
        let names: Vec<String> = cast.iter().map(|(n, _)| n.clone()).collect();
        let d: answers::Speakers = ask(&st, &id, &model, &messages, &schemas::speakers(&names)).await?;
        let mut said: Vec<(usize, String)> = Vec::new();
        for l in d.lines {
            let at = answers::index(l.line, lines.len());
            let speaker = l.speaker;
            if let Some(at) = at
                && names.contains(&speaker)
                && structure::word_count(&lines[at].1) >= VOICE_MIN_WORDS
                && said.iter().all(|(i, _)| *i != at)
            {
                said.push((at, speaker));
            }
        }
        said.truncate(VOICE_ASKED);
        if !said.is_empty() {
            progress.say("listening", &format!("Listening to {} line{}…", said.len(), if said.len() == 1 { "" } else { "s" }));
        }
        let checks = join_all(said.iter().map(|(at, speaker)| {
            let voice = cast.iter().find(|(n, _)| n == speaker).map(|(_, v)| v.as_str()).unwrap_or_default();
            let line = lines[*at].1.as_str();
            let (st, model) = (&st, model.as_str());
            async move {
                // Once, and only a "no" is asked twice more: two of three settle it.
                let Some(heard) = unlike(st, model, speaker, voice, line).await? else { return Ok::<_, Error>(None) };
                let b = unlike(st, model, speaker, voice, line).await?.is_some();
                let out = b || unlike(st, model, speaker, voice, line).await?.is_some();
                Ok(out.then_some(heard))
            }
        }))
        .await;
        let mut slips = Vec::new();
        for ((at, speaker), heard) in said.into_iter().zip(checks) {
            let quote = speech(&lines[at].0).into_iter().max_by_key(|q| q.len()).unwrap_or_default().to_string();
            if let Some(heard) = heard?
                && let Some((start, end)) = crate::plan::bible::locate(&text, &quote)
            {
                // What the model heard in the line, as a sentence of its own.
                let heard = heard.trim().trim_end_matches('.');
                let mut why: String = heard.chars().take(1).flat_map(char::to_uppercase).chain(heard.chars().skip(1)).collect();
                why.push('.');
                slips.push(json!({ "speaker": speaker, "why": why, "quote": quote, "start": start, "end": end }));
            }
        }
        let result = json!({ "slips": slips, "lines": lines.len() });
        keep_result(&st, &id, &key, &result).await;
        Ok(result)
    }))
}

/// What the model heard in `speech`, if it says that clearly doesn't sound
/// like `name`, going by `voice`; None if it does.
pub(super) async fn unlike(st: &AppState, model: &str, name: &str, voice: &str, speech: &str) -> Result<Option<String>> {
    let settings = st.store.settings().await;
    let provider = provider_for(model, &settings, env_host(st))?;
    let options = check_options(&settings, 300);
    let messages = prompts::voice_fit_messages(name, voice, speech);
    let text = provider
        .chat_once(&st.http, ChatRequest { model, messages: &messages, schema: Some(&schemas::VOICE_FIT), options: &options })
        .await?;
    // An answer that can't be read hears nothing amiss.
    let d: answers::VoiceFit = answers::read(&text).unwrap_or_default();
    Ok((d.sounds_like_them == Some(false)).then(|| or(&d.heard, "different").to_string()))
}

/// Names for a new character or place: `{model, kind: "character" |
/// "place", for?}` → `{names}`. Only the names: the client drops any that
/// look or sound like a name the book has, so it can say which.
pub(super) async fn names(State(st): State<AppState>, Path(id): Id, Json(body): Json<bodies::Entry>) -> ApiResult {
    let (meta, bible) = tokio::join!(st.store.meta(&id), st.store.bible(&id));
    let meta = meta?;
    let kind = if body.kind.clone() == "place" { "place" } else { "character" };
    let taken: Vec<String> =
        bible.characters.iter().chain(&bible.locations).map(|e| e.name.trim().to_string()).filter(|n| !n.is_empty()).take(60).collect();
    let messages = prompts::names_messages(&meta, &bible, kind, &clip(&body.purpose, 200), &taken);
    let d: answers::Names = ask(&st, &id, &body.model, &messages, &schemas::NAMES).await?;
    let mut seen: HashSet<String> = taken.iter().map(|n| n.to_lowercase()).collect();
    let names: Vec<String> = d
        .names
        .iter()
        .map(|n| n.trim().trim_end_matches('.').to_string())
        .filter(|n| {
            let words = n.split_whitespace().count();
            let letters = n.chars().all(|c| c.is_alphabetic() || matches!(c, ' ' | '-' | '\'' | '’' | '.'));
            (1..=4).contains(&words) && n.chars().count() <= 40 && letters && seen.insert(n.to_lowercase())
        })
        .collect();
    if names.is_empty() {
        return Err(Error::Upstream("The model offered no names. Try again, or use a bigger model.".into()));
    }
    Ok(Json(json!({ "names": names })))
}
