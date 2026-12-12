use super::*;

fn wr(v: &Value) -> WriteRequest {
    WriteRequest::from_json(v)
}

fn ctx() -> WriteCtx {
    WriteCtx { local_words: 5, include_bible: true, include_summary: true, summary_words: usize::MAX }
}

#[test]
fn a_long_request_gives_up_the_oldest_first() {
    let summary = (0..2000).map(|i| format!("event{i}")).collect::<Vec<_>>().join(" ");
    let prior = (0..800).map(|i| format!("word{i}")).collect::<Vec<_>>().join(" ");
    let req = json!({
        "meta": { "title": "T", "pov": "third", "tense": "past" }, "action": "continue", "priorText": prior,
        "bible": { "runningSummary": summary, "lore": [{ "name": "Tides", "description": "The garret never freezes." }] },
    });
    let mut c = WriteCtx { local_words: 800, include_bible: true, include_summary: true, summary_words: usize::MAX };
    let (_, left) = fit_write(&mut wr(&req), &mut c, 100_000);
    assert!(left.is_empty(), "room enough: nothing goes");

    let mut c = WriteCtx { local_words: 800, include_bible: true, include_summary: true, summary_words: usize::MAX };
    let (messages, left) = fit_write(&mut wr(&req), &mut c, 4000);
    let user = messages[1].content.clone();
    assert_eq!(left, ["the earlier story so far"]);
    assert!(user.contains("event1999") && !user.contains("event0 "), "the latest of the story stays");
    assert!(user.contains("word0 ") && user.contains("Tides"), "the prose and the lore stay");
    assert!(crate::model::providers::prompt_tokens(&messages, None) <= 4000);

    let mut c = WriteCtx { local_words: 800, include_bible: true, include_summary: true, summary_words: usize::MAX };
    let (messages, left) = fit_write(&mut wr(&req), &mut c, 900);
    assert_eq!(left, ["the story so far", "some of the prose before"]);
    assert!(!messages[1].content.clone().contains("STORY SO FAR"));
}

#[test]
fn the_prose_window_holds_still_while_the_author_writes() {
    let para = |p: usize| (0..60).map(|w| format!("p{p}w{w}")).collect::<Vec<_>>().join(" ") + ".";
    let chapter: Vec<String> = (0..20).map(para).collect();
    let text = chapter.join("\n\n");
    let words: Vec<&str> = text.split_whitespace().collect();
    // Writing word by word through a stretch, the window's start never moves...
    let first = |k: usize| {
        let upto = words[..k].iter().map(|w| w.len() + 1).sum::<usize>();
        anchored_tail(&text[..upto], 350).split_whitespace().next().unwrap().to_string()
    };
    let starts: std::collections::BTreeSet<String> = (900..1000).map(first).collect();
    assert!(starts.len() <= 2, "{starts:?}");
    // ...it starts at a paragraph, keeps the breaks, and holds n to 1.5 n words.
    for k in [400, 777, 1000, 1199] {
        let upto = words[..k].iter().map(|w| w.len() + 1).sum::<usize>();
        let w = anchored_tail(&text[..upto], 350);
        let n = w.split_whitespace().count();
        assert!((290..=525).contains(&n), "{k}: {n}");
        assert!(w.starts_with('p') && w.contains("\n\n"), "{k}: {}", &w[..40]);
    }
    assert_eq!(anchored_tail("  short text ", 350), "short text");
    assert!(anchored_tail(&"word ".repeat(1000), 350).starts_with('…'));
}

