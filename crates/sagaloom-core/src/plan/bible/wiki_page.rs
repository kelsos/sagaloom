//! A wiki page read into a bible entry: its infobox sorted into fields,
//! kin and status, and the facts the model found in its text.

use super::*;

/// Most facts taken from one wiki page.
pub(super) const FROM_A_PAGE: usize = 30;

/// Most of those that come straight from its infobox.
pub(super) const ALIASES: usize = 10;
pub(super) const INFOBOX_FACTS: usize = 12;

/// Longest infobox value kept as a fact. The wiki reader keeps more, so a
/// long family list can still be read to its end.
pub(super) const FACT_CHARS: usize = 250;

/// A fact as a sentence about `name`: models sometimes leave the subject
/// out ("... was a wizard", "was a wizard").
pub(super) fn named(fact: &str, name: &str) -> String {
    let f = fact.trim().trim_start_matches(['.', '…', ' ']).trim();
    if f.chars().next().is_some_and(char::is_lowercase) { format!("{name} {f}") } else { f.to_string() }
}

/// What a character's infobox field fills in, beyond a fact for the
/// description.
#[derive(Debug, PartialEq)]
pub(super) enum Field {
    /// Hair, eyes, height: their look.
    Look,
    /// Nicknames, other names.
    Aliases,
    /// What they do: a role, if the entry has none.
    Role,
    /// People they're kin or close to, and what each is when the field
    /// doesn't say ("Spouse: Molly" is a spouse).
    Kin(&'static str),
}

/// The field an infobox label names ("Eye colour", "Also known as",
/// "Siblings"), if it's one a character entry has a place for.
pub(super) fn field(label: &str) -> Option<Field> {
    // "Parent(s)", "Grandparent2", "hair_color": one field each.
    let l = label.to_lowercase().replace('_', " ");
    let l = l.trim_end_matches(|c: char| c.is_ascii_digit());
    let l = ["(s)", "(es)", "(ren)"].iter().fold(l, |l, end| l.trim_end_matches(end)).trim();
    let kin = |is| Some(Field::Kin(is));
    match l {
        "hair" | "hair colour" | "hair color" | "eye" | "eyes" | "eye colour" | "eye color" | "height" | "weight" | "mass" | "skin"
        | "skin colour" | "skin color" | "complexion" | "build" | "appearance" => Some(Field::Look),
        "alias" | "aliases" | "alias(es)" | "current alias" | "main alias" | "main aliases" | "other aliases" | "real name"
        | "full name" | "aka" | "a.k.a." | "nickname" | "nicknames" | "also known as" | "other names" | "othernames" | "other name"
        | "altname" | "alt name" | "epithet" | "epithets" => Some(Field::Aliases),
        "occupation" | "occupations" | "job" | "profession" | "position" | "positions" => Some(Field::Role),
        "family" | "family members" | "relatives" | "relative" | "other relative" | "other relatives" | "famconnect" | "relationships" => {
            kin("relative")
        }
        "other relations" | "friends" => kin("friend"),
        "parents" | "parent" | "parentage" => kin("parent"),
        "adoptive father" => kin("adoptive father"),
        "adoptive mother" => kin("adoptive mother"),
        "adoptive sibling" | "adoptive siblings" => kin("adoptive sibling"),
        "half-siblings" | "half-sibling" => kin("half-sibling"),
        "father" => kin("father"),
        "mother" => kin("mother"),
        "spouse" | "spouses" => kin("spouse"),
        "husband" | "husbands" => kin("husband"),
        "wife" | "wives" => kin("wife"),
        "partner" | "partners" | "romances" | "romance" | "lover" | "lovers" | "love interest" | "love interests" => kin("partner"),
        "children" | "child" | "child(ren)" | "offspring" => kin("child"),
        "son" | "sons" => kin("son"),
        "daughter" | "daughters" => kin("daughter"),
        "siblings" | "sibling" => kin("sibling"),
        "brother" | "brothers" => kin("brother"),
        "sister" | "sisters" => kin("sister"),
        "grandparent" | "grandparents" => kin("grandparent"),
        "grandchildren" => kin("grandchild"),
        "mentor" | "mentors" | "master" | "masters" | "teacher" | "teachers" => kin("mentor"),
        "apprentice" | "apprentices" | "students" | "pupils" => kin("apprentice"),
        _ => None,
    }
}

/// An infobox value's items: split at ";" and ",", not inside brackets
/// ("Tobias Snape (father, deceased); Eileen Snape" is two).
pub(super) fn items(v: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let (mut depth, mut start) = (0i32, 0);
    for (i, c) in v.char_indices() {
        match c {
            '(' | '[' => depth += 1,
            ')' | ']' => depth -= 1,
            ';' | ',' | '·' | '•' if depth <= 0 => {
                out.push(v[start..i].trim());
                start = i + c.len_utf8();
            }
            _ => {}
        }
    }
    out.push(v[start..].trim());
    out.retain(|x| !x.is_empty());
    out
}

/// A family field's items, one per person where the wiki shares a note
/// out: "Giramar, Galadin (cousins)" is "Giramar (cousin)" and "Galadin
/// (cousin)", "Sylvanas and Vereesa (aunts)" two aunts.
pub(super) fn kin_items(v: &str) -> Vec<(String, Option<String>)> {
    let mut out = Vec::new();
    for segment in v.split(';') {
        // "Parents: Homer Simpson and Marge Simpson": the heading says what
        // they are, where they don't say it themselves.
        let said = segment.trim().split_once(": ").map(|(h, _)| h.trim()).filter(|h| {
            h.split_whitespace().count() <= 3
                && h.split(|c: char| !c.is_alphanumeric()).any(|w| DESCRIBES.contains(&w.to_lowercase().as_str()))
        });
        let said = said.map(|h| lower_first(&singular(&h.to_lowercase())));
        // "Formerly: Mary Jane Watson (wife)" is a former wife.
        let (segment, former) = match segment.trim().split_once(": ") {
            Some((head, rest)) if FORMER.contains(&head.trim().to_lowercase().as_str()) => (rest, true),
            _ => (unheaded(segment), false),
        };
        let mark = |i: &str| match (former, i.rfind('(').filter(|_| i.trim_end().ends_with(')'))) {
            (false, _) => i.to_string(),
            (true, Some(at)) => format!("{}(former {}", &i[..at], &i[at + 1..]),
            (true, None) => format!("{i} (formerly)"),
        };
        let names: Vec<String> = items(segment).iter().flat_map(|i| outside(i, " and ")).map(mark).collect();
        let note = |i: &str| i.rfind('(').filter(|_| i.trim_end().ends_with(')')).map(|at| i[at..].to_string());
        // Only a relation is shared: in "Bart and Maggie (deceased)" only
        // Maggie is.
        let relation = |n: &str| n.split(|c: char| !c.is_alphanumeric()).any(|w| DESCRIBES.contains(&singular(&w.to_lowercase()).as_str()));
        let shared = names
            .last()
            .and_then(|l| note(l))
            .filter(|n| names.len() > 1 && relation(n) && names[..names.len() - 1].iter().all(|n| note(n).is_none()));
        match shared {
            Some(n) => {
                let one = format!("({})", singular(n.trim_matches(['(', ')', ' '])));
                let last = names.len() - 1;
                out.extend(names.iter().enumerate().map(|(i, x)| {
                    let x = if i == last { x[..x.rfind('(').unwrap_or(x.len())].trim_end() } else { x.as_str() };
                    (format!("{x} {one}"), said.clone())
                }));
            }
            None => out.extend(names.into_iter().map(|n| (n, said.clone()))),
        }
    }
    out
}

/// An item without the sub-heading a wiki lists it under: "Ancestors:
/// Elias Parker" is Elias Parker, "Formerly: Oscorp" stays as it is.
pub(super) fn unheaded(item: &str) -> &str {
    match item.split_once(": ") {
        Some((head, rest))
            if head.split_whitespace().count() <= 8 && !head.contains('(') && !FORMER.contains(&head.trim().to_lowercase().as_str()) =>
        {
            rest.trim()
        }
        _ => item.trim(),
    }
}

/// Sub-headings that say something of what follows, so stay.
pub(super) const FORMER: &[&str] = &["formerly", "former", "previously", "deceased"];

/// `s` split at `sep` where it isn't inside brackets.
pub(super) fn outside<'a>(s: &'a str, sep: &str) -> Vec<&'a str> {
    let (mut out, mut depth, mut start) = (Vec::new(), 0i32, 0);
    for (i, c) in s.char_indices() {
        match c {
            '(' | '[' => depth += 1,
            ')' | ']' => depth -= 1,
            _ if depth == 0 && i >= start && s[i..].starts_with(sep) => {
                out.push(s[start..i].trim());
                start = i + sep.len();
            }
            _ => {}
        }
    }
    out.push(s[start..].trim());
    out.retain(|x| !x.is_empty());
    out
}

