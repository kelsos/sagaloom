//! Fitting a writing prompt into the model's window, giving up the least useful context first.

use super::*;

/// How much of what goes with a request; [`fit_write`] lowers these until
/// it fits.
pub struct WriteCtx {
    /// The most words of prose before the cursor to send; fewer when the
    /// model has no room for them.
    pub local_words: usize,
    pub include_bible: bool,
    pub include_summary: bool,
    /// How much of the story so far goes: all of it unless the request has
    /// to be cut to fit.
    pub summary_words: usize,
}

/// Prose before the cursor that is always worth its room: below this, less
/// of it is something the author is told about.
pub(super) const PROSE_FLOOR: usize = 600;

/// Something a request had to go without, as the author is told it.
pub type LeftOut = &'static str;

/// Build the messages for a generation within `room` tokens, giving things
/// up in order until they fit: passages recalled from earlier chapters, the
/// least telling first, then prose before the cursor down to
/// [`PROSE_FLOOR`] words, then the oldest of the story so far, then more of
/// the prose (down to 100 words), then the bible's lore and timeline, an
/// entry at a time. Returns the messages and what was left out, for the
/// author; prose above the floor goes without a word, since the most asked
/// for is a ceiling, not a promise. A request that still doesn't fit goes
/// as it is, to be refused with a reason.
pub fn fit_write(req: &mut WriteRequest, ctx: &mut WriteCtx, room: u64) -> (Messages, Vec<LeftOut>) {
    fn note(what: LeftOut, left: &mut Vec<LeftOut>) {
        if !left.contains(&what) {
            left.push(what);
        }
    }
    let mut left: Vec<LeftOut> = Vec::new();
    loop {
        let messages = write_messages(req, ctx);
        if crate::model::providers::prompt_tokens(&messages, None) <= room {
            return (messages, left);
        }
        let summary = story_words(req);
        let prose = req.prior.split_whitespace().count().min(ctx.local_words);
        let (has_lore, has_timeline) = (!req.bible.lore.is_empty(), !req.bible.timeline.is_empty());
        // Recalled passages are a help, not something the author asked for.
        if req.passages.pop().is_some() {
            continue;
        }
        if prose > PROSE_FLOOR {
            ctx.local_words = (prose * 2 / 3).max(PROSE_FLOOR);
        } else if ctx.include_summary && ctx.summary_words > 0 && summary > 0 {
            let half = ctx.summary_words.min(summary) / 2;
            if half < 60 {
                ctx.summary_words = 0;
                left.retain(|w| *w != "the earlier story so far");
                note("the story so far", &mut left);
            } else {
                ctx.summary_words = half;
                note("the earlier story so far", &mut left);
            }
        } else if prose > 100 {
            ctx.local_words = (prose / 2).max(100);
            note("some of the prose before", &mut left);
        } else if ctx.include_bible && (has_lore || has_timeline) {
            // One entry at a time: the lore ranked last for this scene, then
            // the earliest of the timeline.
            if has_lore {
                req.bible.lore.pop();
            } else {
                req.bible.timeline.remove(0);
            }
            note("some of the bible's lore and timeline", &mut left);
        } else {
            return (messages, left);
        }
    }
}

/// How long the whole story so far is, in words.
pub(super) fn story_words(req: &WriteRequest) -> usize {
    if req.recaps.is_empty() {
        req.bible.running_summary.split_whitespace().count()
    } else {
        req.recaps.iter().map(|r| r.title.split_whitespace().count() + r.text.split_whitespace().count()).sum()
    }
}

/// The story so far in about `words` words: from the chapters' recaps when
/// the request has them, otherwise the end of the bible's summary.
pub(super) fn story_so_far(req: &WriteRequest, words: usize) -> String {
    if req.recaps.is_empty() { tail_words(&req.bible.running_summary, words) } else { memory::story_so_far(&req.recaps, &req.acts, words) }
}
