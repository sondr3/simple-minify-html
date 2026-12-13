use crate::config::Config;

pub fn minify_comment(config: &Config, out: &mut Vec<u8>, code: &[u8], ended: bool) {
	let is_ssi = code.starts_with(b"#");
	if config.keep_comments || (is_ssi && config.keep_ssi_comments) {
		out.extend_from_slice(b"<!--");
		out.extend_from_slice(code);
		if ended {
			out.extend_from_slice(b"-->");
		};
	};
}
