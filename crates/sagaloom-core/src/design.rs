//! Book design (design.json) and art placements (art.json). The fields and
//! the values each may take are part of the book format; everything is
//! clamped on the way in.
//! The design is read in two places: the page preview and the EPUB export.

use std::sync::LazyLock;

use serde_json::{Value, json};

use crate::json::{arr_ref, clip, or, overlay, s, to_num};
use crate::store::{is_id_char, new_id};

struct Trim {
    id: &'static str,
    label: &'static str,
    w: f64,
    h: f64,
}

/// Common print-on-demand trim sizes, in inches.
const TRIMS: &[Trim] = &[
    Trim { id: "4.25x6.87", label: "Mass-market paperback, 4.25 × 6.87 in", w: 4.25, h: 6.87 },
    Trim { id: "5x8", label: "Small trade, 5 × 8 in", w: 5.0, h: 8.0 },
    Trim { id: "5.25x8", label: "Trade novel, 5.25 × 8 in", w: 5.25, h: 8.0 },
    Trim { id: "5.5x8.5", label: "Digest, 5.5 × 8.5 in", w: 5.5, h: 8.5 },
    Trim { id: "a5", label: "A5, 148 × 210 mm", w: 5.83, h: 8.27 },
    Trim { id: "6x9", label: "US trade, 6 × 9 in", w: 6.0, h: 9.0 },
    Trim { id: "6.14x9.21", label: "Royal, 6.14 × 9.21 in", w: 6.14, h: 9.21 },
    Trim { id: "b5", label: "B5, 176 × 250 mm", w: 6.93, h: 9.84 },
    Trim { id: "8x8", label: "Square picture book, 8 × 8 in", w: 8.0, h: 8.0 },
    Trim { id: "8.5x8.5", label: "Large square, 8.5 × 8.5 in", w: 8.5, h: 8.5 },
    Trim { id: "letter", label: "US letter, for manuscripts", w: 8.5, h: 11.0 },
];

struct Font {
    id: &'static str,
    kind: &'static str,
    label: &'static str,
    stack: &'static str,
    /// Shipped with the app (Fontsource), so it looks the same everywhere.
    bundled: bool,
}

/// Each face, then free lookalikes a reader may have installed, then a
/// face every system has. The bundled ones come first; the first is the default.
const FONTS: &[Font] = &[
    Font {
        id: "garamond",
        kind: "serif",
        label: "Garamond",
        stack: "'EB Garamond',Garamond,'Garamond Premier Pro',Georgia,serif",
        bundled: true,
    },
    Font {
        id: "literata",
        kind: "serif",
        label: "Literata",
        stack: "'Literata Variable',Literata,'Noto Serif',Georgia,serif",
        bundled: true,
    },
    Font {
        id: "caslon",
        kind: "serif",
        label: "Caslon",
        stack: "'Libre Caslon Text','Adobe Caslon Pro','Big Caslon',Georgia,serif",
        bundled: true,
    },
    Font {
        id: "baskerville",
        kind: "serif",
        label: "Baskerville",
        stack: "'Libre Baskerville',Baskerville,'Baskerville Old Face',Georgia,serif",
        bundled: true,
    },
    Font {
        id: "source-serif",
        kind: "serif",
        label: "Source Serif",
        stack: "'Source Serif 4 Variable','Source Serif 4','Source Serif Pro',Georgia,serif",
        bundled: true,
    },
    Font {
        id: "andika",
        kind: "sans",
        label: "Andika",
        stack: "Andika,'Andika New Basic','Atkinson Hyperlegible',sans-serif",
        bundled: true,
    },
    Font {
        id: "courier",
        kind: "mono",
        label: "Courier Prime (manuscript)",
        stack: "'Courier Prime','Courier New','Liberation Mono',Courier,monospace",
        bundled: true,
    },
    Font {
        id: "palatino",
        kind: "serif",
        label: "Palatino",
        stack: "'Palatino Linotype',Palatino,'TeX Gyre Pagella','URW Palladio L',serif",
        bundled: false,
    },
    Font {
        id: "iowan",
        kind: "serif",
        label: "Iowan Old Style",
        stack: "'Iowan Old Style','Sorts Mill Goudy','Goudy Bookletter 1911',Georgia,serif",
        bundled: false,
    },
    Font {
        id: "charter",
        kind: "serif",
        label: "Charter",
        stack: "Charter,'Bitstream Charter','XCharter','Charis SIL',serif",
        bundled: false,
    },
    Font { id: "georgia", kind: "serif", label: "Georgia", stack: "Georgia,'Gelasio','DejaVu Serif',serif", bundled: false },
    Font {
        id: "hoefler",
        kind: "serif",
        label: "Hoefler Text",
        stack: "'Hoefler Text','Playfair Display','Libre Bodoni',Georgia,serif",
        bundled: false,
    },
    Font {
        id: "bookman",
        kind: "serif",
        label: "Bookman",
        stack: "'TeX Gyre Bonum','Bookman Old Style','URW Bookman',Georgia,serif",
        bundled: false,
    },
    Font {
        id: "times",
        kind: "serif",
        label: "Times",
        stack: "'Times New Roman','TeX Gyre Termes','Liberation Serif',Times,serif",
        bundled: false,
    },
    Font {
        id: "optima",
        kind: "sans",
        label: "Optima",
        stack: "Optima,'URW Classico',Candara,'Linux Biolinum O',sans-serif",
        bundled: false,
    },
    Font { id: "avenir", kind: "sans", label: "Avenir", stack: "Avenir,'Avenir Next','Nunito Sans',Nunito,sans-serif", bundled: false },
    Font {
        id: "helvetica",
        kind: "sans",
        label: "Helvetica",
        stack: "'Helvetica Neue',Helvetica,'Liberation Sans',Arial,sans-serif",
        bundled: false,
    },
    Font {
        id: "system",
        kind: "sans",
        label: "System sans",
        stack: "system-ui,-apple-system,'Segoe UI','Noto Sans',sans-serif",
        bundled: false,
    },
];

