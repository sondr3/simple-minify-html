use aho_corasick::AhoCorasick;

pub struct Replacer {
    searcher: AhoCorasick,
    replacements: Vec<Vec<u8>>,
}

impl Replacer {
    pub fn new(searcher: AhoCorasick, replacements: Vec<Vec<u8>>) -> Replacer {
        Replacer {
            searcher,
            replacements,
        }
    }

    pub fn replace_all(&self, src: &[u8]) -> Vec<u8> {
        self.searcher.replace_all_bytes(src, &self.replacements)
    }
}