#[test]
fn recalled_passages_go_before_the_prose_and_are_the_first_given_up() {
    let prior = (0..3000).map(|i| format!("w{i}")).collect::<Vec<_>>().join(" ");
    let passages: Vec<Value> = (1..=4)
        .map(|i| json!({ "chapter": "The Garret", "text": format!("Passage {i}: {}", "the floorboard and the manuscript ".repeat(10)) }))
        .collect();
    let req = json!({ "meta": { "title": "T" }, "action": "continue", "priorText": prior, "passages": passages });
    let fresh = || WriteCtx { local_words: 2000, include_bible: true, include_summary: true, summary_words: usize::MAX };
    let prose = |user: &str| user.split_whitespace().filter(|w| w.starts_with('w') || w.starts_with("…w")).count();
    let (m, left) = fit_write(&mut wr(&req), &mut fresh(), 100_000);
    let user = m[1].content.clone();
    let sent = prose(&user);
    let block = user.find("# FROM EARLIER CHAPTERS").expect("the passages go");
    assert!(block < user.find("# THE TEXT JUST BEFORE").unwrap());
    assert!(user.contains("- (from “The Garret”) Passage 1:") && user.contains("Passage 4:"));
    assert!(left.is_empty());

    // A little short of room: the last passages go, and the prose stays whole.
    let full = crate::model::providers::prompt_tokens(&m, None);
    let (m, left) = fit_write(&mut wr(&req), &mut fresh(), full - 100);
    let user = m[1].content.clone();
    assert!(user.contains("Passage 1:") && !user.contains("Passage 4:"), "{}", &user[..200]);
    assert_eq!(prose(&user), sent);
    assert!(left.is_empty(), "{left:?}");
}

#[test]
fn the_room_decides_how_much_of_the_chapter_goes() {
    let prior = (0..5000).map(|i| format!("w{i}")).collect::<Vec<_>>().join(" ");
    let req = json!({ "meta": { "title": "T" }, "action": "continue", "priorText": prior, "bible": { "runningSummary": "Jo left home." } });
    let fresh = || WriteCtx { local_words: 2000, include_bible: true, include_summary: true, summary_words: usize::MAX };
    // Plenty of room: up to the most asked for.
    let (m, left) = fit_write(&mut wr(&req), &mut fresh(), 100_000);
    let n = m[1].content.clone().split_whitespace().filter(|w| w.starts_with("w") || w.starts_with("…w")).count();
    assert!((2000..=3000).contains(&n), "{n}");
    assert!(left.is_empty());
    // Less room: less prose, said nothing about, and the story so far stays.
    let (m, left) = fit_write(&mut wr(&req), &mut fresh(), 3000);
    let user = m[1].content.clone();
    assert!(left.is_empty(), "{left:?}");
    assert!(user.contains("Jo left home.") && user.contains("w4999"));
    assert!(crate::model::providers::prompt_tokens(&m, None) <= 3000);
    // Very little: now the author hears of it.
    let (_, left) = fit_write(&mut wr(&req), &mut fresh(), 900);
    assert!(left.contains(&"some of the prose before"), "{left:?}");
}

#[test]
fn lore_goes_an_entry_at_a_time_from_the_end() {
    let lore: Vec<Value> = (0..40).map(|i| json!({ "name": format!("Rule{i}"), "description": "x ".repeat(40) })).collect();
    let req = json!({ "meta": { "title": "T" }, "action": "continue", "priorText": "She waited.", "bible": { "lore": lore, "timeline": [{ "what": "First" }, { "what": "Last" }] } });
    let mut c = WriteCtx { local_words: 2000, include_bible: true, include_summary: true, summary_words: usize::MAX };
    let (m, left) = fit_write(&mut wr(&req), &mut c, 1200);
    let user = m[1].content.clone();
    assert_eq!(left, ["some of the bible's lore and timeline"]);
    assert!(user.contains("Rule0:") && !user.contains("Rule39:"), "the first-ranked stay: {user}");
    assert!(user.contains("- Last"), "the timeline is untouched while lore can go");
}

#[test]
fn a_tight_request_shortens_old_chapters_before_dropping_them() {
    let recaps: Vec<Value> = (1..=12)
        .map(|i| json!({ "title": format!("C{i}"), "text": format!("Turn {i} happens. {}", "And then more. ".repeat(30)) }))
        .collect();
    let req = json!({ "meta": { "title": "T" }, "action": "continue", "recaps": recaps, "bible": { "runningSummary": "ignored" } });
    let mut c = WriteCtx { local_words: 50, include_bible: true, include_summary: true, summary_words: usize::MAX };
    let (messages, left) = fit_write(&mut wr(&req), &mut c, 1200);
    let user = messages[1].content.clone();
    assert_eq!(left, ["the earlier story so far"]);
    assert!(user.contains("C12: Turn 12 happens. And then more."), "the latest chapter stays whole: {user}");
    assert!(user.contains("C11: Turn 11 happens.\n") || user.contains("C11: Turn 11 happens. And"));
    assert!(!user.contains("ignored"), "recaps win over the old summary");
    assert!(crate::model::providers::prompt_tokens(&messages, None) <= 1200);
}

