//! Filling the story bible: updates read from chapters, plot threads, wiki
//! pages, character interviews, tidying an entry and learning the author's
//! voice.

use super::ai::{Progress, ask, job_stream, keep_result, kept_result, result_key, story, written};
use super::bodies;
use super::extract::{Json, Path, Query};
use super::{ApiResult, Id, env_host};
use crate::domain::Meta;
use crate::domain::{Bible, Chapter, Thread};
use crate::json::{arr_ref, s};
use crate::model::message::Message;
use crate::model::providers::{ChatRequest, error_line, provider_for};
use crate::model::schemas;
use crate::{AppState, Error, Result, domain::structure, io::wiki, model::answers, model::prompts, writing::relevance};
use axum::body::Body;
use axum::extract::State;
use axum::http::{HeaderValue, header};
use axum::response::Response;
use futures::StreamExt;
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::HashSet;

/// Read a chapter for what it adds to or changes in the bible. Nothing is
/// stored: the author accepts each proposal (a bible save).
pub(super) async fn bible_updates(
    State(st): State<AppState>,
    Path((id, chapter_id)): Path<(String, String)>,
    Json(body): Json<bodies::Ask>,
) -> Result<Response> {
    let (meta, ch, bible) = written(&st, &id, &chapter_id).await?;
    Ok(job_stream(move |progress| async move {
        let text = ch.content.clone();
        let numbered = crate::plan::bible::sentences(&text);
        let messages = prompts::bible_update_messages(&meta, &bible, &ch, &numbered);
        // The bible whole: what the chapter changes depends on all of it, threads too.
        let key = result_key("bible", &chapter_id, &json!({ "model": body.model, "messages": messages, "bible": bible }));
        if let Some(hit) = kept_result(&st, &id, &key, body.fresh).await {
            return Ok(hit);
        }
        progress.say("reading", &format!("Reading {} sentences…", numbered.len()));
        let d: answers::BibleUpdates = ask(&st, &id, &body.model, &messages, &schemas::BIBLE_UPDATES).await?;
        let mut proposals = crate::plan::bible::proposals(&bible, &d, &text, &chapter_id);
        let threads = &bible.threads;
        if !threads.is_empty() {
            progress.say("threads", "Looking for the plot threads…");
            // A thread the chapter touches in a way the board doesn't say yet.
            for (i, role, quote) in thread_touches(&st, &id, &body.model, &meta, threads, &ch, &numbered).await? {
                let t = &threads[i];
                let was = t.role(&chapter_id);
                if was != Some(role.as_str()) {
                    proposals.push(json!({
                        "kind": "thread", "id": t.id, "name": t.name, "role": role, "was": was,
                        "source": quote, "chapter": chapter_id,
                    }));
                }
            }
        }
        let result = json!({ "proposals": proposals });
        keep_result(&st, &id, &key, &result).await;
        Ok(result)
    }))
}

/// Which of `threads` a chapter's text touches: each thread's index, what
/// the chapter does with it, and the sentence that does it. Grounded: the
/// thread and the sentence must be real, and a thread counts once.
pub(super) async fn thread_touches(
    st: &AppState,
    id: &str,
    model: &str,
    meta: &Meta,
    threads: &[Thread],
    ch: &Chapter,
    numbered: &[&str],
) -> Result<Vec<(usize, String, String)>> {
    let messages = prompts::thread_touches_messages(meta, threads, ch, numbered);
    let d: answers::Touches = ask(st, id, model, &messages, &schemas::THREAD_TOUCHES).await?;
    let mut out: Vec<(usize, String, String)> = Vec::new();
    for t in d.touches {
        let (Some(i), Some(at)) = (answers::index(t.thread, threads.len()), answers::index(t.sentence, numbered.len())) else { continue };
        let (role, quote) = (t.role, numbered[at]);
        if matches!(role.as_str(), "setup" | "advance" | "payoff") && out.iter().all(|(j, ..)| *j != i) {
            out.push((i, role, quote.to_string()));
        }
    }
    Ok(out)
}