pub(crate) const ALIGN: &[&str] = &["justify", "left"];
pub(crate) const FIRST_LINE: &[&str] = &["plain", "smallcaps", "dropcap", "raised"];
pub(crate) const OPENER_STYLE: &[&str] = &["classic", "modern", "ornament", "rule", "plain"];
const OPENER_ALIGN: &[&str] = &["center", "left"];
pub(crate) const NUMBERING: &[&str] = &["arabic", "roman", "words", "none"];
pub(crate) const RUNNING_HEAD: &[&str] = &["none", "title", "chapter", "title-chapter", "author-title"];
pub(crate) const FOLIO: &[&str] = &["none", "bottom-center", "bottom-outer", "top-outer"];
pub(crate) const TEXTURE: &[&str] = &["none", "paper", "linen", "vignette"];
const ORNAMENTS: &[&str] = &["✦", "❦", "❧", "⁂", "❖", "✧", "※", "◆", "§", "~"];
/// "(blank line)" sets an empty line instead of a mark.
const SCENE_BREAKS: &[&str] = &["* * *", "· · ·", "✦", "❧", "⁂", "#", "~", "(blank line)"];
const GROUPS: &[&str] = &["trim", "margins", "type", "opener", "furniture", "paper", "view"];

/// The design a new book starts with: the Classic preset in full.
pub static DEFAULT_DESIGN: LazyLock<Value> = LazyLock::new(|| {
    json!({
        "preset": "classic",
        "trim": { "id": "5.5x8.5", "w": 5.5, "h": 8.5 },
        "margins": { "top": 0.75, "bottom": 0.8, "inner": 0.85, "outer": 0.6 },
        "type": {
            "fontId": "garamond", "stack": FONTS[0].stack, "size": 11.5, "leading": 1.42,
            "align": "justify", "hyphens": true, "indent": 1.1, "spacing": 0, "tracking": 0,
            "firstLine": "dropcap", "dropcapLines": 2
        },
        "opener": {
            "style": "classic", "align": "center", "numbering": "words", "label": "Chapter",
            "ornament": "✦", "drop": 0.24, "newPage": true
        },
        "furniture": { "runningHead": "author-title", "folio": "bottom-center", "sceneBreak": "* * *" },
        "paper": { "tint": "#f6f0e3", "ink": "#29241d", "accent": "#7d5b36", "texture": "paper", "vignette": 0.08, "edges": true },
        "view": { "spread": true }
    })
});

struct Preset {
    id: &'static str,
    label: &'static str,
    hint: &'static str,
    /// Only what differs from the default design.
    design: fn() -> Value,
}

