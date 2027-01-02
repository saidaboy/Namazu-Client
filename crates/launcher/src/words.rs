//! Japanese for the client's own English text.
//!
//! The game's catalogs translate vanilla wording only. Everything this client words itself is
//! written in English where it is used and looked up here when it is shown, so one table covers
//! every screen and a missing entry still reads as its English text.

use std::{
    borrow::Cow,
    cell::RefCell,
    collections::HashMap,
    sync::{
        LazyLock,
        atomic::{AtomicBool, Ordering},
    },
};

const SOURCE: &str = include_str!("words/japanese.txt");

/// How deep a matched part may itself hold translated text.
const MAX_DEPTH: usize = 3;
/// Shown text kept per thread before the cache starts over.
const MAX_CACHED: usize = 2_048;
/// What joins separately worded parts, widest first.
const SEPARATORS: [&str; 3] = ["\n", " · ", ": "];

static JAPANESE: AtomicBool = AtomicBool::new(false);
static TABLE: LazyLock<Table> = LazyLock::new(|| Table::parse(SOURCE));

thread_local! {
    static CACHE: RefCell<HashMap<String, Option<String>>> = RefCell::default();
}

/// Follows the interface language, given as a catalog code such as `ja_JP`.
pub fn set_language(code: &str) {
    let japanese = code
        .get(..2)
        .is_some_and(|code| code.eq_ignore_ascii_case("ja"));
    JAPANESE.store(japanese, Ordering::Relaxed);
}

/// Follows the `saved` interface language, or the device's when none was chosen yet.
pub fn follow(saved: Option<&str>) {
    set_language(&assets::carriers::startup::active_language(saved));
}

/// [`follow`] for processes that open no menus, from the settings `layout` keeps.
pub fn follow_settings(layout: &crate::install_layout::InstallLayout) {
    use crate::menu::settings_options::{SETTINGS_FILE, SettingsOptions};
    let saved = SettingsOptions::load(&layout.server_file().with_file_name(SETTINGS_FILE));
    follow(saved.language());
}

/// Whether this client's own text is shown in Japanese.
pub fn japanese() -> bool {
    JAPANESE.load(Ordering::Relaxed)
}

/// `text` as it is shown in the interface language. Text without a translation stays as it is.
pub fn shown(text: &str) -> Cow<'_, str> {
    if !japanese() {
        return Cow::Borrowed(text);
    }
    if let Some(exact) = TABLE.exact(text) {
        return Cow::Borrowed(exact);
    }
    if !text.bytes().any(|byte| byte.is_ascii_alphabetic()) {
        return Cow::Borrowed(text);
    }
    CACHE
        .with_borrow_mut(|cache| {
            if let Some(known) = cache.get(text) {
                return known.clone();
            }
            if cache.len() >= MAX_CACHED {
                cache.clear();
            }
            let translated = TABLE.translate(text, 0);
            cache.insert(text.to_owned(), translated.clone());
            translated
        })
        .map_or(Cow::Borrowed(text), Cow::Owned)
}

/// Owned [`shown`] text, for values that are stored rather than painted.
pub fn say(text: impl AsRef<str>) -> String {
    shown(text.as_ref()).into_owned()
}

/// The Japanese for `text`, whatever the interface language is.
pub fn in_japanese(text: &str) -> Option<String> {
    TABLE.translate(text, 0)
}

struct Table {
    exact: HashMap<String, String>,
    /// Headings are painted in capitals, so a table entry also answers for its capitals.
    capitals: HashMap<String, String>,
    /// Most literal text first, so the most specific wording wins.
    patterns: Vec<Pattern>,
}

/// English text around the parts that vary.
struct Pattern {
    literals: Vec<String>,
    /// Parts that only match text starting with a digit.
    numeric: Vec<bool>,
    japanese: Vec<Piece>,
}

enum Piece {
    Text(String),
    Part(usize),
}

impl Table {
    fn parse(source: &str) -> Self {
        let mut exact = HashMap::new();
        let mut capitals = HashMap::new();
        let mut patterns = Vec::new();
        for (english, japanese) in entries(source) {
            if let Some(pattern) = Pattern::parse(&english, &japanese) {
                patterns.push(pattern);
                continue;
            }
            let upper = english.to_uppercase();
            if upper != english {
                capitals.entry(upper).or_insert_with(|| japanese.clone());
            }
            exact.insert(english, japanese);
        }
        patterns.sort_by_key(|pattern| std::cmp::Reverse(pattern.literal_len()));
        Self {
            exact,
            capitals,
            patterns,
        }
    }