/// "aunts" as "aunt", "children" as "child", "brothers-in-law" as
/// "brother-in-law"; a note of more words as it is.
pub(super) fn singular(note: &str) -> String {
    if note.contains(' ') {
        return note.to_string();
    }
    // "half-siblings" is plural at the end, "brothers-in-law" at the start.
    if let Some((pre, rest)) = note.split_once('-')
        && ["half", "step", "great", "grand", "foster"].contains(&pre)
    {
        return format!("{pre}-{}", singular(rest));
    }
    let (head, tail) = note.split_once('-').map_or((note, ""), |(h, t)| (h, t));
    let head = match head {
        "children" => "child".to_string(),
        h if h.ends_with('s') && !h.ends_with("ss") && h.len() > 3 => h[..h.len() - 1].to_string(),
        h => h.to_string(),
    };
    if tail.is_empty() { head } else { format!("{head}-{tail}") }
}

/// "Tobias Snape (father)" as ("Tobias Snape", "father"); without a note,
/// or with only a maiden name ("née Prince"), `fallback`. None for what
/// isn't one named person: "Unnamed father", "Weasley family", "3 sons".
pub(super) fn person(item: &str, fallback: &str) -> Option<(String, String)> {
    // Each note in brackets; a maiden name says nothing of what they are:
    // "Eileen Snape (née Prince) (mother)" is a mother.
    let mut parts = item.split('(');
    let who = parts.next().unwrap_or_default();
    // "(II)" tells namesakes apart on the wiki; it says nothing of them.
    let numeral = |n: &str| n.chars().all(|c| "IVX".contains(c));
    let notes: Vec<String> =
        parts.map(|n| n.split(')').next().unwrap_or_default().trim()).filter(|n| !n.is_empty() && !numeral(n)).map(lower_first).collect();
    // "(possible relative)", "(in alternate timeline)": not who they are in the story.
    if notes.iter().any(|n| has_word(n, "possible") || has_word(n, "possibly") || has_word(n, "alternate")) {
        return None;
    }
    let maiden = |n: &str| ["née", "nee", "born"].contains(&n.split([' ', ',', '-']).next().unwrap_or_default());
    let note = notes.iter().find(|n| !maiden(n)).cloned().unwrap_or_default();
    let who = who.trim().trim_matches(['"', '“', '”', '†', '.', ' ']).to_string();
    let words: Vec<&str> = who.split_whitespace().collect();
    let lower = who.to_lowercase();
    let named = who.chars().next().is_some_and(char::is_uppercase) && !who.chars().any(|c| c.is_ascii_digit());
    let vague = ["unnamed", "unknown", "various", "several", "many", "numerous", "an ", "a ", "the "].iter().any(|w| lower.starts_with(w));
    let group = words.iter().any(|w| wiki::GROUPS.contains(&w.to_lowercase().as_str()));
    // "First cousin", "Two paternal uncles", "Father": someone the wiki doesn't name.
    let described = lower.split(|c: char| !c.is_alphanumeric()).any(|w| DESCRIBES.contains(&w));
    if !named || vague || group || described || words.len() > 5 {
        return None;
    }
    let first = note.split([' ', ',', '-']).next().unwrap_or_default();
    // "(deceased)" or "(biological)" says how, not what: "sibling,
    // deceased". "(adoptive father)" says what.
    let relation = note.split(|c: char| !c.is_alphanumeric()).any(|w| DESCRIBES.contains(&w.to_lowercase().as_str()));
    let status = STATUS.contains(&first) && !relation;
    let is = if note.is_empty() {
        fallback.to_string()
    } else if status {
        format!("{fallback}, {note}")
    } else {
        note
    };
    Some((who, is))
}