#[test]
fn a_chapter_says_which_threads_it_carries_and_what_to_do_with_them() {
    let outline = Outline::read(
        &json!({ "chapters": [{ "id": "a", "title": "Playing Pilgrims" }, { "id": "b", "title": "A Merry Christmas" }, { "id": "c", "title": "The Laurence Boy" }] }),
    );
    let bible = json!({ "threads": [
        { "name": "The stolen ledger", "note": "Who took it?", "chapters": { "a": "setup", "c": "payoff" } },
        { "name": "Jo and Beth", "chapters": { "a": "setup", "b": "advance" } },
    ] });
    assert!(chapter_threads(&Bible::read(&bible), &outline, "b").iter().all(|t| t.name != "The stolen ledger"));
    let req = WriteRequest {
        meta: Meta::read(&json!({ "title": "T" })),
        chapter: Some(ChapterPlan {
            title: "The Laurence Boy".into(),
            threads: chapter_threads(&Bible::read(&bible), &outline, "c"),
            ..Default::default()
        }),
        ..Default::default()
    };
    let user = write_messages(&req, &ctx())[1].content.clone();
    assert!(
        user.contains(
            "Plot threads in this chapter:\n- The stolen ledger: pay it off: resolve it here (earlier in “Playing Pilgrims”). Who took it?"
        ),
        "{user}"
    );
    assert!(!user.contains("Jo and Beth"));
}

#[test]
fn three_layers_reach_the_prompt() {
    let req = json!({
        "meta": { "title": "T", "genre": "noir", "synopsis": "S", "pov": "First", "tense": "Past" },
        "bible": { "characters": [{ "name": "Jo", "role": "protagonist" }], "runningSummary": "So far" },
        "chapter": { "title": "One", "summary": "Sum", "beats": ["b1"] },
        "priorText": "one two three four five six seven", "action": "continue",
    });
    let m = write_messages(&wr(&req), &ctx());
    let c = m[1].content.as_str();
    assert!(c.contains("- Jo (protagonist): "));
    assert!(c.contains("# STORY SO FAR\nSo far"));
    assert!(c.contains("Beats to hit:\n- b1"));
    assert!(c.contains("one two three four five six seven"), "a window holds still for a while before it moves");
    assert!(!c.contains("HOW IT FITS"));
}

#[test]
fn aliases_lore_and_the_timeline_reach_the_prompt() {
    let bible = json!({
        "characters": [{ "name": "Jo", "aliases": ["the writer"], "description": "d",
            "relationships": [{ "with": "Beth", "is": "sister, owes her money" }, { "with": "Laurie", "is": "" }, { "with": "", "is": "x" }] }],
        "lore": ["Ink remembers.", { "name": "Tides", "description": "twice a day" }, { "name": "", "description": "" }],
        "timeline": [{ "when": "Spring", "what": "The flood" }, { "what": "The fire" }, { "what": "" }],
    });
    let b = bible_block(&Bible::read(&bible));
    assert!(b.contains("- Jo (also called the writer): d Relationships: Beth: sister, owes her money; Laurie."));
    assert!(b.contains("LORE / RULES:\n- Ink remembers.\n- Tides: twice a day\nTIMELINE"));
    assert!(b.contains("TIMELINE (in story order):\n- Spring: The flood\n- The fire"));
    assert!(!b.contains("- \n"));
}

