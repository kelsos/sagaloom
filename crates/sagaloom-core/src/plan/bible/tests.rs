use super::*;

fn continuity(v: Value) -> Continuity {
    crate::model::answers::read(&v.to_string()).unwrap()
}

fn proposals(bible: &Value, d: &Value, text: &str, chapter: &str) -> Vec<Value> {
    super::proposals(&Bible::read(bible), &crate::model::answers::read(&d.to_string()).unwrap(), text, chapter)
}

fn wiki_proposal(bible: &Value, kind: &str, page: &wiki::Page, said: &Value, related: &Value) -> Option<Value> {
    let (said, related) =
        (crate::model::answers::read(&said.to_string()).unwrap(), crate::model::answers::read(&related.to_string()).unwrap());
    super::wiki_proposal(&Bible::read(bible), kind, page, &said, &related)
}

fn joined(answers: Vec<Value>) -> Value {
    let answers = answers.iter().map(|a| crate::model::answers::read(&a.to_string()).unwrap()).collect();
    serde_json::to_value(super::joined(answers)).unwrap()
}

#[test]
fn a_long_page_is_read_in_two_halves_of_about_equal_length() {
    let short = ["One.", "Two."];
    assert_eq!(parts(&short), vec![(1, &short[..])], "a short page goes in one part");

    // One long sentence then many short ones: the cut follows the text's
    // length, not the count of sentences.
    let long = "A very long opening sentence about who she is and where she came from. ".repeat(10);
    let mut text = vec![long.as_str()];
    text.extend(["Short one."; 15]);
    let got = parts(&text);
    assert_eq!(got.len(), 2);
    assert_eq!(got[0], (1, &text[..1]));
    assert_eq!(got[1], (2, &text[1..]), "the second part is numbered on from the first");

    let even = ["A sentence of some words."; 20];
    let got = parts(&even);
    assert_eq!((got[0].1.len(), got[1].0, got[1].1.len()), (10, 11, 10));
}

#[test]
fn the_halves_are_read_back_as_one_answer() {
    let got = joined(vec![
        json!({ "sentences": [{ "n": 1, "facts": ["She is tall."] }], "voice": "" }),
        json!({ "sentences": [{ "n": 9, "facts": ["She speaks softly."] }], "voice": "Soft and slow." }),
        json!({}),
    ]);
    assert_eq!(got["sentences"].as_array().unwrap().len(), 2);
    assert_eq!(got["sentences"][1]["n"], 9);
    assert_eq!(got["voice"], "Soft and slow.");
}

#[test]
fn what_has_always_been_so_is_never_a_change() {
    assert!(long_so("Jo has always been afraid of deep water."));
    assert!(long_so("She used to sail, years ago."));
    assert!(!long_so("The brass key slipped from her coat and was gone."));
    assert!(!long_so("She was halways late."), "whole words only");
    assert!(happens("The brass key slipped from her coat and was gone."));
    assert!(happens("By morning her left hand was bandaged where the rope had burned it."));
    assert!(!happens("Beth came at noon and said nothing about the letter."));
    assert!(!happens("She raised her left hand."), "left is a side, not a leaving");
}