const PRESETS: &[Preset] = &[
    Preset {
        id: "classic",
        label: "Classic",
        hint: "Garamond on warm paper, a two-line drop cap, chapters numbered in words.",
        design: || json!({}),
    },
    Preset {
        id: "modern",
        label: "Modern",
        hint: "Literata set ragged right on bright paper, headings to the left.",
        design: || {
            json!({
                "trim": { "id": "5.25x8" },
                "margins": { "top": 0.7, "bottom": 0.85, "inner": 0.8, "outer": 0.65 },
                "type": { "fontId": "literata", "size": 10.5, "leading": 1.55, "align": "left", "hyphens": false, "indent": 1.4, "firstLine": "smallcaps" },
                "opener": { "style": "modern", "align": "left", "numbering": "arabic", "drop": 0.16 },
                "furniture": { "runningHead": "title", "folio": "bottom-outer", "sceneBreak": "✦" },
                "paper": { "tint": "#fcfbf8", "ink": "#1f2328", "accent": "#2f6f6a", "texture": "none", "vignette": 0 }
            })
        },
    },
    Preset {
        id: "paperback",
        label: "Paperback",
        hint: "Pocket size, close-set Times, numbers under a rule. Made for reading on a train.",
        design: || {
            json!({
                "trim": { "id": "4.25x6.87" },
                "margins": { "top": 0.5, "bottom": 0.55, "inner": 0.6, "outer": 0.4 },
                "type": { "fontId": "times", "size": 10, "leading": 1.28, "indent": 1.25, "firstLine": "plain" },
                "opener": { "style": "rule", "numbering": "arabic", "drop": 0.08 },
                "furniture": { "runningHead": "title-chapter", "folio": "top-outer", "sceneBreak": "* * *" },
                "paper": { "tint": "#efe6d2", "ink": "#24201a", "accent": "#8c2f2f", "texture": "paper", "vignette": 0.15 }
            })
        },
    },
    Preset {
        id: "heirloom",
        label: "Heirloom",
        hint: "Caslon on linen, small capitals and a fleuron at every chapter.",
        design: || {
            json!({
                "trim": { "id": "5.25x8" },
                "margins": { "top": 0.85, "bottom": 0.95, "inner": 0.9, "outer": 0.7 },
                "type": { "fontId": "caslon", "size": 11, "leading": 1.48, "firstLine": "smallcaps", "tracking": 0.01 },
                "opener": { "style": "ornament", "numbering": "roman", "ornament": "❧", "drop": 0.3 },
                "furniture": { "runningHead": "title-chapter", "sceneBreak": "❧" },
                "paper": { "tint": "#efe5cf", "ink": "#2d2418", "accent": "#6b4a2b", "texture": "linen", "vignette": 0.18 }
            })
        },
    },
    Preset {
        id: "storybook",
        label: "Storybook",
        hint: "Square pages, Andika (made for early readers) set large, wide margins for pictures.",
        design: || {
            json!({
                "trim": { "id": "8x8" },
                "margins": { "top": 0.75, "bottom": 0.85, "inner": 0.75, "outer": 0.9 },
                "type": { "fontId": "andika", "size": 15, "leading": 1.5, "align": "left", "hyphens": false, "indent": 0, "spacing": 0.6, "firstLine": "raised" },
                "opener": { "style": "plain", "numbering": "none", "drop": 0.12 },
                "furniture": { "runningHead": "none", "folio": "bottom-center", "sceneBreak": "(blank line)" },
                "paper": { "tint": "#fffdf6", "ink": "#2a2a2a", "accent": "#b0563c", "texture": "none", "vignette": 0 }
            })
        },
    },
    Preset {
        id: "manuscript",
        label: "Manuscript",
        hint: "Standard submission format: Courier, double spaced, one-inch margins.",
        design: || {
            json!({
                "trim": { "id": "letter" },
                "margins": { "top": 1, "bottom": 1, "inner": 1, "outer": 1 },
                "type": { "fontId": "courier", "size": 12, "leading": 2, "align": "left", "hyphens": false, "indent": 3, "firstLine": "plain" },
                "opener": { "style": "plain", "numbering": "arabic", "drop": 0.33 },
                "furniture": { "runningHead": "author-title", "folio": "top-outer", "sceneBreak": "#" },
                "paper": { "tint": "#ffffff", "ink": "#000000", "accent": "#000000", "texture": "none", "vignette": 0, "edges": false }
            })
        },
    },
];

