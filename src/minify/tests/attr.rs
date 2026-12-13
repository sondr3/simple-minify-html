use crate::minify::attr::{encode_unquoted, encode_using_double_quotes, encode_using_single_quotes, quoted_lengths};

#[test]
fn test_encode_using_double_quotes() {
	let min = encode_using_double_quotes(br#"abr"aca"dab &amp&amp;  ""10";""8"$4 a""#);
	assert_eq!(min.str(), r#""abr&#34;aca&#34;dab &amp&amp;  &#34;&#34;10&#34;;&#34;&#34;8&#34;$4 a&#34;""#,);
}

#[test]
fn test_encode_using_single_quotes() {
	let min = encode_using_single_quotes(br#"'abr'aca'dab   &amp&amp;''10';''8'$4 a'"#);
	assert_eq!(min.str(), r#"'&#39;abr&#39;aca&#39;dab   &amp&amp;&#39;&#39;10&#39;;&#39;&#39;8&#39;$4 a&#39;'"#,);
}

#[test]
fn test_encode_unquoted() {
	let min = encode_unquoted(br#""123' 'h   0 &amp&amp; ;abbibi "' \ >& 3>;"#);
	assert_eq!(
		min.str(),
		r#"&#34;123&#39;&#32;&#39;h&#32;&#32;&#32;0&#32;&amp&amp;&#32;;abbibi&#32;&#34;&#39;&#32;\&#32;&gt;&&#32;3&gt;;"#,
	);
}

#[test]
fn test_quoted_lengths_match_what_is_written() {
	// Every byte on its own and next to others, so that each escape is counted as it is written.
	for c in 0..=u8::MAX {
		let value = [b'a', c, c, b'b'];
		let written = (
			encode_using_double_quotes(&value).len(),
			encode_using_single_quotes(&value).len(),
			encode_unquoted(&value).len(),
		);
		assert_eq!(quoted_lengths(&value), written, "byte {c}");
	}
	let value = br#"a "b" 'c' d=e`f <g>"#;
	assert_eq!(encode_using_double_quotes(value).len(), encode_using_double_quotes(value).str().len());
	assert_eq!(encode_using_single_quotes(value).len(), encode_using_single_quotes(value).str().len());
	assert_eq!(encode_unquoted(value).len(), encode_unquoted(value).str().len());
}