#[test]
fn facts_are_grouped_into_the_entries_they_add_to() {
    let bible = json!({
        "characters": [{ "name": "Jo March", "aliases": ["Josephine"], "description": "A writer.", "arc": "Hides, then tells." },
            { "name": "Beth", "description": "Keeps the records." }],
        "locations": [{ "name": "Orchard House", "description": "Tar and gulls." }],
        "timeline": [{ "what": "The flood" }],
    });
    let text = "The club found her out. She was a writer, as ever, and hid it. She owed Laurie. Beth kept the records. \
                Laurie sculled on the river. The brass lamp. Ink remembered.";
    // [1] The club found her out. [2] She was a writer… [3] She owed Laurie.
    // [4] Beth kept the records. [5] Laurie sculled… [6] The brass lamp. [7] Ink remembered.
    let fact = |about: &str, kind: &str, fact: &str| json!({ "about": about, "kind": kind, "fact": fact });
    let d = json!({
        "sentences": [
            { "n": 1, "facts": [
                fact("Jo March", "character", "She is a duchess."),
                json!({ "about": "josephine", "kind": "character", "fact": "The club has found her out", "change": true }),
                fact("Jo March's club", "location", "The club found her out."),
            ] },
            { "n": 2, "facts": [fact("Jo March", "character", "Jo is a writer."), fact("Jo March", "character", "She hides, then tells.")] },
            { "n": 3, "facts": [fact("Josephine", "location", "She owed Laurie."), fact("Jo March", "character", "She is in debt to Laurie for a ship.")] },
            { "n": 4, "facts": [fact("Beth", "character", "Beth keeps the records.")] },
            // Numbered one off, as small models do: still sourced to "Laurie sculled on the river."
            { "n": 4, "facts": [json!({ "about": "Laurie", "kind": "character", "fact": "Sculls the river.", "change": true })] },
            { "n": 6, "facts": [fact("the lamp", "location", "It is brass.")] },
            { "n": 7, "facts": [fact("Ink", "rule", "Ink remembers."), fact("", "rule", "x")] },
            { "n": 99, "facts": [fact("Laurie", "character", "Laurie sculled on the river.")] },
        ],
        "events": [{ "when": "", "what": "the flood" }, { "when": "Dawn", "what": "Ice" }],
    });
    let typed = Bible::read(&bible);
    assert_eq!(named_in(&typed.characters, "jo").map(|e| e.name.as_str()), Some("Jo March"), "a first name finds them");
    assert!(named_in(&typed.characters, "March").is_none(), "a surname alone is too loose");
    let p = proposals(&bible, &d, text, "c1");
    let names: Vec<_> = p.iter().map(|x| (s(x, "kind"), s(x, "name"))).collect();
    assert_eq!(
        names,
        [
            ("character".into(), "Jo March".into()),
            ("character".into(), "Laurie".into()),
            ("lore".into(), "Ink".into()),
            ("event".into(), String::new())
        ],
        "Beth only restated; the lamp has no proper name"
    );
    assert_eq!(p[0]["before"], "A writer.");
    assert_eq!(
        p[0]["facts"],
        json!([
            { "fact": "The club has found her out.", "source": "The club found her out.", "change": true },
            { "fact": "She owed Laurie.", "source": "She owed Laurie.", "change": false },
        ]),
        "invented, inferred, restated and arc facts are dropped; each keeps its sentence, and says if it's a change"
    );
    assert_eq!(p[0]["chapter"], "c1");
    assert_eq!(p[1]["existing"], false);
    assert_eq!(
        p[1]["facts"],
        json!([{ "fact": "Sculls the river.", "source": "Laurie sculled on the river.", "change": false }]),
        "the sentence that says it, not the one the model numbered; not sentence 99's copy; a new entry has no changes yet"
    );
    assert_eq!(p[3], json!({ "kind": "event", "when": "Dawn", "what": "Ice", "chapter": "c1" }));
}