/// Preset ids books may still carry from before the presets were redone.
fn preset_id(id: &str) -> &str {
    match id {
        "pulp" => "paperback",
        "academia" => "heirloom",
        "artbook" => "storybook",
        other => other,
    }
}

fn find_preset(id: &str) -> Option<&'static Preset> {
    let id = preset_id(id);
    PRESETS.iter().find(|p| p.id == id)
}

// ---------- validation ----------
fn num(v: Option<&Value>, min: f64, max: f64, dflt: f64) -> f64 {
    to_num(v).map(|n| n.clamp(min, max)).unwrap_or(dflt)
}
fn pick(v: Option<&Value>, allowed: &[&str], dflt: &str) -> String {
    match v.and_then(Value::as_str) {
        Some(s) if allowed.contains(&s) => s.to_string(),
        _ => dflt.to_string(),
    }
}
fn boolean(v: Option<&Value>, dflt: bool) -> bool {
    v.and_then(Value::as_bool).unwrap_or(dflt)
}
fn is_hex(s: &str) -> bool {
    let b = s.as_bytes();
    (b.len() == 4 || b.len() == 7) && b[0] == b'#' && b[1..].iter().all(u8::is_ascii_hexdigit)
}
fn hex(v: Option<&Value>, dflt: &str) -> String {
    match v.and_then(Value::as_str) {
        Some(s) if is_hex(s) => s.to_string(),
        _ => dflt.to_string(),
    }
}
/// Free text: control characters stripped, clipped, blank means default.
fn text(v: Option<&Value>, max: usize, dflt: &str) -> String {
    let raw = match v {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Number(n)) => n.to_string(),
        _ => String::new(),
    };
    let cleaned = clip(&raw.replace(char::is_control, ""), max);
    or(cleaned.trim(), dflt).to_string()
}
/// Keep only id characters (plus `extra`), clipped to `max`.
fn id_chars(s: &str, extra: &str, max: usize) -> String {
    s.chars().filter(|c| is_id_char(*c) || extra.contains(*c)).take(max).collect()
}

fn find_font(id: &str) -> Option<&'static Font> {
    FONTS.iter().find(|f| f.id == id)
}

fn font_stack(font_id: &str) -> String {
    if let Some(rest) = font_id.strip_prefix("upload:") {
        return format!("'up-{}',Georgia,'Times New Roman',serif", id_chars(rest, "", 64));
    }
    find_font(font_id).unwrap_or(&FONTS[0]).stack.to_string()
}

fn merge_design(base: &Value, patch: &Value) -> Value {
    let mut out = base.as_object().cloned().unwrap_or_default();
    for k in GROUPS {
        let group = patch.get(*k).filter(|p| p.is_object());
        out.insert(k.to_string(), overlay(&base[*k], group));
    }
    for key in ["preset", "basedOn"] {
        if let Some(v) = patch.get(key).and_then(Value::as_str) {
            out.insert(key.into(), Value::String(v.into()));
        }
    }
    Value::Object(out)
}

pub fn preset_design(id: &str) -> Value {
    match find_preset(id) {
        Some(p) => {
            let mut d = (p.design)();
            d["preset"] = Value::String(p.id.into());
            normalize_design(&d)
        }
        None => normalize_design(&DEFAULT_DESIGN),
    }
}

