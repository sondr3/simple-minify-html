use crate::config::Config;

pub fn minify_instruction(config: &Config, out: &mut Vec<u8>, code: &[u8], ended: bool) {
	if !config.remove_processing_instructions {
		out.extend_from_slice(b"<?");
		out.extend_from_slice(code);
		if ended {
			out.extend_from_slice(b">");
		};
	};
}