#[test]
fn a_wiki_page_is_one_proposal_for_its_entry() {
    let bible = json!({ "characters": [
        { "name": "Severus Snape", "role": "teacher", "description": "Potions master.", "divergence": "Alive.", "lines": ["Turn to page 394."], "aliases": ["Sev"] },
        { "name": "Lily Evans", "description": "A witch." },
    ] });
    let page = wiki::Page {
        title: "Severus Snape (character)".into(),
        url: "https://w/wiki/Severus_Snape".into(),
        infobox: vec![
            ("Eyes".into(), "Black".into()),
            ("Job".into(), "Potions Master".into()),
            ("Alias".into(), "Half-Blood Prince; Sev".into()),
            ("Family".into(), "Tobias Snape (father); Eileen Snape (née Prince)".into()),
            ("Romances".into(), "Lily".into()),
        ],
        prose: "Snape was a half-blood wizard. He had sallow skin and black eyes. He fought in the war. He was stubborn. He spoke softly and slowly.".into(),
        relations: vec![
            ("Lily".into(), "Lily was his childhood best friend and the love of his life.".into()),
            ("Harry Potter".into(), "He loathed Harry from the start.".into()),
        ],
        lines: vec!["Turn to page 394.".into(), "Always.".into()],
    };
    let said = json!({ "sentences": [
        { "n": 1, "facts": ["Snape is a half-blood wizard.", "Snape is a duke of Spain."] },
        { "n": 2, "facts": ["... has sallow skin"] },
        { "n": 4, "facts": ["Severus Snape is stubborn."] },
    ], "voice": "Snape spoke softly and slowly." });
    let related = json!({ "relationships": [{ "n": 1, "is": "childhood best friend" }, { "n": 2, "is": "secret ally and protector" }, { "n": 9, "is": "x" }] });
    let p = wiki_proposal(&bible, "character", &page, &said, &related).unwrap();
    assert_eq!(p["name"], "Severus Snape");
    assert_eq!(p["existing"], true);
    assert_eq!(p["divergence"], "Alive.", "shown beside canon, so the author can leave out what this story changed");
    assert_eq!(
        p["facts"],
        json!([
            { "fact": "Snape is a half-blood wizard.", "source": "Snape was a half-blood wizard." },
            { "fact": "Severus Snape has sallow skin.", "source": "He had sallow skin and black eyes." },
            { "fact": "Severus Snape is stubborn.", "source": "He was stubborn." },
        ]),
        "eyes go to his look; he has a role, so the job is a fact, and restates the bible; the duke isn't on the page; sharing his name doesn't make a fact a repeat"
    );
    assert_eq!(
        p["relationships"],
        json!([
            { "with": "Lily Evans", "is": "partner; childhood best friend", "source": "Lily was his childhood best friend and the love of his life." },
            { "with": "Tobias Snape", "is": "father", "source": "From the infobox: Family" },
            { "with": "Eileen Snape", "is": "relative", "source": "From the infobox: Family" },
        ]),
        "a partner first, then kin; a maiden name is no relation; named as the bible names her, with what the section says; 'secret ally' isn't what the page says"
    );
    assert_eq!(p["look"], "Eyes: Black.");
    assert_eq!(p["aliases"], json!(["Half-Blood Prince"]), "he's already Sev");
    assert_eq!(p["role"], "", "he has one");
    assert_eq!(p["lines"], json!(["Always."]), "the line he already has is left out");
    assert_eq!(p["voice"], "Snape spoke softly and slowly.", "he has no voice yet, and this is in the page's words");
    assert_eq!(p["link"], "https://w/wiki/Severus_Snape");
    let empty =
        wiki::Page { title: "Snape".into(), url: String::new(), infobox: vec![], prose: String::new(), relations: vec![], lines: vec![] };
    assert!(wiki_proposal(&bible, "character", &empty, &json!({}), &json!({})).is_none());
}

#[test]
fn a_shorter_name_in_the_bible_is_offered_as_a_likely_match() {
    let page = wiki::Page {
        title: "Arator Windrunner".into(),
        url: String::new(),
        infobox: vec![("Race".into(), "Half-elf".into())],
        prose: String::new(),
        relations: vec![],
        lines: vec![],
    };
    let propose = |bible: Value| wiki_proposal(&bible, "character", &page, &json!({}), &json!({})).unwrap();
    let p = propose(json!({ "characters": [{ "name": "Arator" }, { "name": "Alleria" }] }));
    assert_eq!((p["existing"].clone(), p["likely"].clone()), (json!(false), json!("Arator")), "offered, not taken");
    let two = propose(json!({ "characters": [{ "name": "Arator" }, { "name": "Arator the Redeemer" }] }));
    assert_eq!(two["likely"], "", "two could be him: no guess");
    let none = propose(json!({ "characters": [{ "name": "Alleria" }] }));
    assert_eq!(none["likely"], "");
}