pub fn normalize_design(input: &Value) -> Value {
    let d = merge_design(&DEFAULT_DESIGN, input);
    let dd = &*DEFAULT_DESIGN;
    let g = |group: &str, key: &str| d.get(group).and_then(|x| x.get(key));
    let dn = |group: &str, key: &str| dd[group][key].as_f64().unwrap_or(0.0);
    let ds = |group: &str, key: &str| s(&dd[group], key);
    let db = |group: &str, key: &str| dd[group][key].as_bool().unwrap_or(false);
    let n = |group: &str, key: &str, min: f64, max: f64| num(g(group, key), min, max, dn(group, key));
    let p = |group: &str, key: &str, allowed: &[&str]| pick(g(group, key), allowed, &ds(group, key));
    let b = |group: &str, key: &str| boolean(g(group, key), db(group, key));

    let trim_id = g("trim", "id").and_then(Value::as_str).unwrap_or("");
    let trim = match TRIMS.iter().find(|t| t.id == trim_id) {
        Some(t) => json!({ "id": t.id, "w": t.w, "h": t.h }),
        None => json!({ "id": "custom", "w": n("trim", "w", 3.0, 20.0), "h": n("trim", "h", 3.0, 20.0) }),
    };
    let tw = trim["w"].as_f64().unwrap_or(6.0);
    let th = trim["h"].as_f64().unwrap_or(9.0);
    // Keep a text block on the page: a pair of margins takes at most 40% of its side.
    let (max_side, max_end) = (tw * 0.4, th * 0.4);
    let margins = json!({
        "top": n("margins", "top", 0.15, max_end),
        "bottom": n("margins", "bottom", 0.15, max_end),
        "inner": n("margins", "inner", 0.15, max_side),
        "outer": n("margins", "outer", 0.15, max_side),
    });

    let raw_font = g("type", "fontId").and_then(Value::as_str).unwrap_or("");
    let font_id = match raw_font.strip_prefix("upload:") {
        Some(rest) => format!("upload:{}", id_chars(rest, "", 64)),
        None => find_font(raw_font).unwrap_or(&FONTS[0]).id.to_string(),
    };
    let ty = json!({
        "stack": font_stack(&font_id),
        "fontId": font_id,
        "size": n("type", "size", 7.0, 24.0),
        "leading": n("type", "leading", 1.05, 2.6),
        "align": p("type", "align", ALIGN),
        "hyphens": b("type", "hyphens"),
        "indent": n("type", "indent", 0.0, 4.0),
        "spacing": n("type", "spacing", 0.0, 2.0),
        "tracking": n("type", "tracking", -0.05, 0.2),
        // A book that never chose gets a plain opening, not the default's drop cap.
        "firstLine": pick(g("type", "firstLine"), FIRST_LINE, "plain"),
        "dropcapLines": n("type", "dropcapLines", 2.0, 5.0).round(),
    });
    let opener = json!({
        "style": p("opener", "style", OPENER_STYLE),
        "align": p("opener", "align", OPENER_ALIGN),
        "numbering": p("opener", "numbering", NUMBERING),
        "label": text(g("opener", "label"), 24, ""),
        "ornament": text(g("opener", "ornament"), 8, &ds("opener", "ornament")),
        "drop": n("opener", "drop", 0.0, 0.45),
        "newPage": b("opener", "newPage"),
    });
    let furniture = json!({
        "runningHead": p("furniture", "runningHead", RUNNING_HEAD),
        "folio": p("furniture", "folio", FOLIO),
        "sceneBreak": text(g("furniture", "sceneBreak"), 12, &ds("furniture", "sceneBreak")),
    });
    let paper = json!({
        "tint": hex(g("paper", "tint"), &ds("paper", "tint")),
        "ink": hex(g("paper", "ink"), &ds("paper", "ink")),
        "accent": hex(g("paper", "accent"), &ds("paper", "accent")),
        "texture": p("paper", "texture", TEXTURE),
        "vignette": n("paper", "vignette", 0.0, 0.5),
        "edges": b("paper", "edges"),
    });
    let preset = d.get("preset").and_then(Value::as_str).unwrap_or("");
    let preset = if PRESETS.iter().any(|p| p.id == preset) { preset } else { "custom" };
    // The preset a custom design started from, so the panel can offer to go back to it.
    let based_on = match preset {
        "custom" => d.get("basedOn").and_then(Value::as_str).filter(|b| PRESETS.iter().any(|p| p.id == *b)).unwrap_or(""),
        named => named,
    };
    json!({
        // A preset from before the presets were redone no longer matches its values.
        "preset": preset,
        "basedOn": based_on,
        "trim": trim, "margins": margins, "type": ty, "opener": opener,
        "furniture": furniture, "paper": paper,
        "view": { "spread": b("view", "spread") },
    })
}

pub(crate) fn trim_ids() -> Vec<&'static str> {
    TRIMS.iter().map(|t| t.id).collect()
}

pub(crate) fn font_ids() -> Vec<&'static str> {
    FONTS.iter().map(|f| f.id).collect()
}