/// Words that make an infobox item a description of someone unnamed, not
/// a name: "Maternal grandfather", "Two brothers-in-law", "Possible relative".
pub(super) const DESCRIBES: &[&str] = &[
    "stepfather",
    "stepmother",
    "stepson",
    "stepdaughter",
    "stepbrother",
    "stepsister",
    "father",
    "mother",
    "parent",
    "parents",
    "brother",
    "brothers",
    "sister",
    "sisters",
    "sibling",
    "siblings",
    "son",
    "sons",
    "daughter",
    "daughters",
    "child",
    "children",
    "husband",
    "wife",
    "spouse",
    "uncle",
    "uncles",
    "aunt",
    "aunts",
    "cousin",
    "cousins",
    "nephew",
    "nephews",
    "niece",
    "nieces",
    "grandfather",
    "grandmother",
    "grandparents",
    "grandson",
    "granddaughter",
    "relative",
    "relatives",
    "in",
    "law",
    "or",
    "possible",
    "maternal",
    "paternal",
    "first",
    "second",
    "two",
    "three",
    "four",
    "five",
    "six",
    "seven",
    "eight",
    "nine",
    "ten",
];

/// Most kin taken from one infobox: the closest come first, and a card of
/// forty second cousins helps no one.
pub(super) const KIN: usize = 12;