#[test]
fn a_big_family_gives_the_closest_and_keeps_the_rest_short() {
    // As Ginny's page lists them: parents, brothers, then her own family
    // and in-laws in one Family field, and her romances last.
    let mut family: Vec<String> =
        ["Arthur Weasley (father)", "Molly Weasley (née Prewett) (mother)"].iter().map(|s| s.to_string()).collect();
    let letters = |n: usize| ('A'..='Z').take(n);
    family.extend(letters(6).map(|c| format!("Brother{c} Weasley (older brother)")));
    family.extend(["James Potter (II) (son)".into(), "Albus Potter (son)".into(), "Lily Potter (II) (daughter)".into()]);
    family.extend(letters(20).map(|c| format!("Niece{c} Weasley (niece)")));
    family.extend(["Fleur Weasley (née Delacour) (sister-in-law)".into(), "Weasley family".into()]);
    let infobox = vec![
        ("Family".to_string(), family.join("; ")),
        ("Romances".to_string(), "Dean Thomas (ex-boyfriend); Harry Potter (husband)".to_string()),
    ];
    let b = sort_infobox(&infobox, "character", "Ginevra Weasley", None);
    let who: Vec<&str> = b.kin.iter().map(|(w, ..)| w.as_str()).collect();
    assert_eq!(b.kin.len(), KIN);
    assert_eq!(&who[..2], ["Harry Potter", "Arthur Weasley"], "her husband first, though listed last");
    assert!(who.contains(&"Lily Potter"), "all her children: {who:?}");
    assert!(!who.iter().any(|w| w.starts_with("Niece") || *w == "Dean Thomas"), "not nieces or an ex: {who:?}");
    let (label, fact) = &b.facts[0];
    assert_eq!(label, "Family", "the leftover stays in its field's place");
    assert!(fact.chars().count() <= FACT_CHARS + 3 && fact.ends_with("; …"), "{fact}");
    assert!(fact.starts_with("NieceA Weasley (niece)"), "in the order the page lists them: {fact}");
    assert_eq!(b.facts[1], ("Romances".to_string(), "Dean Thomas (ex-boyfriend)".to_string()), "the ex didn't fit");
}

#[test]
fn a_new_characters_infobox_fills_their_fields() {
    let infobox: Vec<(String, String)> = [
        ("Hair colour", "Red"),
        ("Build", "Slim."),
        ("Occupation", "Auror (formerly)"),
        ("Position", "Captain"),
        ("Nicknames", "\"Ginny\", Gin/Ginger"),
        ("Epithets", "Gin; the girl who opened the chamber in her first year"),
        ("Children", "James Potter (II) (son); Leander Prewett (possible relative); First cousin; Two paternal uncles"),
        ("Siblings", "Ron Weasley; Fred Weasley (twin brother, deceased); Percy Weasley (deceased)"),
        ("Parents", "Unnamed father; Arthur Weasley; Molly Weasley (née Prewett) (mother)"),
        ("Children", "3"),
        ("Born", "1981"),
    ]
    .iter()
    .map(|(a, b)| (a.to_string(), b.to_string()))
    .collect();
    let b = sort_infobox(&infobox, "character", "Ginevra Weasley", None);
    assert_eq!(b.look, ["Hair colour: Red.", "Build: Slim."]);
    assert_eq!(b.role, "Auror", "the first job; a second stays a fact");
    assert_eq!(b.aliases, ["Ginny", "Gin", "Ginger"]);
    assert_eq!(
        b.kin,
        [
            ("James Potter".to_string(), "son".to_string(), "Children".to_string()),
            ("Ron Weasley".to_string(), "sibling".to_string(), "Siblings".to_string()),
            ("Fred Weasley".to_string(), "twin brother, deceased".to_string(), "Siblings".to_string()),
            ("Percy Weasley".to_string(), "sibling, deceased".to_string(), "Siblings".to_string()),
            ("Arthur Weasley".to_string(), "parent".to_string(), "Parents".to_string()),
            ("Molly Weasley".to_string(), "mother".to_string(), "Parents".to_string()),
        ],
        "a note that only says how keeps what they are; a maiden name and a wiki's (II) are passed over"
    );
    assert_eq!(
        b.facts,
        [
            ("Position".to_string(), "Captain".to_string()),
            ("Epithets".to_string(), "Gin; the girl who opened the chamber in her first year".to_string()),
            ("Children".to_string(), "Leander Prewett (possible relative); First cousin; Two paternal uncles".to_string()),
            ("Parents".to_string(), "Unnamed father".to_string()),
            ("Children".to_string(), "3".to_string()),
            ("Born".to_string(), "1981".to_string())
        ],
        "an alias or role field moves only if all of it fits; of kin, what isn't one person stays"
    );
    let place = sort_infobox(&infobox, "location", "The Burrow", None);
    assert_eq!(place.facts.len(), infobox.len(), "a place's infobox stays as facts");
    assert!(has_word("her younger sister", "sister") && has_word("Twin brother, deceased", "twin brother"));
    assert!(!has_word("a person he trusted", "son") && !has_word("", "son"));
    assert_eq!(short_relation("Fleur Delacour: found her irritating.", &["Fleur Delacour"]), "found her irritating");
    let long = "Molly had a rather close relationship with Auror and fellow Order member, Nymphadora Tonks, and often invited her to dine with them all. She was welcome.";
    assert_eq!(
        short_relation(long, &["Tonks"]),
        "Molly had a rather close relationship with Auror and fellow Order member, Nymphadora Tonks, and often invited her to dine…"
    );
}

