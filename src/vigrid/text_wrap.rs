//! Wrapping text to a width in pixels, by a measure passed in (the window measures with the font it draws in), so the
//! rules are tested without a font. Caravan's `core/text_wrap`.

/// `text` in lines no wider than `width` px by `measure`:
/// - words are separated by spaces; a line breaks after the last word that fits, and runs of spaces collapse to one
///   (none at a line's ends);
/// - '\n' always breaks, and an empty paragraph is an empty line;
/// - a word wider than a line is cut at character boundaries, at least one character a line; the rest of it starts
///   the next line.
///
/// Empty text gives no lines.
pub fn wrap_px(text: &str, width: i32, measure: &dyn Fn(&str) -> i32) -> Vec<String> {
    let mut lines = Vec::new();
    if text.is_empty() {
        return lines;
    }
    for paragraph in text.split('\n') {
        wrap_paragraph(paragraph, width, measure, &mut lines);
    }
    lines
}

/// The byte where the character after `at` starts (the end of the text past the last).
fn next_char(text: &str, at: usize) -> usize {
    text[at..].chars().next().map_or(text.len(), |character| at + character.len_utf8())
}

/// Cuts the front of `word` that fits in `width` (at least one character) and returns it; `word` keeps the rest.
fn cut_front(word: &mut String, width: i32, measure: &dyn Fn(&str) -> i32) -> String {
    let mut end = next_char(word, 0);
    while end < word.len() {
        let next = next_char(word, end);
        if measure(&word[..next]) > width {
            break;
        }
        end = next;
    }
    let rest = word.split_off(end);
    std::mem::replace(word, rest)
}

/// One paragraph (no '\n') into `lines`; a paragraph with no words is one empty line.
fn wrap_paragraph(text: &str, width: i32, measure: &dyn Fn(&str) -> i32, lines: &mut Vec<String>) {
    let mut line = String::new();
    let mut any = false;
    for word in text.split(' ').filter(|word| !word.is_empty()) {
        let mut word = word.to_owned();
        if !line.is_empty() {
            let joined = format!("{line} {word}");
            if measure(&joined) <= width {
                line = joined;
                continue;
            }
            lines.push(std::mem::take(&mut line));
            any = true;
        }
        // The word starts a line; one wider than the line is cut, and its last piece stays open for the next word.
        while measure(&word) > width && next_char(&word, 0) < word.len() {
            lines.push(cut_front(&mut word, width, measure));
            any = true;
        }
        line = word;
    }
    if !line.is_empty() || !any {
        lines.push(line);
    }
}

/// `text` on one line no wider than `width` px by `measure`: as it is when it fits, else the longest front of it
/// (whole characters, trailing spaces dropped) that fits with "…" after it, the ellipsis included in the measure.
/// When not even "…" fits, the result is empty.
pub fn fit_px(text: &str, width: i32, measure: &dyn Fn(&str) -> i32) -> String {
    const ELLIPSIS: &str = "…";
    if measure(text) <= width {
        return text.to_owned();
    }
    let mut best = String::new();
    // Widths only grow with more characters, so the first front that no longer fits ends the search.
    let mut end = 0;
    while end < text.len() {
        end = next_char(text, end);
        let candidate = format!("{}{ELLIPSIS}", text[..end].trim_end_matches(' '));
        if measure(&candidate) > width {
            break;
        }
        best = candidate;
    }
    if best.is_empty() && measure(ELLIPSIS) <= width {
        best = ELLIPSIS.to_owned();
    }
    best
}

/// `fit_px`, cut between two words where there's more than one.
pub fn fit_words(text: &str, width: i32, measure: &dyn Fn(&str) -> i32) -> String {
    let cut = fit_px(text, width, measure);
    let Some(kept) = cut.strip_suffix('…').filter(|_| cut != text) else { return cut };
    if text[kept.len()..].starts_with(' ') {
        return cut;
    }
    kept.rsplit_once(' ').map_or(cut.clone(), |(words, _)| format!("{words}…"))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 10 px a character, 'W' 20.
    fn fake(text: &str) -> i32 {
        text.chars().map(|character| if character == 'W' { 20 } else { 10 }).sum()
    }

    fn wrap(text: &str, width: i32) -> Vec<String> {
        wrap_px(text, width, &fake)
    }

    #[test]
    fn cuts_between_words() {
        assert_eq!(fit_words("ab cd ef", 80, &fake), "ab cd ef");
        assert_eq!(["ab cd ef", "ab cdefgh", "abcdef"].map(|text| fit_words(text, 50, &fake)), ["ab…", "ab…", "abcd…"]);
    }

    fn fit(text: &str, width: i32) -> String {
        fit_px(text, width, &fake)
    }

    #[test]
    fn wraps_at_the_last_space_that_fits() {
        assert_eq!(wrap("abc def", 70), ["abc def"]);
        assert_eq!(wrap("abc def", 69), ["abc", "def"]);
        assert_eq!(wrap("ab cd ef gh", 50), ["ab cd", "ef gh"]);
        assert_eq!(wrap("  abc   def  ", 100), ["abc def"]);
        assert_eq!(wrap("abc    def", 30), ["abc", "def"]);
        // "WW ii" is 40 + 10 + 20 = 70 px: too wide for 60, while "iiiii i" fits.
        assert_eq!(wrap("WW ii", 60), ["WW", "ii"]);
        assert_eq!(wrap("iiiii i", 70), ["iiiii i"]);
    }

    #[test]
    fn cuts_long_words_and_breaks_lines() {
        assert_eq!(wrap("abcdefghij", 40), ["abcd", "efgh", "ij"]);
        // The cut word's tail starts a line the next word may join.
        assert_eq!(wrap("abcdef x", 40), ["abcd", "ef x"]);
        // A word after a short line goes to the next line before it is cut.
        assert_eq!(wrap("a bcdefgh", 40), ["a", "bcde", "fgh"]);
        assert_eq!(wrap("ab", 5), ["a", "b"]);
        assert_eq!(wrap("W", 10), ["W"]);
        assert_eq!(wrap("a\nb", 100), ["a", "b"]);
        assert_eq!(wrap("a\n\nb", 100), ["a", "", "b"]);
        assert_eq!(wrap("abc def\nxy", 30), ["abc", "def", "xy"]);
        assert!(wrap("", 100).is_empty());
        assert_eq!(wrap("ééé", 20), ["éé", "é"]);
        assert_eq!(wrap("a→b", 10), ["a", "→", "b"]);
    }

    #[test]
    fn fits_with_an_ellipsis() {
        assert_eq!(fit("abcde", 50), "abcde");
        assert_eq!(fit("", 0), "");
        assert_eq!(fit("abcdef", 50), "abcd…");
        assert_eq!(fit("abcdef", 59), "abcd…");
        assert_eq!(fit("Wabcdef", 50), "Wab…");
        assert_eq!(fit("ab   cdef", 50), "ab…");
        assert_eq!(fit("éééé", 30), "éé…");
        assert_eq!(fit("abcdef", 10), "…");
        assert_eq!(fit("abcdef", 9), "");
        assert_eq!(fit("abcdef", 0), "");
    }
}