pub(crate) fn preset_ids() -> Vec<&'static str> {
    PRESETS.iter().map(|p| p.id).collect()
}

/// A design from the model's suggestion (see `schemas::DESIGN`), never
/// trusted straight through: it starts from the preset the model says it's
/// closest to (or the book's current design), takes each choice only when
/// it's valid, and is clamped by [`normalize_design`] like any saved design.
pub fn from_suggestion(d: &Value, current: &Value) -> Value {
    let closest = s(d, "closestPreset");
    let start = if find_preset(&closest).is_some() { preset_design(&closest) } else { normalize_design(current) };
    let based_on = start["basedOn"].clone();
    let mut patch = json!({ "preset": "custom", "basedOn": based_on, "trim": {}, "margins": {}, "type": {}, "opener": {}, "furniture": {}, "paper": {} });
    let mut set = |group: &str, key: &str, v: Option<Value>| {
        if let Some(v) = v {
            patch[group][key] = v;
        }
    };
    let number = |v: Option<&Value>| to_num(v).map(|n| json!(n));
    let one_of = |v: Option<&Value>, allowed: &[&str]| v.and_then(Value::as_str).filter(|x| allowed.contains(x)).map(|x| json!(x));
    let filled = |v: Option<&Value>| v.and_then(Value::as_str).filter(|x| !x.trim().is_empty()).map(|x| json!(x));
    let colour = |v: Option<&Value>| v.and_then(Value::as_str).filter(|x| is_hex(x)).map(|x| json!(x));

    set("trim", "id", one_of(d.get("trim"), &trim_ids()));
    set("type", "fontId", one_of(d.get("font"), &font_ids()));
    for key in ["size", "leading", "indent", "spacing"] {
        set("type", key, number(d.get(key)));
    }
    for key in ["top", "bottom", "inner", "outer"] {
        set("margins", key, number(d.get("margins").and_then(|m| m.get(key))));
    }
    set("type", "align", one_of(d.get("align"), ALIGN));
    set("type", "firstLine", one_of(d.get("firstLine"), FIRST_LINE));
    set("opener", "style", one_of(d.get("openerStyle"), OPENER_STYLE));
    set("opener", "numbering", one_of(d.get("numbering"), NUMBERING));
    set("opener", "ornament", filled(d.get("ornament")));
    set("furniture", "runningHead", one_of(d.get("runningHead"), RUNNING_HEAD));
    set("furniture", "folio", one_of(d.get("folio"), FOLIO));
    set("furniture", "sceneBreak", filled(d.get("sceneBreak")));
    for key in ["tint", "ink", "accent"] {
        set("paper", key, colour(d.get(key)));
    }
    set("paper", "texture", one_of(d.get("texture"), TEXTURE));
    normalize_design(&merge_design(&start, &patch))
}

// ---------- art placement ----------
const SIDES: &[&str] = &["left", "right", "full", "center", "bleed"];
const SHAPES: &[&str] = &["rect", "circle", "ellipse", "alpha"];

fn normalize_placement(p: &Value) -> Value {
    let raw_id = p.get("id").and_then(Value::as_str).map(String::from).unwrap_or_else(|| new_id("art"));
    json!({
        "id": id_chars(&raw_id, "", 48),
        "assetId": id_chars(&s(p, "assetId"), ".", 64),
        "chapterId": id_chars(&s(p, "chapterId"), "", 64),
        "para": num(p.get("para"), 0.0, 5000.0, 0.0).round(),
        "side": pick(p.get("side"), SIDES, "right"),
        "width": num(p.get("width"), 12.0, 100.0, 42.0),
        "shape": pick(p.get("shape"), SHAPES, "rect"),
        "gap": num(p.get("gap"), 0.0, 4.0, 0.8),
        "radius": num(p.get("radius"), 0.0, 50.0, 0.0),
        "rotate": num(p.get("rotate"), -20.0, 20.0, 0.0),
        "caption": text(p.get("caption"), 200, ""),
        "frame": boolean(p.get("frame"), false),
    })
}

pub fn normalize_art(art: &Value) -> Value {
    let list = arr_ref(art, "placements");
    json!({ "placements": list.iter().take(500).map(normalize_placement).collect::<Vec<_>>() })
}