#[test]
fn a_tidy_must_be_shorter_use_the_same_words_and_say_what_it_lost() {
    let before = "Potions master. Born: 9 January 1960; Spinner's End, Cokeworth. Hair: Black. Eyes: Black. Snape was a half-blood wizard. Snape was a half-blood wizard who taught Potions. Marital: Single. He joined the Death Eaters.";
    assert_eq!(
        tidied(
            before,
            "Half-blood wizard and potions master, born 9 January 1960 at Spinner's End. Black hair and eyes. Single. A Death Eater."
        ),
        Tidied::Kept(vec!["Cokeworth".into()]),
        "what went missing; a word that only starts a sentence (Snape) or labels a fact (Hair, Marital) is not a name, and Eater is Eaters"
    );
    assert_eq!(tidied(before, before), Tidied::Unusable, "not shorter");
    assert_eq!(tidied(before, "A dragon-tamer from Norway who sings opera."), Tidied::Unusable, "words of its own");
    assert_eq!(tidied(before, " "), Tidied::Unusable);
    let Tidied::Lost(gone) = tidied(before, "A wizard who taught potions.") else { panic!("most of the names and numbers gone") };
    assert!(gone.contains(&"1960".to_string()) && gone.contains(&"Death".to_string()), "{gone:?}");
}

#[test]
fn an_infobox_labels_values_and_list_items_are_not_names() {
    let before = "Potions master. Title(s): Professor; Head of Slytherin House (formerly). Blood status: Half-blood. Wand: Unknown length, wood and core. Patronus: Doe. He taught Harry Potter.";
    let after = "Half-blood potions master and professor, once Head of Slytherin House. Patronus a doe. He taught Harry Potter.";
    assert_eq!(
        tidied(before, after),
        Tidied::Kept(vec![]),
        "Title, Blood, Unknown and the list item's Head start a label, a value or an item; Slytherin, House and Harry Potter are names and are kept"
    );
    let Tidied::Lost(gone) = tidied(before, "A potions master who taught.") else { panic!("the names are gone") };
    assert_eq!(gone, ["Slytherin", "House", "Harry", "Potter"]);
}

#[test]
fn sentences_keep_their_quote_marks() {
    assert_eq!(
        sentences("“Hummel’s coming,” she said. He said “Go.” Then left!\nA line\n\n…"),
        ["“Hummel’s coming,” she said.", "He said “Go.”", "Then left!", "A line"]
    );
}

