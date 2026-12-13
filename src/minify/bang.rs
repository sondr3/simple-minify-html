use crate::config::Config;

pub fn minify_bang(config: &Config, out: &mut Vec<u8>, code: &[u8], ended: bool) {
	if !config.remove_bangs {
		out.extend_from_slice(b"<!");
		out.extend_from_slice(code);
		if ended {
			out.extend_from_slice(b">");
		};
	};
}