#[test]
fn a_character_s_voice_goes_with_them() {
    let bible = json!({ "characters": [
        { "name": "Annie", "description": "Postmistress.", "voice": "Short, dry, never asks a question.", "lines": ["“Hummel’s coming.”", "Sit. Drink it.", " "] },
        { "name": "Laurie", "description": "Postmaster." },
    ] });
    let m = write_messages(&wr(&json!({ "meta": {}, "bible": bible, "action": "continue" })), &ctx());
    let user = m[1].content.as_str();
    assert!(user.contains(
        "- Annie: Postmistress. Voice: Short, dry, never asks a question. Lines they'd say: “Hummel’s coming.” / “Sit. Drink it.”"
    ));
    assert!(user.contains("- Laurie: Postmaster.\n") || user.ends_with("- Laurie: Postmaster."));
    assert!(m[0].content.as_str().contains("never reuse those lines"));
    let plain =
        write_messages(&wr(&json!({ "meta": {}, "bible": { "characters": [{ "name": "Laurie" }] }, "action": "continue" })), &ctx());
    assert!(!plain[0].content.as_str().contains("Voice"));
}

#[test]
fn fan_fiction_says_the_bible_beats_canon() {
    let bible = json!({
        "fandom": "Harry Potter", "divergence": "Snape survives the war.",
        "characters": [{ "name": "Severus Snape", "description": "Potions master.", "divergence": "Alive; teaches Defence." }],
        "locations": [{ "name": "Hogwarts", "description": "A school.", "divergence": "Closed after the war." }],
        "lore": [{ "name": "Horcruxes", "description": "Pieces of soul.", "divergence": "Destroyed by 1997." }],
    });
    let req = json!({ "meta": { "pov": "Third", "tense": "Past" }, "bible": bible, "action": "continue" });
    let m = write_messages(&wr(&req), &ctx());
    let (system, user) = (m[0].content.as_str(), m[1].content.as_str());
    assert!(system.contains("the Story Bible is right"));
    assert!(user.contains("# FAN FICTION\nThis is fan fiction of Harry Potter."));
    assert!(user.contains("Where this story departs from canon: Snape survives the war."));
    assert!(user.contains("- Severus Snape: Potions master. In this story, unlike canon: Alive; teaches Defence."));
    assert!(user.contains("- Hogwarts: A school. In this story, unlike canon: Closed after the war."));
    assert!(user.contains("- Horcruxes: Pieces of soul. In this story, unlike canon: Destroyed by 1997."));
    // An original story says nothing about canon.
    let plain = write_messages(&wr(&json!({ "meta": {}, "bible": { "characters": [] }, "action": "continue" })), &ctx());
    assert!(!plain[0].content.as_str().contains("canon") && !plain[1].content.as_str().contains("FAN FICTION"));
}

#[test]
fn a_chapter_s_point_of_view_and_time_go_with_it() {
    let req = json!({ "meta": {}, "action": "continue", "chapter": { "title": "A Merry Christmas", "summary": "s", "pov": "Beth", "when": "Spring 1892." } });
    let c = write_messages(&wr(&req), &ctx())[1].content.as_str().to_string();
    assert!(c.contains("Point of view: Beth. Tell it from inside Beth alone"));
    assert!(c.contains("When: Spring 1892."));
    let plain = write_messages(&wr(&json!({ "meta": {}, "action": "continue", "chapter": { "title": "x" } })), &ctx());
    assert!(!plain[1].content.as_str().contains("Point of view"));
}

#[test]
fn what_changes_from_call_to_call_comes_last() {
    let req = json!({
        "meta": { "title": "T" }, "action": "continue",
        "bible": { "characters": [{ "name": "Jo", "description": "d" }], "runningSummary": "Before." },
        "chapter": { "title": "A Merry Christmas", "summary": "s" },
        "priorText": "She waited.",
    });
    let c = write_messages(&wr(&req), &ctx())[1].content.as_str().to_string();
    let at = |h: &str| c.find(h).unwrap_or_else(|| panic!("no {h} in {c}"));
    // The book and story so far stay put; the bible follows the scene; the text grows.
    assert!(at("# BOOK") < at("# STORY SO FAR"));
    assert!(at("# STORY SO FAR") < at("# CURRENT CHAPTER"));
    assert!(at("# CURRENT CHAPTER") < at("# STORY BIBLE"));
    assert!(at("# STORY BIBLE") < at("# THE TEXT JUST BEFORE"));
}

