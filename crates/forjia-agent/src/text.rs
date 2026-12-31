//! Text that comes from an agent, made safe to show.

/// Longest text kept of one message or step.
pub const MAX_LETTERS: usize = 20_000;
/// What ends a text that was too long.
pub const CUT: &str = "\n[…]";

/// Whether a letter is invisible, looks like a plain space or changes the order in which the others
/// are read. With one of them, a person could approve a command that is not the one that they see.
fn is_deceptive(letter: char) -> bool {
    (letter.is_control() && letter != '\n' && letter != '\t')
        || (letter.is_whitespace() && !letter.is_ascii())
        || matches!(letter,
            '\u{ad}' | '\u{34f}' | '\u{61c}' | '\u{115f}' | '\u{1160}' | '\u{17b4}' | '\u{17b5}'
            | '\u{180b}'..='\u{180f}' | '\u{200b}'..='\u{200f}' | '\u{2028}'..='\u{202e}'
            | '\u{2060}'..='\u{206f}' | '\u{2800}' | '\u{3164}' | '\u{fe00}'..='\u{fe0f}'
            | '\u{feff}' | '\u{ffa0}' | '\u{fff0}'..='\u{fffb}' | '\u{e0000}'..='\u{e0fff}')
}

/// Adds `more` to `text`, up to the limit. In the place of a letter that would deceive a person it
/// puts its code, so that they see that something was there.
pub fn append(text: &mut String, more: &str) {
    if text.ends_with(CUT) {
        return;
    }
    let mut room = MAX_LETTERS.saturating_sub(text.chars().count());
    for letter in more.chars() {
        let code = is_deceptive(letter).then(|| letter.escape_unicode());
        let Some(left) = room.checked_sub(code.as_ref().map_or(1, ExactSizeIterator::len)) else {
            text.push_str(CUT);
            return;
        };
        room = left;
        match code {
            Some(code) => text.extend(code),
            None => text.push(letter),
        }
    }
}

/// Adds what the agent says in its answer, where an emoji may choose how it looks.
pub fn append_words(text: &mut String, words: &str) {
    append(text, &words.replace(['\u{fe0e}', '\u{fe0f}', '\u{200d}'], ""));
}

/// `text` as it can be shown.
pub fn clean(text: &str) -> String {
    let mut out = String::new();
    append(&mut out, text);
    out
}

/// `text` in one line, where the end of each line can be seen: after it may come another command.
pub fn one_line(text: &str) -> String {
    let lines: Vec<String> = text
        .lines()
        .map(|line| line.split_ascii_whitespace().collect::<Vec<_>>().join(" "))
        .filter(|line| !line.is_empty())
        .collect();
    clean(&lines.join(" \u{21b5} "))
}

/// The start of a name, which says when there is more.
pub fn short(text: &str, letters: usize) -> String {
    let mut name: String = text.chars().take(letters).collect();
    if name.len() < text.len() {
        name.push('…');
    }
    name
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_would_hide_part_of_a_command_is_seen() {
        assert_eq!(
            clean("rm \u{202e}txt.a\u{200b}\r\n\tb"),
            "rm \\u{202e}txt.a\\u{200b}\\u{d}\n\tb"
        );
        assert_eq!(one_line("a\n  b\tc\n"), "a \u{21b5} b c");
        for hidden in
            ["\u{34f}", "\u{fe0f}", "\u{17b4}", "\u{1160}", "\u{ffa0}", "\u{a0}", "\u{3000}"]
        {
            let code: String = hidden.chars().flat_map(char::escape_unicode).collect();
            assert_eq!(clean(hidden), code);
        }
        let mut words = String::new();
        append_words(&mut words, "\u{2705}\u{fe0f} done");
        assert_eq!(words, "\u{2705} done");
    }

    #[test]
    fn a_long_name_says_that_there_is_more() {
        assert_eq!((short("áéí", 3).as_str(), short("áéíó", 3).as_str()), ("áéí", "áéí…"));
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
