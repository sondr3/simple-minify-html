/// Whether `mime`, which must be lowercase, is a JavaScript MIME type.
pub fn is_javascript_mime_type(mime: &[u8]) -> bool {
	matches!(
		mime,
		b"application/ecmascript"
			| b"application/javascript"
			| b"application/x-ecmascript"
			| b"application/x-javascript"
			| b"text/ecmascript"
			| b"text/javascript"
			| b"text/javascript1.0"
			| b"text/javascript1.1"
			| b"text/javascript1.2"
			| b"text/javascript1.3"
			| b"text/javascript1.4"
			| b"text/javascript1.5"
			| b"text/jscript"
			| b"text/livescript"
			| b"text/x-ecmascript"
			| b"text/x-javascript"
	)
}

/// Script types whose content is JSON, so whitespace around it is insignificant.
pub fn is_json_script_type(typ: &[u8]) -> bool {
	[b"application/json".as_slice(), b"application/ld+json", b"importmap", b"speculationrules"]
		.iter()
		.any(|t| typ.eq_ignore_ascii_case(t))
}
