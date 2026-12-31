//! Text that comes from an agent, made safe to show.

/// Longest text kept of one message or step.
pub const MAX_LETTERS: usize = 20_000;
/// What ends a text that was too long.
pub const CUT: &str = "\n[…]";

/// Whether a letter is invisible or changes the order in which the others are read. With one of
/// them, a person could approve a command that is not the one that they see.
fn is_deceptive(letter: char) -> bool {
    (letter.is_control() && letter != '\n' && letter != '\t')
        || matches!(letter,
            '\u{ad}' | '\u{61c}' | '\u{180e}' | '\u{200b}'..='\u{200f}' | '\u{2028}'..='\u{202e}'
            | '\u{2060}'..='\u{206f}' | '\u{feff}' | '\u{e0000}'..='\u{e0fff}')
}

/// Adds `more` to `text` without what would deceive a person, up to the limit.
pub fn append(text: &mut String, more: &str) {
    if text.ends_with(CUT) {
        return;
    }
    let mut room = MAX_LETTERS.saturating_sub(text.chars().count());
    for letter in more.chars() {
        let Some(left) = room.checked_sub(1) else {
            text.push_str(CUT);
            return;
        };
        room = left;
        // It is marked instead of removed, so that the person sees that something was there.
        text.push(if is_deceptive(letter) { '\u{fffd}' } else { letter });
    }
}

/// `text` as it can be shown.
pub fn clean(text: &str) -> String {
    let mut out = String::new();
    append(&mut out, text);
    out
}

/// `text` in one line.
pub fn one_line(text: &str) -> String {
    clean(&text.split_whitespace().collect::<Vec<_>>().join(" "))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_would_hide_part_of_a_command_is_seen() {
        assert_eq!(
            clean("rm \u{202e}txt.a\u{200b}\r\n\tb"),
            "rm \u{fffd}txt.a\u{fffd}\u{fffd}\n\tb"
        );
        assert_eq!(one_line("a\n  b\tc"), "a b c");
    }

    #[test]
    fn a_text_over_the_limit_says_that_it_is_cut() {
        assert_eq!(clean(&"á".repeat(MAX_LETTERS)), "á".repeat(MAX_LETTERS));
        let mut long = clean(&"á".repeat(MAX_LETTERS + 1));
        assert!(long.ends_with(CUT));
        let length = long.len();
        append(&mut long, "more");
        assert_eq!(long.len(), length);
    }
}