/// Words a note in brackets can start with that say how someone is kin, not
/// what: "(deceased)", "(formerly)", "(step-)".
pub(super) const STATUS: &[&str] = &[
    "deceased",
    "dead",
    "late",
    "formerly",
    "former",
    "divorced",
    "estranged",
    "separated",
    "widowed",
    "adoptive",
    "adopted",
    "step",
    "half",
    "presumed",
    "possibly",
    "biological",
    "foster",
    "legal",
    "unrequited",
    "†",
];

/// Whether `text` says `phrase` in whole words: "son" is in "her son" but
/// not in "a person".
pub(super) fn has_word(text: &str, phrase: &str) -> bool {
    let split = |s: &str| s.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(str::to_lowercase).collect::<Vec<_>>();
    let (t, p) = (split(text), split(phrase));
    !p.is_empty() && t.windows(p.len()).any(|w| w == p.as_slice())
}

pub(super) fn lower_first(s: &str) -> String {
    // "Jedi Master" is a name for it; "Mentor" is a word.
    if s.split_whitespace().skip(1).any(|w| w.chars().next().is_some_and(char::is_uppercase)) {
        return s.to_string();
    }
    let mut c = s.chars();
    c.next().map(|f| f.to_lowercase().chain(c).collect()).unwrap_or_default()
}

/// A character's infobox sorted into what goes where: facts for the
/// description, and the rest to the entry's own fields.
#[derive(Debug, Default, PartialEq)]
pub(super) struct Boxed {
    pub(super) facts: Vec<(String, String)>,
    /// "Hair: Black." for their look.
    pub(super) look: Vec<String>,
    pub(super) aliases: Vec<String>,
    pub(super) role: String,
    /// Each person, what they are to them, and the field that said so.
    pub(super) kin: Vec<(String, String, String)>,
}