pub fn catalog() -> Value {
    json!({
        "trims": TRIMS.iter().map(|t| json!({ "id": t.id, "label": t.label, "w": t.w, "h": t.h })).collect::<Vec<_>>(),
        "fonts": FONTS
            .iter()
            .map(|f| json!({ "id": f.id, "kind": f.kind, "label": f.label, "stack": f.stack, "bundled": f.bundled }))
            .collect::<Vec<_>>(),
        "ornaments": ORNAMENTS,
        "sceneBreaks": SCENE_BREAKS,
        "presets": PRESETS
            .iter()
            .map(|p| json!({ "id": p.id, "label": p.label, "hint": p.hint, "design": preset_design(p.id) }))
            .collect::<Vec<_>>(),
        "defaults": &*DEFAULT_DESIGN,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_garbage_to_defaults() {
        let d = normalize_design(&json!({ "type": { "size": "huge", "fontId": "../evil" }, "paper": { "tint": "red" } }));
        assert_eq!(d["type"]["size"], 11.5);
        assert_eq!(d["type"]["fontId"], "garamond");
        assert_eq!(d["paper"]["tint"], "#f6f0e3");
        assert_eq!(d["preset"], "classic");
    }

    #[test]
    fn suggestions_are_clamped_and_fall_back_to_the_closest_preset() {
        let d = from_suggestion(
            &json!({
                "closestPreset": "paperback", "font": "caslon", "size": 99, "align": "diagonal",
                "margins": { "inner": 1.0 }, "tint": "not a colour", "ink": "#101010", "sceneBreak": " ",
            }),
            &json!({}),
        );
        assert_eq!(d["preset"], "custom");
        assert_eq!(d["trim"]["id"], "4.25x6.87", "the preset's trim, since none was chosen");
        assert_eq!(d["type"]["fontId"], "caslon");
        assert_eq!(d["type"]["size"], 24.0, "clamped");
        assert_eq!(d["type"]["align"], "justify", "an invalid choice keeps the preset's");
        assert_eq!(d["margins"]["inner"], 1.0);
        assert_eq!(d["paper"]["tint"], "#efe6d2");
        assert_eq!(d["paper"]["ink"], "#101010");
        assert_eq!(d["furniture"]["sceneBreak"], "* * *");
    }

    #[test]
    fn preset_applies() {
        let d = preset_design("storybook");
        assert_eq!(d["trim"]["id"], "8x8");
        assert_eq!(d["opener"]["numbering"], "none");
        assert_eq!(d["preset"], "storybook");
        // What the default leaves out, a preset inherits.
        assert_eq!(d["opener"]["newPage"], true);
    }

    #[test]
    fn every_preset_is_valid_as_written() {
        for p in PRESETS {
            let d = preset_design(p.id);
            assert_eq!(d["preset"], p.id);
            let given = (p.design)();
            for (group, values) in given.as_object().unwrap() {
                for (key, v) in values.as_object().unwrap() {
                    let kept = &d[group][key];
                    let same = match (v.as_f64(), kept.as_f64()) {
                        (Some(a), Some(b)) => (a - b).abs() < 1e-9,
                        _ => v == kept,
                    };
                    assert!(same, "{}: {group}.{key} {v} became {kept}", p.id);
                }
            }
        }
        assert_eq!(normalize_design(&DEFAULT_DESIGN), preset_design("classic"));
    }

    #[test]
    fn old_preset_ids_still_apply_but_no_longer_match() {
        assert_eq!(preset_design("pulp")["preset"], "paperback");
        assert_eq!(preset_design("artbook")["trim"]["id"], "8x8");
        assert_eq!(normalize_design(&json!({ "preset": "academia" }))["preset"], "custom");
    }

    #[test]
    fn a_custom_design_remembers_its_preset() {
        assert_eq!(preset_design("heirloom")["basedOn"], "heirloom");
        let d = normalize_design(&json!({ "preset": "custom", "basedOn": "modern" }));
        assert_eq!((d["preset"].clone(), d["basedOn"].clone()), (json!("custom"), json!("modern")));
        assert_eq!(normalize_design(&json!({ "preset": "custom", "basedOn": "pulp" }))["basedOn"], "");
        let suggested = from_suggestion(&json!({ "closestPreset": "storybook", "size": 14 }), &json!({}));
        assert_eq!(suggested["basedOn"], "storybook");
    }
}