#[derive(Deserialize)]
pub(super) struct WikiSearch {
    wiki: String,
    q: String,
}

/// Pages on a MediaWiki wiki (Fandom, Wikipedia…) matching a name.
pub(super) async fn wiki_search(State(st): State<AppState>, Query(q): Query<WikiSearch>) -> ApiResult {
    Ok(Json(json!({ "results": wiki::search(&st.http, &q.wiki, &q.q).await? })))
}

/// Read one wiki page into a proposal for a character, location or lore
/// entry: the infobox as it stands, and what the model reads from the
/// page's prose. Nothing is stored until the author accepts it.
pub(super) async fn wiki_read(State(st): State<AppState>, Path(id): Id, Json(body): Json<bodies::WikiRead>) -> Result<Response> {
    let kind = match body.kind.clone().as_str() {
        k @ ("location" | "lore") => k.to_string(),
        _ => "character".to_string(),
    };
    let bible = st.store.bible(&id).await;
    Ok(job_stream(move |progress| async move {
        let title = body.title.clone();
        let model = body.model.clone();
        let fandom = bible.fandom.clone();
        let key = wiki::Cache::key(&body.wiki, &title, &kind, &model, &fandom);
        let read = match st.wiki.get(&key) {
            Some(read) => read,
            None => {
                progress.say("fetching", &format!("Fetching “{title}”…"));
                let page = wiki::page(&st.http, &body.wiki, &title, &kind).await?;
                let (said, related) = read_page(&st, &progress, &page, &kind, &model, &fandom).await?;
                st.wiki.put(key, wiki::Cached { page, said, related })
            }
        };
        let wiki::Cached { page, said, related } = &*read;
        let proposal = crate::plan::bible::wiki_proposal(&bible, &kind, page, said, related);
        Ok(json!({ "proposal": proposal, "title": page.title, "url": page.url }))
    }))
}

/// What the model reads from a wiki page: the facts in its prose, and what
/// each person in its Relationships section is to them. Every request goes
/// out at once: a local model serving several (OLLAMA_NUM_PARALLEL) writes
/// them together for little more than the cost of the longest.
pub(super) async fn read_page(
    st: &AppState,
    progress: &Progress,
    page: &wiki::Page,
    kind: &str,
    model: &str,
    fandom: &str,
) -> Result<(answers::WikiFacts, answers::WikiRelations)> {
    let numbered = crate::plan::bible::sentences(&page.prose);
    let mut what = Vec::new();
    if !numbered.is_empty() {
        what.push(format!("{} sentences", numbered.len()));
    }
    if !page.relations.is_empty() {
        what.push(format!("about {} people in their life", page.relations.len()));
    }
    if !what.is_empty() {
        progress.say("reading", &format!("Reading {} of “{}”…", what.join(" and "), page.title));
    }
    let parts = if numbered.is_empty() { Vec::new() } else { crate::plan::bible::parts(&numbered) };
    let facts = futures::future::try_join_all(parts.into_iter().map(|(first, part)| {
        let messages = prompts::wiki_facts_messages(&page.title, kind, fandom, part, first);
        // Read in the wiki's own language: what's kept is cached by page, not by book.
        async move { ask::<answers::WikiFacts>(st, "", model, &messages, &schemas::WIKI_FACTS).await }
    }));
    let people = async {
        if page.relations.is_empty() {
            return Ok(answers::WikiRelations::default());
        }
        let messages = prompts::wiki_relations_messages(&page.title, &page.relations);
        ask::<answers::WikiRelations>(st, "", model, &messages, &schemas::WIKI_RELATIONS).await
    };
    let (said, related) = tokio::try_join!(facts, people)?;
    Ok((crate::plan::bible::joined(said), related))
}