/// Sort `infobox` for a `kind` of entry about `name` (already in the bible
/// as `existing`, if it is). Only a character's fields move: a place's
/// infobox stays as facts. A field moves only if all of it fits where it
/// goes; "Family: the Weasleys" stays a fact.
pub(super) fn sort_infobox(infobox: &[(String, String)], kind: &str, name: &str, existing: Option<&Entry>) -> Boxed {
    let mut out = Boxed::default();
    let own = |n: &str| key(n) == key(name) || existing.is_some_and(|e| named_in([e], n).is_some());
    let had_aliases: &[String] = existing.map_or(&[], |e| e.aliases.as_slice());
    let has_role = existing.is_some_and(|e| !e.role.trim().is_empty());
    let mut kin: Vec<Kin> = Vec::new();
    // Family items that stay facts, by where they stood.
    let mut rest: Vec<((usize, usize), String)> = Vec::new();
    for (label, value) in infobox {
        let moved = match field(label).filter(|_| kind == "character") {
            Some(Field::Look) => {
                let end = if value.ends_with(['.', '!', '?']) { "" } else { "." };
                out.look.push(format!("{label}: {value}{end}"));
                true
            }
            Some(Field::Aliases) => {
                // "Snivellus/Snivelly" is two.
                // "See below" points at the page, not at a name.
                let all: Vec<&str> = items(value)
                    .into_iter()
                    .map(unheaded)
                    .flat_map(|a| a.split('/'))
                    .filter(|a| !a.trim().to_lowercase().starts_with("see "))
                    .collect();
                let names: Vec<String> = all
                    .iter()
                    .map(|a| a.split('(').next().unwrap_or_default().trim().trim_matches(['"', '“', '”', '\'']).trim().to_string())
                    .filter(|a| !a.is_empty() && a.split_whitespace().count() <= 6)
                    .collect();
                let whole = !names.is_empty() && names.len() == all.len();
                if whole {
                    for a in &names {
                        let dup = own(a) || had_aliases.iter().chain(&out.aliases).any(|h| key(h) == key(a));
                        // A comic hero's forty codenames are a list, not names to know them by.
                        if !dup && out.aliases.len() < ALIASES {
                            out.aliases.push(a.clone());
                        }
                    }
                }
                whole
            }
            Some(Field::Role) => {
                let all = items(value);
                // One job is a role; a list of them is a fact.
                if let [one] = all.as_slice()
                    && !has_role
                    && out.role.is_empty()
                {
                    out.role = one.split('(').next().unwrap_or_default().trim().to_string();
                    !out.role.is_empty()
                } else {
                    false
                }
            }
            Some(Field::Kin(fallback)) => {
                // The people go to relationships, chosen once every field is
                // read; what isn't one person ("Prince family") stays a fact
                // in this field's place, so nothing is lost.
                let slot = out.facts.len();
                out.facts.push((label.clone(), String::new()));
                for (i, said) in kin_items(value) {
                    let at = (slot, rest.len() + kin.len());
                    match person(&i, said.as_deref().unwrap_or(fallback)).filter(|(w, _)| !own(w)) {
                        Some((who, is)) => kin.push(Kin { who, is, label: label.clone(), at, item: i }),
                        None => rest.push((at, i)),
                    }
                }
                true
            }
            None => false,
        };
        if !moved {
            out.facts.push((label.clone(), capped(value)));
        }
    }
    // The closest first: a husband, then parents, siblings and children,
    // then the rest of the family, as far as `KIN` goes. Each field lists
    // its people closest first, and the sort keeps that order.
    kin.sort_by_key(|k| closeness(&k.is));
    for k in kin {
        if out.kin.iter().any(|(w, ..)| key(w) == key(&k.who)) {
            continue;
        }
        if out.kin.len() < KIN {
            out.kin.push((k.who, k.is, k.label));
        } else {
            rest.push((k.at, k.item));
        }
    }
    rest.sort_by_key(|(at, _)| *at);
    for (slot, fact) in out.facts.iter_mut().enumerate() {
        let mine: Vec<&str> = rest.iter().filter(|((s, _), _)| *s == slot).map(|(_, i)| i.as_str()).collect();
        if !mine.is_empty() {
            fact.1 = capped(&mine.join("; "));
        }
    }
    out.facts.retain(|(_, v)| !v.is_empty());
    out
}

/// A person from an infobox's family fields, before the closest are chosen:
/// who, what they are, the field, where the item stood (the fact slot and
/// its place there), and the item as written, to go back in the fact.
pub(super) struct Kin {
    pub(super) who: String,
    pub(super) is: String,
    pub(super) label: String,
    pub(super) at: (usize, usize),
    pub(super) item: String,
}

