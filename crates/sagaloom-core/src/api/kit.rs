//! The submission kit: a synopsis, blurb and query letter written from the
//! outline.

use super::Id;
use super::ai::{ask, job_stream, keep_result, kept_result, result_key, story_meta};
use super::bodies;
use super::checks::confirmed;
use super::extract::{Json, Path};
use crate::domain::Chapter;
use crate::json::s;
use crate::model::message::Message;
use crate::model::schemas;
use crate::plan::kit::{kit_material, strangers};
use crate::writing::context;
use crate::{AppState, Error, Result, domain::structure, model::answers, model::prompts};
use axum::extract::State;
use axum::response::Response;
use futures::future::join_all;
use serde_json::{Value, json};

/// A submission kit: a synopsis, a back-cover blurb and a query letter,
/// written from the outline, the arcs and the story so far (not from every
/// chapter's text). Each is then read against the bible like a chapter,
/// with the same confirming, and any name the book never uses is pointed
/// out. Kept by its inputs, so opening it again costs nothing.
pub(super) async fn kit(State(st): State<AppState>, Path(id): Id, Json(body): Json<bodies::Ask>) -> Result<Response> {
    let (meta, outline, bible) = tokio::join!(st.store.meta(&id), st.store.outline(&id), st.store.bible(&id));
    let meta = meta?;
    let chapters = &outline.chapters;
    if chapters.iter().filter(|c| !c.summary.trim().is_empty()).count() < 2 {
        return Err(Error::BadRequest("The kit is written from the outline: give at least two chapters a summary first.".into()));
    }
    let texts = join_all(chapters.iter().map(|c| {
        let (st, id, cid) = (&st, &id, c.id.clone());
        async move { st.store.read_chapter(id, &cid).await }
    }))
    .await;
    let words: usize = texts.iter().map(|t| structure::word_count(t)).sum();
    Ok(job_stream(move |progress| async move {
        let model = body.model.clone();
        let material = kit_material(&outline, &bible);
        let key = result_key(
            "kit",
            "book",
            &json!({ "model": model, "meta": story_meta(&meta), "material": material, "bible": bible, "words": words }),
        );
        if let Some(hit) = kept_result(&st, &id, &key, body.fresh).await {
            return Ok(hit);
        }
        let mut pieces = serde_json::Map::new();
        for (piece, _) in prompts::KIT_PIECES {
            let name = if piece == "query" { "query letter" } else { piece };
            progress.say(piece, &format!("Writing the {name}…"));
            let mut messages = prompts::kit_messages(&meta, piece, &material, words);
            let d: answers::KitPiece = ask(&st, &id, &model, &messages, &schemas::KIT_PIECE).await?;
            let mut text = d.text.trim().to_string();
            // Small models write short. Told how short, they write it out.
            let least = prompts::KIT_MIN_WORDS.iter().find(|(p, _)| *p == piece).map_or(0, |(_, n)| *n);
            let got = structure::word_count(&text);
            if got > 0 && got < least * 3 / 4 {
                // A second full answer can take minutes on a small model. Saying
                // so tells the author why, and keeps a client that drops a quiet
                // stream (Node's fetch, after five minutes) waiting.
                progress.say(piece, &format!("Writing the {name} out in full…"));
                messages.push(Message::assistant(json!(d).to_string()));
                messages.push(Message::user(format!("That is only {got} words. Write it again in full, at least {least} words, keeping to everything asked. Return JSON: {{\"text\":\"...\"}}")));
                let again: answers::KitPiece = ask(&st, &id, &model, &messages, &schemas::KIT_PIECE).await?;
                let longer = again.text.trim().to_string();
                if structure::word_count(&longer) > got {
                    text = longer;
                }
            }
            if text.is_empty() {
                return Err(Error::Upstream(format!("The model wrote no {piece}. Try again, or use a bigger model.")));
            }
            pieces.insert(piece.into(), json!(text));
        }
        // Read like a chapter against the whole bible, and its issues confirmed.
        progress.say("checking", "Checking it against the bible…");
        let all = prompts::KIT_PIECES.iter().map(|(p, _)| s(&Value::Object(pieces.clone()), p)).collect::<Vec<_>>().join("\n\n");
        let as_chapter = Chapter { title: "Submission kit".into(), content: all.clone(), ..Chapter::default() };
        let source = format!("{}\n{}\n{}", context::bible_block(&bible), context::canon_block(&bible).unwrap_or_default(), material);
        // The pieces took minutes; a check that fails (a small model can run
        // on past its room) must not lose them.
        let checked = async {
            let d = ask(&st, &id, &model, &prompts::continuity_messages(&meta, &bible, &as_chapter, ""), &schemas::CONTINUITY).await?;
            let (found, _) = crate::plan::bible::split_candidates(&all, &source, &d);
            confirmed(&st, &model, &bible, found).await
        }
        .await;
        let unchecked = checked.as_ref().err().map(ToString::to_string);
        let issues = checked.unwrap_or_default();
        let known = format!(
            "{}\n{}\n{}\n{}",
            texts.join("\n"),
            bible.to_value(),
            outline.to_value(),
            serde_json::to_value(&meta).unwrap_or_default()
        );
        let mut out = Vec::new();
        for (piece, _) in prompts::KIT_PIECES {
            let text = s(&Value::Object(pieces.clone()), piece);
            let mine: Vec<&Value> = issues.iter().filter(|i| text.contains(s(i, "quote").trim())).collect();
            out.push(json!({ "piece": piece, "text": text, "issues": mine, "strangers": strangers(&text, &known) }));
        }
        let mut result = json!({ "pieces": out, "words": words });
        match unchecked {
            Some(why) => result["unchecked"] = json!(why),
            // A kit that wasn't checked is written again next time, not kept.
            None => keep_result(&st, &id, &key, &result).await,
        }
        Ok(result)
    }))
}
