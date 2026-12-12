//! The language a book is written in. It's kept as a language tag ("el",
//! "pt-BR") in book.json; an empty tag is English, as every book was before
//! there was a choice. The prompts themselves stay in English, which small
//! models follow best, and a line in the system message says what to write in.

use serde::Serialize;

use super::message::{Message, Messages, Role};

/// The languages offered when a book is made, by tag and English name. Any
/// other tag a book.json holds still works; the model is given the tag.
#[derive(Debug, Clone, Copy, Serialize)]
pub struct Language {
    pub code: &'static str,
    pub name: &'static str,
}

pub const LANGUAGES: [Language; 26] = [
    Language { code: "en", name: "English" },
    Language { code: "ar", name: "Arabic" },
    Language { code: "zh", name: "Chinese" },
    Language { code: "cs", name: "Czech" },
    Language { code: "da", name: "Danish" },
    Language { code: "nl", name: "Dutch" },
    Language { code: "fi", name: "Finnish" },
    Language { code: "fr", name: "French" },
    Language { code: "de", name: "German" },
    Language { code: "el", name: "Greek" },
    Language { code: "he", name: "Hebrew" },
    Language { code: "hi", name: "Hindi" },
    Language { code: "hu", name: "Hungarian" },
    Language { code: "id", name: "Indonesian" },
    Language { code: "it", name: "Italian" },
    Language { code: "ja", name: "Japanese" },
    Language { code: "ko", name: "Korean" },
    Language { code: "nb", name: "Norwegian" },
    Language { code: "pl", name: "Polish" },
    Language { code: "pt", name: "Portuguese" },
    Language { code: "ro", name: "Romanian" },
    Language { code: "ru", name: "Russian" },
    Language { code: "es", name: "Spanish" },
    Language { code: "sv", name: "Swedish" },
    Language { code: "tr", name: "Turkish" },
    Language { code: "uk", name: "Ukrainian" },
];

/// The tag as exports write it: the book's own, or "en".
pub fn tag(code: &str) -> &str {
    let code = code.trim();
    if code.is_empty() { "en" } else { code }
}

/// The tag's `lang` and `dir` attributes for an HTML element.
pub fn html_attrs(code: &str) -> String {
    let lang = tag(code).replace('"', "");
    let dir = if is_rtl(code) { " dir=\"rtl\"" } else { "" };
    format!("lang=\"{lang}\"{dir}")
}

/// Whether the language is written right to left.
pub fn is_rtl(code: &str) -> bool {
    matches!(primary(tag(code)).as_str(), "ar" | "he" | "fa" | "ur" | "yi")
}

/// Whether a book is in English, the language the prompts are written in.
pub fn is_english(code: &str) -> bool {
    primary(tag(code)) == "en"
}

fn primary(code: &str) -> String {
    code.split(['-', '_']).next().unwrap_or("").to_ascii_lowercase()
}

/// The language's English name, or the tag itself for one not in the list,
/// which a model still understands ("pt-BR", "gsw").
pub fn name(code: &str) -> String {
    let p = primary(tag(code));
    LANGUAGES.iter().find(|l| l.code == p).map_or_else(|| tag(code).to_string(), |l| l.name.to_string())
}

/// What the model is told about the book's language, if it isn't English.
/// `json` says the answer is JSON, whose field names stay as asked.
pub fn instruction(code: &str, json: bool) -> Option<String> {
    if is_english(code) {
        return None;
    }
    let lang = name(code);
    let keys = if json { " Keep the JSON field names exactly as given, in English." } else { "" };
    Some(format!(
        "The book is written in {lang}. Write everything in {lang}: the book's own text, and any notes, names or questions for the author.{keys}"
    ))
}

/// Add the language line to the system message, or start with one.
pub fn tell(messages: &mut Messages, code: &str, json: bool) {
    let Some(line) = instruction(code, json) else { return };
    match messages.iter_mut().find(|m| m.role == Role::System) {
        Some(m) => {
            m.content.push_str("\n\n");
            m.content.push_str(&line);
        }
        None => messages.insert(0, Message::system(line)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn english_books_are_told_nothing() {
        for code in ["", " ", "en", "en-GB", "EN_us"] {
            assert!(instruction(code, true).is_none(), "{code:?}");
        }
        let mut m = vec![Message::system("Plan."), Message::user("Go.")];
        tell(&mut m, "", false);
        assert_eq!(m[0].content, "Plan.");
    }

    #[test]
    fn other_languages_are_named_in_the_system_message() {
        let mut m = vec![Message::system("Plan."), Message::user("Go.")];
        tell(&mut m, "el", true);
        assert!(m[0].content.starts_with("Plan.\n\nThe book is written in Greek."));
        assert!(m[0].content.ends_with("in English."), "JSON keys stay as asked");
        assert_eq!(m[1].content, "Go.");
        let mut bare = vec![Message::user("Go.")];
        tell(&mut bare, "pt-BR", false);
        assert_eq!(bare[0].role, Role::System);
        assert!(bare[0].content.contains("in Portuguese"));
        assert_eq!(name("gsw"), "gsw", "an unlisted tag is given as it is");
        assert_eq!(tag(""), "en");
    }
}