/// How close what someone is to them is: 0 for a spouse or partner, 1 for
/// parents, siblings and children, 2 for the rest ("sister-in-law",
/// "grandson", "uncle", "ex-boyfriend").
pub(super) fn closeness(is: &str) -> u8 {
    let any = |words: &[&str]| words.iter().any(|w| has_word(is, w));
    if any(&["in law", "ex", "former", "formerly"]) {
        2
    } else if any(&["spouse", "husband", "wife", "partner", "boyfriend", "girlfriend", "fiance", "fiancé", "fiancee", "lover"]) {
        0
    } else if any(&["father", "mother", "parent", "son", "daughter", "child", "brother", "sister", "sibling", "twin"]) {
        1
    } else {
        2
    }
}

/// An infobox value short enough for a fact: cut at the last item that
/// fits, with "…" for what's left out.
pub(super) fn capped(value: &str) -> String {
    if value.chars().count() <= FACT_CHARS {
        return value.to_string();
    }
    let cut: String = value.chars().take(FACT_CHARS).collect();
    let cut = cut.rfind("; ").map_or(cut.as_str(), |i| &cut[..i]);
    format!("{cut}; …")
}

/// A wiki page as a proposal for one entry: its infobox fields as they
/// stand, then what the model read from its prose (`said`, sentence by
/// sentence, each fact in the page's words and sourced to the sentence it
/// came from). For a character, also the people in its Relationships
/// section with what the model says each is to them (`related`, kept only in
/// the words the page uses), the lines the page shows them saying, and how
/// they speak. What the entry already has is dropped. The page's link goes
/// with it, for attribution. None if there's nothing new.
pub fn wiki_proposal(bible: &Bible, kind: &str, page: &wiki::Page, said: &WikiFacts, related: &WikiRelations) -> Option<Value> {
    let list = of_kind(bible, kind);
    // "Severus Snape (character)" is Severus Snape.
    let name = page.title.split(" (").next().unwrap_or(&page.title).trim();
    let existing = named_in(list.iter().copied(), name);
    // The other way round: "Arator" in the bible may be "Arator Windrunner"
    // on the wiki. Only a guess, so it's offered, not taken: the one entry
    // that goes by a name the wiki's name would be called in prose.
    let likely = if existing.is_some() {
        String::new()
    } else {
        let theirs = relevance::terms(&Entry { name: name.to_string(), ..Entry::default() });
        let hits: Vec<&&Entry> = list.iter().filter(|e| relevance::terms(e).iter().any(|t| theirs.contains(t))).collect();
        if let [one] = hits.as_slice() { one.name.clone() } else { String::new() }
    };
    let known = existing.map(known_of).unwrap_or_default();
    let names = existing.map_or(name.to_string(), names_of);
    let numbered = sentences(&page.prose);
    let read = said.sentences.iter().flat_map(|n| {
        n.facts.iter().map(|f| named(f, name)).filter(|f| backed(f, &page.prose, &names)).filter_map(|f| {
            let source = source_of(&numbered, &f, n.n)?;
            Some((f, source.to_string()))
        })
    });
    let sorted = sort_infobox(&page.infobox, kind, name, existing);
    // Enough of the infobox to leave room for what the prose says.
    let boxed = sorted.facts.iter().take(INFOBOX_FACTS).map(|(k, v)| (format!("{k}: {v}"), "From the infobox".to_string()));
    let mut facts: Vec<(String, String)> = Vec::new();
    for (mut fact, source) in boxed.chain(read) {
        if fact.is_empty() || facts.len() >= FROM_A_PAGE {
            continue;
        }
        // A shortened family list ends in "…" already.
        if !fact.ends_with(['.', '!', '?', '…']) {
            fact.push('.');
        }
        if adds(&fact, &known, &facts, &names) {
            facts.push((fact, source));
        }
    }
    // Who they are to each person, in the page's words.
    let had = existing.map_or(&[][..], |e| e.relationships.as_slice());
    let characters = &bible.characters;
    let mut relationships: Vec<Value> = Vec::new();
    // Kin from the infobox first: "father", as the field says.
    for (who, is, label) in &sorted.kin {
        let with = named_in(characters, who).map_or(who.clone(), |e| e.name.clone());
        let known = had.iter().any(|h| key(&h.with) == key(&with) && has_word(&h.is, is));
        if !known {
            relationships.push(json!({ "with": with, "is": is, "source": format!("From the infobox: {label}") }));
        }
    }
    for r in &related.relationships {
        let Some((who, text)) = r.n.and_then(|n| page.relations.get((n as usize).wrapping_sub(1))) else { continue };
        // "Harry Potter, whom he loathed" is "whom he loathed".
        let with = named_in(characters, who).map_or(who.clone(), |e| e.name.clone());
        let is = short_relation(&r.is, &[who, &with]);
        let known = had.iter().any(|h| key(&h.with) == key(&with) && key(&h.is) == key(&is));
        // Looser than a fact: a few words summing up a paragraph, and the
        // paragraph is shown beside them for the author to judge.
        let rooted = mostly_in(&without_names(&is, &format!("{names} {who}")), text, 0.4);
        if is.is_empty() || known || !rooted {
            continue;
        }
        let source: String = text.chars().take(200).collect();
        match relationships.iter_mut().find(|x| key(&s(x, "with")) == key(&with)) {
            // Kin from the infobox, and what the section says: "father; resented
            // him", or just "her younger sister" when that says "sister" already.
            Some(x) if x["source"].as_str().is_some_and(|s| s.starts_with("From the infobox")) => {
                let kin = s(x, "is");
                x["is"] = json!(if has_word(&is, &kin) { is } else { format!("{kin}; {is}") });
                x["source"] = json!(source);
            }
            Some(_) => {}
            None => relationships.push(json!({ "with": with, "is": is, "source": source })),
        }
    }
    let lines: Vec<&String> = page.lines.iter().filter(|l| !existing.is_some_and(|e| e.lines.contains(l))).collect();
    let voice = said.voice.trim().to_string();
    let voice = if kind == "character"
        && !voice.is_empty()
        && backed(&voice, &page.prose, &names)
        && existing.is_none_or(|e| e.voice.trim().is_empty())
    {
        voice
    } else {
        String::new()
    };
    // Their look from the infobox, less what the entry already says.
    let had_look = existing.map(|e| e.look.as_str()).unwrap_or_default();
    let look: Vec<&String> = sorted.look.iter().filter(|l| adds(l, &format!("{had_look} {known}"), &[], &names)).collect();
    let look = look.iter().map(|l| l.as_str()).collect::<Vec<_>>().join(" ");
    let something = !facts.is_empty()
        || !relationships.is_empty()
        || !lines.is_empty()
        || !voice.is_empty()
        || !look.is_empty()
        || !sorted.aliases.is_empty()
        || !sorted.role.is_empty();
    something.then(|| {
        json!({
            "kind": kind,
            "name": existing.map_or(name, |e| e.name.as_str()),
            "existing": existing.is_some(),
            "likely": likely,
            "before": existing.map(|e| e.description.as_str()).unwrap_or_default(),
            "divergence": existing.map(|e| e.divergence.as_str()).unwrap_or_default(),
            "facts": facts.into_iter().map(|(fact, source)| json!({ "fact": fact, "source": source })).collect::<Vec<_>>(),
            "relationships": relationships,
            "lines": lines,
            "voice": voice,
            "aliases": sorted.aliases,
            "look": look,
            "role": sorted.role,
            "link": page.url,
        })
    })
}

/// Most words a relationship says: models asked for a few sometimes copy
/// the whole paragraph.
pub(super) const RELATION_WORDS: usize = 20;

/// What the model says someone is to them, without their name in front
/// ("Fleur Delacour: whom she found irritating") and cut to its first
/// sentence and `RELATION_WORDS`.
pub(super) fn short_relation(is: &str, names: &[&str]) -> String {
    let mut is = is.trim();
    for n in names {
        for sep in [": ", ", ", " - "] {
            is = is.strip_prefix(&format!("{n}{sep}")).unwrap_or(is);
        }
    }
    let first = is.split_inclusive(". ").next().unwrap_or(is).trim().trim_end_matches('.');
    let words: Vec<&str> = first.split_whitespace().collect();
    if words.len() > RELATION_WORDS { format!("{}…", words[..RELATION_WORDS].join(" ")) } else { first.to_string() }
}
