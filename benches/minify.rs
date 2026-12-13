//! Measures how fast documents are minified, without any dependencies.
//!
//! ```sh
//! cargo bench
//! cargo bench --all-features
//! # Measure files of your own instead of the generated documents.
//! cargo bench -- page.html other.html
//! ```

use std::fmt::Write;
use std::hint::black_box;
use std::time::{Duration, Instant};

use simple_minify_html::minify;

// How long each document is measured for, and in how many rounds, of which the fastest counts.
const ROUNDS: u32 = 10;
const ROUND: Duration = Duration::from_millis(200);

// A small random number generator, so that documents are the same on every run.
struct Rng(u64);

impl Rng {
	fn next(&mut self, below: usize) -> usize {
		self.0 ^= self.0 << 13;
		self.0 ^= self.0 >> 7;
		self.0 ^= self.0 << 17;
		(self.0 % below as u64) as usize
	}
}

const WORDS: &[&str] = &[
	"the",
	"quick",
	"brown",
	"fox",
	"jumps",
	"over",
	"lazy",
	"dog",
	"a",
	"minifier",
	"is",
	"only",
	"as",
	"good",
	"its",
	"parser",
	"caf\u{e9}",
	"na\u{ef}ve",
	"&amp;",
	"&lt;tag&gt;",
	"R&D",
	"\u{201c}quoted\u{201d}",
	"1 < 2",
	"x &copy; y",
];

fn words(out: &mut String, rng: &mut Rng, count: usize) {
	for i in 0..count {
		if i > 0 {
			out.push_str(if rng.next(8) == 0 { "\n\t\t" } else { " " });
		}
		out.push_str(WORDS[rng.next(WORDS.len())]);
	}
}

fn head(out: &mut String, title: &str) {
	write!(
		out,
		"<!DOCTYPE html>\n<html lang=\"en\">\n<head>\n\t<meta charset=\"utf-8\">\n\t<title>{title}</title>\n\t<link \
		 rel=\"stylesheet\" type=\"text/css\" href=\"/style.css\">\n</head>\n<body class=\"page  {title}\">\n"
	)
	.unwrap();
}

// Mostly prose in paragraphs, with inline elements, entities and comments.
fn text_document() -> String {
	let mut rng = Rng(0x2545_f491_4f6c_dd1d);
	let mut out = String::new();
	head(&mut out, "text");
	for section in 0..400 {
		write!(out, "<section id=\"section-{section}\">\n\t<h2 class=\"title\">").unwrap();
		words(&mut out, &mut rng, 6);
		out.push_str("</h2>\n\t<!-- A comment that is removed. -->\n");
		for _ in 0..6 {
			out.push_str("\t<p>\n\t\t");
			words(&mut out, &mut rng, 30);
			out.push_str(" <a href=\"/a/b?c=1&amp;d=2\" title=\"A link\">");
			words(&mut out, &mut rng, 3);
			out.push_str("</a> <em>");
			words(&mut out, &mut rng, 4);
			out.push_str("</em> <code>a &lt; b</code>\n\t</p>\n");
		}
		out.push_str("</section>\n");
	}
	out.push_str("</body>\n</html>\n");
	out
}

// Mostly elements and attributes, as in tables, lists and generated markup.
fn markup_document() -> String {
	let mut rng = Rng(0x9e37_79b9_7f4a_7c15);
	let mut out = String::new();
	head(&mut out, "markup");
	out.push_str(
		"<table class=\"data\">\n\t<thead>\n\t\t<tr><th>Name</th><th>Value</th><th>Link</th></tr>\n\t</thead>\n\t<tbody>\n",
	);
	for row in 0..4000 {
		let value = rng.next(100_000);
		write!(
			out,
			"\t\t<tr class=\"row  {parity}\" id=\"row-{row}\" data-value='{value}'>\n\t\t\t<td class=\"name\"><span \
			 class=\"label\" title=\"It's row {row}\">Row {row}</span></td>\n\t\t\t<td class=\"value\" \
			 style=\"text-align: right\">{value}</td>\n\t\t\t<td><a class=\"link\" href=\"/rows/{row}?sort=asc&amp;page=2\" \
			 target=\"_self\">Open</a> <input type=\"checkbox\" name=\"row\" value=\"{row}\" checked=\"checked\" \
			 disabled></td>\n\t\t</tr>\n",
			parity = if row % 2 == 0 { "even" } else { "odd" },
		)
		.unwrap();
	}
	out.push_str("\t</tbody>\n</table>\n<ul>\n");
	for item in 0..4000 {
		writeln!(out, "\t<li><a href=\"#row-{item}\">Item {item}</a></li>").unwrap();
	}
	out.push_str("</ul>\n<svg viewBox=\"0 0 100 100\">\n");
	for shape in 0..2000 {
		writeln!(out, "\t<g><circle cx=\"{}\" cy=\"{}\" r=\"2\"></circle></g>", shape % 100, rng.next(100)).unwrap();
	}
	out.push_str("</svg>\n</body>\n</html>\n");
	out
}

fn bench(name: &str, src: &[u8]) {
	let mut fastest = Duration::MAX;
	let mut len = 0;
	for _ in 0..ROUNDS {
		let start = Instant::now();
		let mut runs = 0;
		while start.elapsed() < ROUND {
			len = black_box(minify(black_box(src), None)).expect("document is UTF-8").len();
			runs += 1;
		}
		fastest = fastest.min(start.elapsed() / runs);
	}
	println!(
		"{name:<24} {:>9} bytes {:>8.1} MB/s {:>10.1?} per run, {:.1}% of its size",
		src.len(),
		src.len() as f64 / 1e6 / fastest.as_secs_f64(),
		fastest,
		100.0 * len as f64 / src.len() as f64,
	);
}

fn main() {
	// Cargo passes flags of its own, like `--bench`.
	let files = std::env::args().skip(1).filter(|arg| !arg.starts_with('-')).collect::<Vec<_>>();
	if files.is_empty() {
		bench("text", text_document().as_bytes());
		bench("markup", markup_document().as_bytes());
	};
	for file in files {
		match std::fs::read(&file) {
			Ok(src) => bench(&file, &src),
			Err(err) => eprintln!("{file}: {err}"),
		}
	}
}