/// The story brief worked over in conversation: `{model, messages}`, the
/// turns so far with the author's latest last (the first asks for a draft).
/// The interview and the bible's characters and places go with the first
/// turn. The reply streams back as a generation does.
pub(super) async fn brief_chat(State(st): State<AppState>, Path(id): Id, Json(body): Json<bodies::Chat>) -> Result<Response> {
    let settings = st.store.settings().await;
    let (meta, ctx) = story(&st, &id).await?;
    let bible = st.store.bible(&id).await;
    let mut messages = crate::plan::brief::chat_messages(&ctx, &bible, &body.messages);
    crate::model::language::tell(&mut messages, &meta.language, false);
    let model = body.model.clone();
    let provider = provider_for(&model, &settings, env_host(&st))?;
    // A whole story, beginning to end, with room to spare.
    let mut options = settings.generation.options();
    options["num_predict"] = json!(1600);
    let stream =
        provider.chat_stream(&st.http, ChatRequest { model: &model, messages: &messages, schema: None, options: &options }).await?;
    let stream = stream.map(|r| r.unwrap_or_else(|e| error_line(&e))).map(Ok::<_, std::convert::Infallible>);
    let mut res = Response::new(Body::from_stream(stream));
    res.headers_mut().insert(header::CONTENT_TYPE, HeaderValue::from_static("application/x-ndjson; charset=utf-8"));
    res.headers_mut().insert(header::CACHE_CONTROL, HeaderValue::from_static("no-cache"));
    Ok(res)
}

/// A character or place drafted in conversation: `{model, messages, about?,
/// kind?}` ("location" for a place), the
/// turns so far with the author's latest last. `about` names a bible entry
/// to rework (or flesh out), held to what the chapters show of them. The
/// reply streams back as a generation does.
pub(super) async fn character_chat(State(st): State<AppState>, Path(id): Id, Json(body): Json<bodies::Chat>) -> Result<Response> {
    let settings = st.store.settings().await;
    let book = st.store.get_book(&id).await?;
    let bible = Bible::read(&book["bible"]);
    let kind = crate::plan::character::Kind::parse(&body.kind);
    let about = body.about.clone();
    let entry = if about.trim().is_empty() { None } else { crate::plan::bible::named_in(kind.of(&bible), &about).cloned() };
    // What's being reworked is held to what the chapters show of it.
    let shown = entry.as_ref().map(|e| crate::plan::character::excerpts(e, arr_ref(&book["outline"], "chapters"))).unwrap_or_default();
    let meta = Meta::read(&book["meta"]);
    let mut messages = crate::plan::character::chat_messages(kind, &meta, &bible, entry.as_ref(), &shown, &body.messages);
    crate::model::language::tell(&mut messages, &meta.language, false);
    let model = body.model.clone();
    let provider = provider_for(&model, &settings, env_host(&st))?;
    // A whole character with its lines and relationships, and room to spare.
    let mut options = settings.generation.options();
    options["num_predict"] = json!(900);
    let stream =
        provider.chat_stream(&st.http, ChatRequest { model: &model, messages: &messages, schema: None, options: &options }).await?;
    let stream = stream.map(|r| r.unwrap_or_else(|e| error_line(&e))).map(Ok::<_, std::convert::Infallible>);
    let mut res = Response::new(Body::from_stream(stream));
    res.headers_mut().insert(header::CONTENT_TYPE, HeaderValue::from_static("application/x-ndjson; charset=utf-8"));
    res.headers_mut().insert(header::CACHE_CONTROL, HeaderValue::from_static("no-cache"));
    Ok(res)
}