#[test]
fn quotes_are_found_even_re_spaced() {
    let text = "é Jo dipped\n\nthe Pen. 😀 Done.";
    assert_eq!(locate(text, "Jo dipped"), Some((2, 11)));
    let (a, b) = locate(text, "“jo dipped the pen.”").unwrap();
    let units: Vec<u16> = text.encode_utf16().collect();
    assert_eq!(String::from_utf16(&units[a..b]).unwrap(), "Jo dipped\n\nthe Pen.");
    let (a, b) = locate(text, "😀 done").unwrap();
    assert_eq!(String::from_utf16(&units[a..b]).unwrap(), "😀 Done");
    let curly = "He stood at Snape’s grave — “alone”.";
    let (a, b) = locate(curly, "at Snape's grave - \"alone").unwrap();
    let units: Vec<u16> = curly.encode_utf16().collect();
    assert_eq!(String::from_utf16(&units[a..b]).unwrap(), "at Snape’s grave — “alone", "straight marks find curly ones");
    let (a, b) = locate(text, "😀 done").unwrap();
    let units: Vec<u16> = text.encode_utf16().collect();
    assert_eq!(String::from_utf16(&units[a..b]).unwrap(), "😀 Done");
    assert_eq!(locate(text, "not there"), None);
}

#[test]
fn candidates_need_a_place_a_problem_and_a_real_fact() {
    let source = "Jo cannot read. The garret never freezes.";
    let d = continuity(json!({ "issues": [
        { "quote": "so cold", "contradicts": "The story bible states that the garret never freezes.", "problem": "It never freezes." },
        { "quote": "warm", "contradicts": "never freezes", "problem": "x" },
        { "quote": "so cold", "contradicts": "never freezes", "problem": "again" },
        { "quote": "jetty", "contradicts": "The bible does not mention a jetty.", "problem": "new" },
        { "quote": "jetty", "contradicts": "Jo is a famous painter.", "problem": "made up" },
    ] }));
    assert_eq!(
        candidates("so cold at the jetty", source, &d),
        vec![json!({ "start": 0, "end": 7, "quote": "so cold", "problem": "It never freezes.", "fact": "The garret never freezes." })]
    );
}

#[test]
fn a_grounded_issue_wins_over_one_without_a_fact_on_the_same_words() {
    let d = continuity(json!({ "issues": [
        { "quote": "so cold", "contradicts": "Something not in the bible at all.", "problem": "x" },
        { "quote": "so cold", "contradicts": "The garret never freezes.", "problem": "It never freezes." },
    ] }));
    let (found, loose) = split_candidates("so cold at the jetty", "The garret never freezes.", &d);
    assert_eq!(found.len(), 1);
    assert!(loose.is_empty());
}

#[test]
fn paraphrased_facts_still_count() {
    let source = "jo bhaer (protagonist): a lighthouse keeper. she cannot read: she never learned.";
    assert!(grounded("Jo Bhaer is a lighthouse keeper who cannot read.", source));
    assert!(!grounded("Jo is a famous painter.", source));
    assert_eq!(bare("The story bible says that jo cannot read."), "Jo cannot read.");
    assert_eq!(bare("Jo cannot read."), "Jo cannot read.");
    assert_eq!(bare("Jo Bhaer cannot read, as stated in the Story Bible."), "Jo Bhaer cannot read.");
    assert_eq!(bare("Jo cannot read (Story Bible)"), "Jo cannot read.");
    assert_eq!(bare("Meg is older, according to Jo."), "Meg is older, according to Jo.", "only a source is cut");
}

/// A character page's proposal from an infobox alone.
fn from_box(infobox: Vec<(String, String)>, bible: Value) -> Value {
    let page = wiki::Page { title: "Them".into(), url: String::new(), infobox, prose: String::new(), relations: vec![], lines: vec![] };
    wiki_proposal(&bible, "character", &page, &json!({}), &json!({})).unwrap()
}
fn people(p: &Value) -> Vec<(String, String)> {
    p["relationships"].as_array().unwrap().iter().map(|r| (s(r, "with"), s(r, "is"))).collect()
}
fn pairs(xs: &[(&str, &str)]) -> Vec<(String, String)> {
    xs.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect()
}