    fn exact(&self, text: &str) -> Option<&str> {
        self.exact
            .get(text)
            .or_else(|| self.capitals.get(text))
            .map(String::as_str)
    }

    fn translate(&self, text: &str, depth: usize) -> Option<String> {
        if let Some(exact) = self.exact(text) {
            return Some(exact.to_owned());
        }
        if depth >= MAX_DEPTH {
            return None;
        }
        for pattern in &self.patterns {
            if let Some(parts) = pattern.matched(text) {
                return Some(pattern.fill(&parts, |part| {
                    self.translate(part, depth + 1)
                        .unwrap_or_else(|| part.to_owned())
                }));
            }
        }
        if let Some(separator) = SEPARATORS.into_iter().find(|part| text.contains(part)) {
            let (parts, changed) = self.each(text.split(separator), depth);
            return (changed != 0).then(|| parts.join(separator));
        }
        let (sentences, changed) = self.each(sentences(text), depth);
        match changed {
            0 => None,
            // Japanese sentences follow each other without a space.
            _ if changed == sentences.len() => Some(sentences.concat()),
            _ => Some(sentences.join(" ")),
        }
    }

    /// Translates `parts` on their own and counts those that changed.
    fn each<'t>(
        &self,
        parts: impl Iterator<Item = &'t str>,
        depth: usize,
    ) -> (Vec<Cow<'t, str>>, usize) {
        let mut changed = 0;
        let parts = parts
            .map(|part| match self.translate(part, depth + 1) {
                Some(part) => {
                    changed += 1;
                    Cow::Owned(part)
                }
                None => Cow::Borrowed(part),
            })
            .collect();
        (parts, changed)
    }
}

impl Pattern {
    /// `None` when `english` has no varying part.
    fn parse(english: &str, japanese: &str) -> Option<Self> {
        let mut literals = Vec::new();
        let mut numeric = Vec::new();
        let mut rest = english;
        while let Some(open) = rest.find("{}").into_iter().chain(rest.find("{#}")).min() {
            literals.push(rest[..open].to_owned());
            let number = rest[open..].starts_with("{#}");
            numeric.push(number);
            rest = &rest[open + if number { 3 } else { 2 }..];
        }
        if numeric.is_empty() {
            return None;
        }
        literals.push(rest.to_owned());
        Some(Self {
            literals,
            numeric,
            japanese: pieces(japanese),
        })
    }

    fn literal_len(&self) -> usize {
        self.literals.iter().map(String::len).sum()
    }

    /// The varying parts of `text`, none of them empty.
    fn matched<'t>(&self, text: &'t str) -> Option<Vec<&'t str>> {
        let (first, others) = self.literals.split_first()?;
        let (last, middle) = others.split_last()?;
        let mut rest = text
            .strip_prefix(first.as_str())?
            .strip_suffix(last.as_str())?;
        let mut parts = Vec::with_capacity(self.numeric.len());
        for literal in middle {
            // A part holds at least one character, so the search starts after it.
            let skip = rest.chars().next()?.len_utf8();
            let at = skip + rest.get(skip..)?.find(literal.as_str())?;
            parts.push(&rest[..at]);
            rest = &rest[at + literal.len()..];
        }
        parts.push(rest);
        parts
            .iter()
            .zip(&self.numeric)
            .all(|(part, numeric)| {
                part.chars()
                    .next()
                    .is_some_and(|first| !numeric || first.is_ascii_digit())
                    && !(*numeric && part.contains(" · "))
            })
            .then_some(parts)
    }

    fn fill(&self, parts: &[&str], translate: impl Fn(&str) -> String) -> String {
        self.japanese
            .iter()
            .map(|piece| match piece {
                Piece::Text(text) => Cow::Borrowed(text.as_str()),
                Piece::Part(index) => Cow::Owned(
                    parts
                        .get(*index)
                        .map(|part| translate(part))
                        .unwrap_or_default(),
                ),
            })
            .collect()
    }
}

/// Splits English text after each sentence, dropping the space between them.
fn sentences(text: &str) -> impl Iterator<Item = &str> {
    let mut rest = Some(text);
    std::iter::from_fn(move || {
        let text = rest?;
        let end = [". ", "! ", "? "]
            .into_iter()
            .filter_map(|end| text.find(end))
            .min()
            .map(|end| end + 1);
        rest = end.map(|end| &text[end + 1..]);
        Some(end.map_or(text, |end| &text[..end]))
    })
}

