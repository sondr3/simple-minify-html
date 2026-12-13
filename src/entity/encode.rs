use std::{borrow::Cow, sync::LazyLock};

use aho_corasick::{AhoCorasick, AhoCorasickBuilder, AhoCorasickKind, MatchKind};
use memchr::memchr;

/// The only named character references that are shorter than the UTF-8 encoding of the characters
/// they represent.
const SHORTER_ENCODED_ENTITIES: [(&str, &str); 2] =
    [("\u{226B}\u{20D2}", "&nGt;"), ("\u{226A}\u{20D2}", "&nLt;")];

static SHORTER_ENCODED_ENTITIES_SEARCHER: LazyLock<AhoCorasick> = LazyLock::new(|| {
    AhoCorasickBuilder::new()
        .kind(Some(AhoCorasickKind::DFA))
        .match_kind(MatchKind::LeftmostLongest)
        .build(SHORTER_ENCODED_ENTITIES.map(|(decoded, _)| decoded))
        .unwrap()
});

/// Longer than the longest named character reference, `&CounterClockwiseContourIntegral;`.
const MAX_NAME_LEN: usize = 40;

/// Whether `code`, which must start with an ampersand, would be decoded as a character reference.
fn starts_with_character_reference(code: &[u8], in_attr_val: bool) -> bool {
    debug_assert_eq!(code.first(), Some(&b'&'));
    match code.get(1) {
        Some(b'#') => match code.get(2) {
            Some(b'x' | b'X') => code.get(3).is_some_and(u8::is_ascii_hexdigit),
            Some(c) => c.is_ascii_digit(),
            None => false,
        },
        Some(c) if c.is_ascii_alphabetic() => {
            // Only the name and the character following it decide whether this is a reference,
            // so that is all the decoder needs to see.
            let mut end = 1 + code[1..]
                .iter()
                .take(MAX_NAME_LEN)
                .take_while(|c| c.is_ascii_alphanumeric())
                .count();
            if matches!(code.get(end), Some(b';' | b'=')) {
                end += 1;
            }
            let candidate = std::str::from_utf8(&code[..end]).expect("candidate is ASCII");
            matches!(astral_html::decode(candidate, in_attr_val), Cow::Owned(_))
        }
        _ => false,
    }
}

// Encodes ampersands when necessary, as well as UTF-8 sequences that are shorter encoded.
// Does not handle context-specific escaping e.g. `>`, `'`, `"`.
pub fn encode_entities(mut code: &[u8], in_attr_val: bool) -> Vec<u8> {
    let mut res = Vec::<u8>::with_capacity(code.len());
    while let Some(pos) = memchr(b'&', code) {
        res.extend_from_slice(&code[..pos]);
        code = &code[pos..];
        // A named entity inside an attribute value that doesn't end with semicolon but is
        // followed by an alphanumeric or `=` character is not decoded, so we don't need to
        // encode. The decoder takes care of that.
        // https://html.spec.whatwg.org/multipage/parsing.html#named-character-reference-state.
        if starts_with_character_reference(code, in_attr_val) {
            res.extend_from_slice(b"&amp;");
        } else {
            res.push(b'&');
        }
        code = &code[1..];
    }
    res.extend_from_slice(code);
    SHORTER_ENCODED_ENTITIES_SEARCHER
        .replace_all_bytes(&res, &SHORTER_ENCODED_ENTITIES.map(|(_, encoded)| encoded))
}
