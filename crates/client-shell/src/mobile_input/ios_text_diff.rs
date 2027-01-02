//! What the player typed, read back from the hidden iOS text view.
//!
//! The view always holds one invisible character, so a deletion with nothing typed shows as its
//! absence. Everything else in the view is text the game has not seen yet.

/// The invisible character an idle view holds.
pub(super) const IDLE: &str = "\u{200b}";

/// One thing the keyboard did.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Typed {
    Backspace,
    Text(String),
    Return,
}

/// The view's contents as the game must see them.
#[derive(Debug, Default, PartialEq, Eq)]
pub(super) struct Reading {
    pub typed: Vec<Typed>,
    /// Text still being converted, which stays in the view.
    pub preedit: String,
    /// The view must go back to [`IDLE`].
    pub reset: bool,
}

/// Reads `contents`; `marked` while the keyboard is still converting part of them.
pub(super) fn read(contents: &str, marked: bool) -> Reading {
    let text = contents.replace(IDLE, "");
    if marked {
        // Resetting now would end the conversion, so all of it waits.
        return Reading {
            preedit: text,
            ..Reading::default()
        };
    }
    if contents == IDLE {
        return Reading::default();
    }
    let mut typed = Vec::new();
    if !contents.contains(IDLE) {
        typed.push(Typed::Backspace);
    }
    for (index, line) in text.split(['\n', '\r']).enumerate() {
        if index > 0 {
            typed.push(Typed::Return);
        }
        if !line.is_empty() {
            typed.push(Typed::Text(line.to_owned()));
        }
    }
    Reading {
        typed,
        preedit: String::new(),
        reset: true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_idle_view_reads_nothing() {
        assert_eq!(read(IDLE, false), Reading::default());
    }

    #[test]
    fn conversion_waits_until_it_is_confirmed() {
        let waiting = read("\u{200b}にほんご", true);
        assert_eq!(waiting.preedit, "にほんご");
        assert!(waiting.typed.is_empty() && !waiting.reset);
        let confirmed = read("\u{200b}日本語", false);
        assert_eq!(confirmed.typed, [Typed::Text("日本語".into())]);
        assert!(confirmed.preedit.is_empty() && confirmed.reset);
    }

    #[test]
    fn deletion_and_return_reach_the_field() {
        assert_eq!(read("", false).typed, [Typed::Backspace]);
        assert_eq!(
            read("\u{200b}やあ\n", false).typed,
            [Typed::Text("やあ".into()), Typed::Return]
        );
    }
}