/// Splits Japanese text at `{}`, which counts up, and `{0}`-style parts.
fn pieces(japanese: &str) -> Vec<Piece> {
    let mut pieces = Vec::new();
    let mut next = 0;
    let mut rest = japanese;
    while let Some(open) = rest.find('{') {
        let Some(close) = rest[open..].find('}').map(|close| open + close) else {
            break;
        };
        pieces.push(Piece::Text(rest[..open].to_owned()));
        pieces.push(Piece::Part(rest[open + 1..close].parse().unwrap_or(next)));
        next += 1;
        rest = &rest[close + 1..];
    }
    pieces.push(Piece::Text(rest.to_owned()));
    pieces
}

/// The table's English and Japanese, with `\n` read as a line break.
fn entries(source: &str) -> impl Iterator<Item = (String, String)> + '_ {
    source
        .lines()
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .filter_map(|line| line.split_once('\t'))
        .map(|(english, japanese)| (english.replace("\\n", "\n"), japanese.replace("\\n", "\n")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_entry_is_complete_and_listed_once() {
        let mut seen = HashMap::new();
        for (number, line) in SOURCE.lines().enumerate() {
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let fields: Vec<_> = line.split('\t').collect();
            assert_eq!(fields.len(), 2, "line {}: {line}", number + 1);
            assert!(!fields[0].is_empty() && !fields[1].is_empty(), "{line}");
            if let Some(before) = seen.insert(fields[0], number + 1) {
                panic!("line {} repeats line {before}: {line}", number + 1);
            }
        }
    }

    #[test]
    fn japanese_only_places_parts_the_english_has() {
        for (english, japanese) in entries(SOURCE) {
            let count =
                Pattern::parse(&english, &japanese).map_or(0, |pattern| pattern.numeric.len());
            for piece in pieces(&japanese) {
                if let Piece::Part(index) = piece {
                    assert!(index < count, "{english} -> {japanese}");
                }
            }
        }
    }

    #[test]
    fn varying_parts_are_placed_and_translated() {
        let table = Table::parse(
            "Could not open {}: {}\t{0}を開けませんでした: {1}\nsettings\t設定\n{#} of {#}\t{1}中{0}\nGameplay\tゲームプレイ\na {} b {} c\t{1}-{0}\nDone.\t完了。\nSaved!\t保存！",
        );
        let translate = |text| table.translate(text, 0);
        assert_eq!(
            translate("Could not open settings: disk full").as_deref(),
            Some("設定を開けませんでした: disk full")
        );
        assert_eq!(translate("3 of 8").as_deref(), Some("8中3"));
        assert_eq!(translate("Book of Shadows"), None);
        assert_eq!(translate("GAMEPLAY").as_deref(), Some("ゲームプレイ"));
        assert_eq!(translate("a 1 b 2 c").as_deref(), Some("2-1"));
        assert_eq!(translate("Could not open : x"), None);
        assert_eq!(translate("settings\nx").as_deref(), Some("設定\nx"));
        assert_eq!(translate("x\ny"), None);
        assert_eq!(
            translate("3 MB of 8 MB · 2 MB/s").as_deref(),
            Some("8 MB中3 MB · 2 MB/s")
        );
        assert_eq!(translate("settings: lost").as_deref(), Some("設定: lost"));
        assert_eq!(translate("Done. Saved!").as_deref(), Some("完了。保存！"));
        assert_eq!(translate("Done. Lost!").as_deref(), Some("完了。 Lost!"));
    }

    #[test]
    fn counted_headings_are_translated_with_their_count() {
        assert_eq!(
            in_japanese("Your Realms (2)").as_deref(),
            Some("あなたのRealm (2)")
        );
        assert_eq!(
            in_japanese("Nightly (Unstable)").as_deref(),
            Some("ナイトリー版（不安定）")
        );
    }

    #[test]
    fn text_is_left_alone_in_other_languages() {
        // Tests share the process, so this never switches the language on.
        assert!(!japanese());
        assert!(matches!(shown("Settings"), Cow::Borrowed("Settings")));
        assert_eq!(in_japanese("Settings").as_deref(), Some("設定"));
    }
}