#[test]
fn revise_is_a_splice_with_notes() {
    let req = json!({ "meta": {}, "action": "revise", "selection": "old", "notes": "colder", "followingText": "after" });
    let c = write_messages(&wr(&req), &ctx())[1].content.as_str().to_string();
    assert!(c.contains("# THE AUTHOR'S NOTES\ncolder"));
    assert!(c.contains(REVISE_LENGTH));
    assert!(c.contains("# THE TEXT JUST AFTER"));
    // The passage and the notes come again last, after how it fits, so a
    // small model edits the passage instead of carrying on from it.
    assert!(c.contains(&format!("{SPLICE_RULE}\n\nYou are editing, not continuing")));
    assert!(c.ends_with("It is 1 words long; your revision should be 1 to 6 words unless a note asks for more or less.\n\nThe passage:\nold\n\nThe notes to apply to it:\ncolder"));
}

#[test]
fn picture_books_get_their_own_rules() {
    let meta = json!({ "kind": "picture", "ageBand": "board" });
    assert!(system_prompt(&Meta::read(&meta), &Bible::default()).contains("writing a picture book"));
    let c = write_messages(&wr(&json!({ "meta": meta, "action": "continue" })), &ctx())[1].content.as_str().to_string();
    assert!(c.contains("about 12 words"));
}

#[test]
fn versions_end_on_the_passage_and_its_length() {
    let req = json!({ "meta": {}, "action": "variants", "selection": "Jo laughed at him.", "followingText": "after" });
    let c = write_messages(&wr(&req), &ctx())[1].content.as_str().to_string();
    assert!(c.contains(&format!("{SPLICE_RULE}\n\nYou are rewording, not continuing")));
    assert!(c.ends_with("1 to 12 words long, and stops where the passage stops.\n\nThe passage:\nJo laughed at him."));
}

/// Chapter one of Little Women, planned with Laurie coming in at chapter three.
fn before_laurie(synopsis: &str) -> String {
    let outline = crate::domain::Outline::read(&json!({ "chapters": [
        { "id": "a", "title": "Playing Pilgrims", "summary": "Jo and her sisters plan Christmas." },
        { "id": "c", "title": "The Laurence Boy", "summary": "Jo meets Laurie at the dance." },
    ] }));
    let bible = Bible::read(&json!({ "characters": [
        { "name": "Jo March", "role": "protagonist" },
        { "name": "Laurie", "description": "The rich boy next door.", "always": true },
    ] }));
    let mut req = wr(&json!({
        "meta": { "title": "Little Women", "synopsis": synopsis, "pov": "Third", "tense": "Past" },
        "action": "continue", "priorText": "Christmas won't be Christmas without any presents, grumbled Jo.",
        "chapter": { "title": "Playing Pilgrims", "summary": "Jo and her sisters plan Christmas." },
    }));
    let (as_of, later) = crate::writing::relevance::as_of(&bible, &outline, "a");
    req.bible = crate::writing::relevance::focus(&as_of, &scene_text(&req), &later, true).bible;
    write_messages(&req, &ctx())[1].content.clone()
}

#[test]
fn someone_not_in_the_story_yet_goes_unnamed() {
    let user = before_laurie("Four sisters grow up in wartime Concord.");
    assert!(user.contains("Jo March"));
    assert!(!user.contains("Laurie") && !user.contains("rich boy"), "{user}");
    assert!(!user.contains("NOT IN THE STORY YET"));
}

#[test]
fn a_synopsis_that_names_them_is_told_to_wait() {
    let user = before_laurie("Four sisters grow up, and Jo befriends Laurie next door.");
    assert!(!user.contains("rich boy"), "still no description");
    assert!(user.contains("# NOT IN THE STORY YET"), "{user}");
    assert!(user.contains("- Laurie (first appears in “The Laurence Boy”)"), "{user}");
}