#[test]
fn warcraft_relatives_are_each_their_own_person() {
    let r = wiki::read(wiki::tests::NPCBOX, "character", "Arator Windrunner");
    let p = from_box(r.infobox, json!({ "characters": [{ "name": "Alleria" }] }));
    assert_eq!(
        people(&p),
        pairs(&[
            ("Alleria", "mother"),
            ("Turalyon", "father"),
            ("Sylvanas", "aunt"),
            ("Vereesa", "aunt"),
            ("Giramar", "cousin"),
            ("Galadin", "cousin"),
            ("Khadgar", "\"uncle\""),
            ("Lord Grayson Shadowbreaker", "mentor"),
            ("Lor'themar Theron", "mentor"),
        ])
    );
    assert_eq!(p["role"], "Champion of the Silver Hand");
    assert_eq!(p["facts"][0]["fact"], "Titles: the Redeemer; Son of Alleria.");
}

#[test]
fn a_fandom_infobox_fills_the_same_fields() {
    let p = from_box(wiki::portable(wiki::tests::PORTABLE), json!({}));
    assert_eq!(
        people(&p),
        pairs(&[
            ("Anakin Skywalker", "parent"),
            ("Bail Organa", "adoptive father"),
            ("Rhaegar Targaryen", "father, biological"),
            ("Eddard Stark", "father, adoptive"),
            ("King of Hyrule", "father"),
            ("Homer Simpson", "parent"),
            ("Marge Simpson", "parent"),
            ("Amber Simpson", "former stepmother"),
        ])
    );
    // A sub-heading isn't one of their names.
    assert_eq!(p["aliases"], json!(["Tony Stark", "Iron Man", "The Mechanic"]));
}

#[test]
fn family_fields_read_the_way_popular_wikis_write_them() {
    let kin = |label: &str, value: &str| people(&from_box(vec![(label.into(), value.into())], json!({})));
    // Labels: plurals in brackets, numbered copies, underscores.
    assert_eq!(kin("Child(ren)", "Ciri (adopted daughter)"), pairs(&[("Ciri", "adopted daughter")]));
    assert_eq!(kin("Grandparent2", "Prentice"), pairs(&[("Prentice", "grandparent")]));
    assert_eq!(kin("Lover(s)", "Ygritte"), pairs(&[("Ygritte", "partner")]));
    // A heading's relation, where the people don't give their own.
    assert_eq!(
        kin("Relatives", "Siblings: Bart Simpson and Maggie Simpson (deceased)"),
        pairs(&[("Bart Simpson", "sibling"), ("Maggie Simpson", "sibling, deceased")])
    );
    assert_eq!(kin("Sibling(s)", "Half-siblings: Rhaenys Targaryen"), pairs(&[("Rhaenys Targaryen", "half-sibling")]));
    // A how, said alone, goes with the field's relation.
    assert_eq!(kin("Romances", "Lily Potter (unrequited)"), pairs(&[("Lily Potter", "partner, unrequited")]));
    assert_eq!(kin("Parent(s)", "Cliegg Lars (step-father)"), pairs(&[("Cliegg Lars", "step-father")]));
    // Houses, clans and teams are no one person.
    assert!(kin("Family", "House of Organa; Stormcloak Clan; Team Avatar").is_empty());
    // "Jedi Master" keeps its capitals; "Mentor" doesn't.
    assert_eq!(
        kin("Masters", "Obi-Wan Kenobi (Jedi Master); Mon Mothma (Mentor)"),
        pairs(&[("Obi-Wan Kenobi", "Jedi Master"), ("Mon Mothma", "mentor")])
    );
    let aliases = |v: &str| from_box(vec![("Other names".into(), v.into())], json!({}))["aliases"].clone();
    assert_eq!(aliases("Strider; See below"), json!(["Strider"]));
    let many: Vec<String> = (1..=30).map(|i| format!("Name{}", char::from(b'A' + i as u8 % 26))).collect();
    assert_eq!(aliases(&many.join("; ")).as_array().unwrap().len(), ALIASES, "forty codenames are a list, not names to know");
}
