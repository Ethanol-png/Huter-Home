//! Names written by others, made safe to show.

/// How much of a name is kept.
const LONGEST: usize = 100;

/// One line of at most 100 characters, without control characters and characters
/// that can't be seen or that change the direction text is read in. `None` if nothing is left.
pub fn plain_line(text: &str) -> Option<String> {
    let visible: String = text
        .chars()
        .map(|c| if c.is_whitespace() { ' ' } else { c })
        .filter(|c| !c.is_control() && !is_hidden(*c))
        .collect();
    let words: Vec<&str> = visible.split(' ').filter(|word| !word.is_empty()).collect();
    let clean: String = words.join(" ").chars().take(LONGEST).collect();
    (!clean.is_empty()).then_some(clean)
}

fn is_hidden(c: char) -> bool {
    matches!(
        c,
        '\u{ad}' | '\u{34f}' | '\u{61c}' | '\u{115f}' | '\u{1160}' | '\u{17b4}' | '\u{17b5}'
            | '\u{180b}'..='\u{180f}'
            | '\u{200b}'..='\u{200f}'
            | '\u{202a}'..='\u{202e}'
            | '\u{2060}'..='\u{206f}'
            | '\u{2800}'
            | '\u{3164}'
            | '\u{fe00}'..='\u{fe0f}'
            | '\u{feff}'
            | '\u{ffa0}'
            | '\u{fff0}'..='\u{fffb}'
            | '\u{e0000}'..='\u{e0fff}'
    )
}

#[cfg(test)]
mod tests {
    use super::plain_line as clean;

    #[test]
    fn what_cant_be_seen_is_taken_out() {
        assert_eq!(
            clean("Ad\u{202e}blo\u{200b}ck\u{7}\n Plus\u{e0041}"),
            Some("Adblock Plus".into())
        );
        assert_eq!(clean("\u{200b}\u{3164} \t"), None);
        assert_eq!(clean(&"é".repeat(500)).map(|name| name.chars().count()), Some(100));
    }
}
