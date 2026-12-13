/// Whether elements named `name`, which must be lowercase, never have content or a closing tag.
pub fn is_void_tag(name: &[u8]) -> bool {
	matches!(
		name,
		b"area"
			| b"base" | b"br"
			| b"col" | b"embed"
			| b"hr" | b"img"
			| b"input"
			| b"keygen"
			| b"link" | b"meta"
			| b"param"
			| b"source"
			| b"track"
			| b"wbr"
	)
}
