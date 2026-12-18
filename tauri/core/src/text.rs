//! Character classes as Foundation defines them, for code ported from Swift.

/// Foundation's `CharacterSet.whitespaces`: spaces (general category Zs) and tab, not line breaks.
pub fn is_horizontal_space(c: char) -> bool {
    c == '\t' || (c.is_whitespace() && !matches!(c, '\n' | '\r' | '\u{0B}' | '\u{0C}' | '\u{85}' | '\u{2028}' | '\u{2029}'))
}

#[cfg(test)]
mod tests {
    #[test]
    fn horizontal_spaces() {
        assert!(super::is_horizontal_space(' '));
        assert!(super::is_horizontal_space('\u{A0}'));
        assert!(!super::is_horizontal_space('\n'));
    }
}