/// A drafted character or place read into bible fields: `{model, drafts,
/// kind?}`, the chat's drafts with the latest last. Nothing is stored; the author edits
/// the fields and adds the entry.
pub(super) async fn character_fields(State(st): State<AppState>, Path(id): Id, Json(body): Json<bodies::CharacterFields>) -> ApiResult {
    let drafts = body.drafts.clone();
    if drafts.iter().all(|d| d.trim().is_empty()) {
        return Err(Error::BadRequest("There's no draft to read yet.".into()));
    }
    let bible = st.store.bible(&id).await;
    let cast: Vec<String> = bible.characters.iter().map(|c| c.name.clone()).filter(|n| !n.trim().is_empty()).collect();
    let kind = crate::plan::character::Kind::parse(&body.kind);
    let (messages, model) = (crate::plan::character::fields_messages(kind, &drafts, &cast), body.model.clone());
    let entry = match kind {
        crate::plan::character::Kind::Character => {
            let d: answers::CharacterFields = ask(&st, &id, &model, &messages, &schemas::CHARACTER_FIELDS).await?;
            crate::plan::character::entry_from_fields(&d, &bible)
        }
        crate::plan::character::Kind::Location => {
            let d: answers::PlaceFields = ask(&st, &id, &model, &messages, &schemas::PLACE_FIELDS).await?;
            crate::plan::character::place_from_fields(&d, &bible)
        }
    };
    if s(&entry, "name").is_empty() && s(&entry, "description").is_empty() {
        return Err(Error::Upstream(
            "The model couldn't read a character from that draft. Try again, or use a bigger helper model.".into(),
        ));
    }
    Ok(Json(json!({ "entry": entry })))
}

/// Rewrite one entry's description compactly. Nothing is stored: the author
/// sees the rewrite against what's there, with any names or numbers it
/// dropped, and saves it as a bible edit. A rewrite that isn't shorter, or
/// that brings in words of its own, is refused.
pub(super) async fn tidy_entry(State(st): State<AppState>, Path(id): Id, Json(body): Json<bodies::Entry>) -> Result<Response> {
    let kind = body.kind.clone();
    let name = body.name.clone();
    let bible = st.store.bible(&id).await;
    let before = crate::plan::bible::of_kind(&bible, &kind)
        .into_iter()
        .find(|e| e.name.trim().eq_ignore_ascii_case(name.trim()))
        .map(|e| e.description.clone())
        .ok_or_else(|| Error::NotFound(format!("“{name}” isn't in the bible.")))?;
    Ok(job_stream(move |progress| async move {
        progress.say("tidying", &format!("Tidying “{name}”…"));
        let model = body.model.clone();
        let mut messages = prompts::tidy_messages(&name, &kind, &before);
        // Small models fold an entry well but drop a run of names (aliases,
        // a death date) on the way: one more turn, told exactly which, puts
        // them back.
        let mut lost = Vec::new();
        for turn in 0..2 {
            let d: answers::Tidy = ask(&st, &id, &model, &messages, &schemas::TIDY).await?;
            let after = d.description.trim().to_string();
            match crate::plan::bible::tidied(&before, &after) {
                crate::plan::bible::Tidied::Kept(dropped) => return Ok(json!({ "before": before, "after": after, "dropped": dropped })),
                crate::plan::bible::Tidied::Unusable => break,
                crate::plan::bible::Tidied::Lost(gone) if turn == 0 => {
                    progress.say("tidying", "Putting back what the rewrite left out…");
                    messages.push(Message::assistant(json!({ "description": after }).to_string()));
                    messages.push(Message::user(prompts::tidy_repair(&gone)));
                }
                crate::plan::bible::Tidied::Lost(gone) => lost = gone,
            }
        }
        Err(Error::Upstream(if lost.is_empty() {
            "The rewrite added things or wasn't any shorter, so it wasn't used. Try again, or use a bigger model.".into()
        } else {
            let some = lost.iter().take(5).map(String::as_str).collect::<Vec<_>>().join(", ");
            let more = if lost.len() > 5 { "…" } else { "" };
            format!("The rewrite left out too much ({some}{more}), so it wasn't used. Try again, or use a bigger model.")
        }))
    }))
}

