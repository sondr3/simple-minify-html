use std::sync::LazyLock;

use rustc_hash::FxHashSet;

pub static JAVASCRIPT_MIME_TYPES: LazyLock<FxHashSet<&'static [u8]>> = LazyLock::new(|| {
	let mut s = FxHashSet::<&'static [u8]>::default();
	s.insert(b"application/ecmascript");
	s.insert(b"application/javascript");
	s.insert(b"application/x-ecmascript");
	s.insert(b"application/x-javascript");
	s.insert(b"text/ecmascript");
	s.insert(b"text/javascript");
	s.insert(b"text/javascript1.0");
	s.insert(b"text/javascript1.1");
	s.insert(b"text/javascript1.2");
	s.insert(b"text/javascript1.3");
	s.insert(b"text/javascript1.4");
	s.insert(b"text/javascript1.5");
	s.insert(b"text/jscript");
	s.insert(b"text/livescript");
	s.insert(b"text/x-ecmascript");
	s.insert(b"text/x-javascript");
	s
});

/// Script types whose content is JSON, so whitespace around it is insignificant.
pub fn is_json_script_type(typ: &[u8]) -> bool {
	[b"application/json".as_slice(), b"application/ld+json", b"importmap", b"speculationrules"]
		.iter()
		.any(|t| typ.eq_ignore_ascii_case(t))
}
