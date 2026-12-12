use super::*;
use serde_json::json;

fn ctx(v: Value) -> StoryContext {
    serde_json::from_value(v).unwrap()
}

#[test]
fn outline_prompt_carries_answers() {
    let m = outline_messages(&ctx(json!({
        "premise": "A writer", "pov": "First", "tense": "Past",
        "answers": [{ "question": "Who?", "answer": "Jo" }]
    })));
    let u = m[1].content.as_str();
    assert!(u.contains("Q: Who?\nA: Jo"));
    assert!(u.contains("Genre: unspecified. Point of view: First. Tense: Past."));
    assert!(!u.contains("${"));
}

#[test]
fn the_interview_prompt_shows_whats_settled_and_asks_whats_open() {
    let b = ctx(json!({
        "premise": "Four sisters in a cold house",
        "transcript": [
            { "role": "assistant", "content": "Who is she?", "probing": "hero" },
            { "role": "user", "content": "Jo, who writes plays in the garret.", "noted": [{ "area": "hero", "fact": "Jo writes plays in the garret." }] },
            { "role": "assistant", "content": "Who stands in her way?", "probing": "obstacle" },
            { "role": "user", "content": "Aunt March, who holds the purse." },
        ]
    }));
    let areas = interview::areas(&crate::kinds::NOVEL, "");
    let u = next_question_messages(&b, &crate::kinds::NOVEL, &areas, &["people", "place"])[1].content.as_str().to_string();
    assert!(u.contains("- hero (settled): who the story follows"), "{u}");
    assert!(u.contains("  - Jo writes plays in the garret."), "a note sits under its area");
    assert!(u.contains("AUTHOR (latest answer): Aunt March"), "the answer to read is marked");
    assert!(u.contains("about an open area: people, place."));
    assert!(u.contains("\"readBack\": that answer said back"));

    let first = next_question_messages(&StoryContext::default(), &crate::kinds::NOVEL, &areas, &["hero"]);
    assert!(first[1].content.as_str().contains("\"noted\": empty: nothing has been answered yet."));
}

#[test]
fn story_context_pairs_answers() {
    let plan = json!({ "messages": [
        { "role": "assistant", "content": "Who?" }, { "role": "user", "content": "Jo" },
        { "role": "assistant", "content": "Pending?" },
    ] });
    let c = StoryContext::of(&Meta::read(&json!({ "kind": "picture", "ageBand": "board" })), &plan);
    assert_eq!(c.answers, vec![Answer { question: "Who?".into(), answer: "Jo".into() }]);
    assert_eq!(c.spreads, Some(8));
    assert!(StoryContext::of(&Meta::default(), &plan).spreads.is_none(), "a novel has no spreads");
}

#[test]
fn no_unfilled_placeholders() {
    let b = StoryContext::default();
    let empty = json!({});
    for m in [
        outline_messages(&b),
        refine_outline_messages(&b),
        next_question_messages(&b, &crate::kinds::PICTURE, interview::PICTURE, &["child"]),
        spread_plan_messages(&b, 14, 45),
        visual_bible_messages(&b),
        bible_seed_messages(&b),
        recap_messages("T", "text", "", 1, 2),
        act_recap_messages("Act 1", &[("A", "Jo writes.")]),
        design_messages(&Meta::default(), &Bible::default(), "cosy"),
        chapter_plan_messages(&Meta::default(), &Chapter::read(&empty)),
    ] {
        for x in m {
            assert!(!x.content.as_str().contains("${"), "{x:?}");
        }
    }
}

#[test]
fn planning_reads_the_notes_and_keeps_older_answers() {
    let plan = json!({ "messages": [
        { "role": "assistant", "content": "Who is she?", "probing": "character" },
        { "role": "user", "content": "Jo, a writer." },
        { "role": "assistant", "content": "Who stands in her way?", "probing": "obstacle" },
        { "role": "user", "content": "Um, Aunt March I guess, she has the money and hates the plays.", "noted": [
            { "area": "obstacle", "fact": "Aunt March holds the purse and scorns Jo's plays." },
            { "area": "hero", "fact": "Jo writes plays." },
        ] },
        { "role": "assistant", "content": "Where?", "probing": "place" },
        { "role": "user", "content": "No idea.", "noted": [] },
    ] });
    let c = StoryContext::of(&Meta::default(), &plan);
    let u = outline_messages(&c)[1].content.as_str().to_string();
    assert!(u.contains("The hero:\n- Jo writes plays.\n\nWhat's in the way:\n- Aunt March holds the purse"), "{u}");
    assert!(u.contains("Q: Who is she?\nA: Jo, a writer."), "an answer from before notes is kept whole");
    assert!(!u.contains("I guess") && !u.contains("No idea"), "the noted answers are read through their notes");

    let old = StoryContext::of(
        &Meta::default(),
        &json!({ "messages": [{ "role": "assistant", "content": "Who?" }, { "role": "user", "content": "Jo" }] }),
    );
    assert!(outline_messages(&old)[1].content.as_str().contains("Q: Who?\nA: Jo"), "no notes: every answer");
}