/// The author's voice, read from their chapters into a style guide: the
/// measured numbers, and rules each shown by an example from the text (an
/// example the text doesn't contain is dropped). Nothing is stored: the
/// author decides whether to use it.
pub(super) async fn learn_voice(State(st): State<AppState>, Path(id): Id, Json(body): Json<bodies::Ask>) -> Result<Response> {
    let book = st.store.get_book(&id).await?;
    let texts: Vec<String> =
        arr_ref(&book["outline"], "chapters").iter().map(|c| s(c, "content")).filter(|t| !t.trim().is_empty()).collect();
    let words = texts.iter().map(|t| structure::word_count(t)).sum::<usize>();
    if words < crate::writing::voice::MIN_WORDS {
        return Err(Error::BadRequest(format!(
            "There are {words} words written so far. A voice shows from about {} words on.",
            crate::writing::voice::MIN_WORDS
        )));
    }
    Ok(job_stream(move |progress| async move {
        progress.say("reading", "Reading your chapters…");
        let measured = crate::writing::voice::measure(&texts);
        let measures = crate::writing::voice::describe(&measured);
        let excerpts = crate::writing::voice::excerpts(&texts, 450);
        let messages = prompts::voice_messages(&Meta::read(&book["meta"]), &measures, &excerpts);
        let shown = excerpts.join("\n\n");
        let rules_of = |d: &answers::Voice| -> Vec<Value> {
            d.rules
                .iter()
                .filter_map(|r| {
                    let rule = r.rule.trim().to_string();
                    let example = r.example.trim().trim_matches(|c| matches!(c, '"' | '“' | '”')).trim().to_string();
                    let found = !example.is_empty() && crate::plan::bible::locate(&shown, &example).is_some();
                    (!rule.is_empty()).then(|| json!({ "rule": rule, "example": if found { example } else { String::new() } }))
                })
                .take(8)
                .collect()
        };
        let mut rules = rules_of(&ask(&st, &id, &body.model, &messages, &schemas::VOICE).await?);
        // A quote in an example can end the model's list early (a straight
        // one closes the string): once more, and the longer list is kept.
        if rules.len() < 3
            && let Ok(d) = ask(&st, &id, &body.model, &messages, &schemas::VOICE).await
        {
            let again = rules_of(&d);
            if again.len() > rules.len() {
                rules = again;
            }
        }
        if rules.is_empty() {
            return Err(Error::Upstream("The model gave no rules for this voice. Try again, or use a bigger model.".into()));
        }
        let guide = rules
            .iter()
            .map(|r| match s(r, "example").as_str() {
                "" => format!("- {}", s(r, "rule")),
                e => format!("- {} (“{e}”)", s(r, "rule")),
            })
            .collect::<Vec<_>>()
            .join("\n");
        Ok(json!({ "measures": measures, "rules": rules, "guide": guide }))
    }))
}

/// Where each character the chapter names stands by its end, read from the
/// text, each with the sentence that shows it. Nothing is stored: the
/// author's arc board takes what it wants.
pub(super) async fn read_arcs(
    State(st): State<AppState>,
    Path((id, chapter_id)): Path<(String, String)>,
    Json(body): Json<bodies::Ask>,
) -> Result<Response> {
    let ((meta, ch, bible), outline) = tokio::try_join!(written(&st, &id, &chapter_id), async { Ok(st.store.outline(&id).await) })?;
    let text = ch.content.clone();
    let (as_of, later) = relevance::as_of(&bible, &outline, &chapter_id);
    let named = relevance::named(&as_of, &text, &later);
    // The latest step before this chapter, for each character.
    let earlier: Vec<String> = outline.before(&chapter_id).iter().map(|c| c.id.clone()).collect();
    let cast: Vec<(String, String, String)> = named
        .characters
        .iter()
        .filter(|c| !c.name.trim().is_empty())
        .take(8)
        .map(|c| {
            let full = bible.character(&c.name).unwrap_or(c);
            let before = earlier.iter().rev().map(|e| full.arc_step(e)).find(|t| !t.trim().is_empty()).unwrap_or("");
            (c.name.trim().to_string(), c.arc.clone(), before.to_string())
        })
        .collect();
    if cast.is_empty() {
        return Err(Error::BadRequest("This chapter doesn't name anyone in the bible's cast.".into()));
    }
    Ok(job_stream(move |progress| async move {
        let sentences = crate::plan::bible::sentences(&text);
        let names: Vec<String> = cast.iter().map(|(n, ..)| n.clone()).collect();
        let schema = schemas::arcs(&names);
        let messages = prompts::arcs_messages(&meta, &ch, &sentences, &cast);
        let key = result_key("arcs", &chapter_id, &json!({ "model": body.model, "messages": messages }));
        if let Some(hit) = kept_result(&st, &id, &key, body.fresh).await {
            return Ok(hit);
        }
        progress.say("reading", &format!("Reading “{}” for its characters…", ch.title.clone()));
        let d: answers::Arcs = ask(&st, &id, &body.model, &messages, &schema).await?;
        let mut steps: Vec<Value> = Vec::new();
        for c in d.characters {
            let (name, stands) = (c.name, c.stands.trim().to_string());
            let quote = answers::index(c.sentence, sentences.len()).map(|i| sentences[i]);
            if names.contains(&name)
                && !stands.is_empty()
                && steps.iter().all(|x| s(x, "name") != name)
                && let Some(quote) = quote
            {
                steps.push(json!({ "name": name, "stands": stands, "quote": quote }));
            }
        }
        let result = json!({ "steps": steps });
        keep_result(&st, &id, &key, &result).await;
        Ok(result)
    }))
}

/// Most threads suggested at once.
pub(super) const THREADS_AT_ONCE: usize = 8;

/// Suggest plot threads from the outline: `{model}` → `{threads: [{name,
/// note, chapters: {chapterId: role}}]}`. Nothing is stored; the author adds
/// the ones they want. A thread must touch two real chapters, at most once
/// each, and not be one already tracked.
pub(super) async fn suggest_threads(State(st): State<AppState>, Path(id): Id, Json(body): Json<bodies::Ask>) -> ApiResult {
    let (meta, outline, bible) = tokio::join!(st.store.meta(&id), st.store.outline(&id), st.store.bible(&id));
    let meta = meta?;
    let chapters = &outline.chapters;
    if chapters.len() < 2 {
        return Err(Error::BadRequest("Threads run through chapters: plan at least two first.".into()));
    }
    let messages = prompts::threads_messages(&meta, &outline, &bible);
    let d: answers::Threads = ask(&st, &id, &body.model, &messages, &schemas::THREADS).await?;
    let known: HashSet<String> = bible.threads.iter().map(|t| t.name.trim().to_lowercase()).collect();
    let mut seen = known.clone();
    let threads: Vec<Value> = d
        .threads
        .iter()
        .filter_map(|t| {
            let name = t.name.trim().trim_end_matches('.').to_string();
            if name.is_empty() || !seen.insert(name.to_lowercase()) {
                return None;
            }
            let mut on = serde_json::Map::new();
            for c in &t.chapters {
                let role = &c.role;
                let at = answers::index(c.n, chapters.len()).map(|i| &chapters[i]);
                if let Some(ch) = at.filter(|_| matches!(role.as_str(), "setup" | "advance" | "payoff")) {
                    on.entry(ch.id.clone()).or_insert(json!(role));
                }
            }
            (on.len() >= 2).then(|| json!({ "name": name, "note": t.note.trim(), "chapters": on }))
        })
        .take(THREADS_AT_ONCE)
        .collect();
    Ok(Json(json!({ "threads": threads })))
}
