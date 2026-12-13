// Rules sourced from https://html.spec.whatwg.org/multipage/syntax.html#syntax-tag-omission.
// TODO Opening tags

use std::sync::LazyLock;

use rustc_hash::{FxHashMap, FxHashSet};

enum ClosingTagOmissionRuleIfLast {
	// Closing tag can always be omitted if it's the last node of its parent's children.
	Always,
	// Closing tag can never be omitted if it's the last node of its parent's children.
	Never,
	// Closing tag can be omitted if it's the last node of its parent's children and the closing tag of the parent closes
	// it, see `closing_tag_closes_children`.
	ParentClosesChildren,
}

/// Whether the closing tag of `parent` also closes any `<p>`, `<li>` or `<dd>` still open inside it.
///
/// The parser ignores the closing tag of every other element while one of those is open, or moves
/// nodes around for a formatting element like `<b>`, so their closing tag has to stay in e.g.
/// `<my-card><p>text</p></my-card>` and `<span><p>text</p></span>`.
///
/// Use an empty slice for `parent` if none, where the end of the document closes everything.
fn closing_tag_closes_children(parent: &[u8]) -> bool {
	matches!(
		parent,
		b"" | b"address"
			| b"article"
			| b"aside"
			| b"blockquote"
			| b"body" | b"button"
			| b"caption"
			| b"center"
			| b"dd" | b"details"
			| b"dialog"
			| b"dir" | b"div"
			| b"dl" | b"dt"
			| b"fieldset"
			| b"figcaption"
			| b"figure"
			| b"footer"
			| b"form" | b"h1"
			| b"h2" | b"h3"
			| b"h4" | b"h5"
			| b"h6" | b"header"
			| b"hgroup"
			| b"html" | b"li"
			| b"listing"
			| b"main" | b"marquee"
			| b"menu" | b"nav"
			| b"object"
			| b"ol" | b"pre"
			| b"search"
			| b"section"
			| b"summary"
			| b"td" | b"template"
			| b"th" | b"ul"
	)
}

// What this means in effect while parsing:
// - Given we are processing the content of some element B, which itself is inside A (e.g. <A><B>):
//   - If we see `</C` and B != C:
//     - If C is A or any other open ancestor, B is closed implicitly.
//   - If we see `<C` and maybe B == C:
//     - If C is in followed_by, B is closed implicitly.
struct ClosingTagOmissionRule {
	// Closing tag can be omitted if immediately followed by an element node with one of these tag names.
	followed_by: FxHashSet<&'static [u8]>,
	// Closing tag can be omitted if it's the last node of its parent's children.
	is_last: ClosingTagOmissionRuleIfLast,
}

static HTML_CLOSING_TAG_OMISSION_RULE: LazyLock<ClosingTagOmissionRule> = LazyLock::new(|| ClosingTagOmissionRule {
	followed_by: FxHashSet::default(),
	is_last: ClosingTagOmissionRuleIfLast::Always,
});

static HEAD_CLOSING_TAG_OMISSION_RULE: LazyLock<ClosingTagOmissionRule> = LazyLock::new(|| ClosingTagOmissionRule {
	followed_by: {
		let mut s = FxHashSet::<&'static [u8]>::default();
		s.insert(b"body");
		s
	},
	is_last: ClosingTagOmissionRuleIfLast::Always,
});

static BODY_CLOSING_TAG_OMISSION_RULE: LazyLock<ClosingTagOmissionRule> = LazyLock::new(|| ClosingTagOmissionRule {
	followed_by: FxHashSet::default(),
	is_last: ClosingTagOmissionRuleIfLast::Always,
});

static LI_CLOSING_TAG_OMISSION_RULE: LazyLock<ClosingTagOmissionRule> = LazyLock::new(|| ClosingTagOmissionRule {
	followed_by: {
		let mut s = FxHashSet::<&'static [u8]>::default();
		s.insert(b"li");
		s
	},
	is_last: ClosingTagOmissionRuleIfLast::ParentClosesChildren,
});

static DT_CLOSING_TAG_OMISSION_RULE: LazyLock<ClosingTagOmissionRule> = LazyLock::new(|| ClosingTagOmissionRule {
	followed_by: {
		let mut s = FxHashSet::<&'static [u8]>::default();
		s.insert(b"dt");
		s.insert(b"dd");
		s
	},
	is_last: ClosingTagOmissionRuleIfLast::Never,
});

static DD_CLOSING_TAG_OMISSION_RULE: LazyLock<ClosingTagOmissionRule> = LazyLock::new(|| ClosingTagOmissionRule {
	followed_by: {
		let mut s = FxHashSet::<&'static [u8]>::default();
		s.insert(b"dd");
		s.insert(b"dt");
		s
	},
	is_last: ClosingTagOmissionRuleIfLast::ParentClosesChildren,
});

static P_CLOSING_TAG_OMISSION_RULE: LazyLock<ClosingTagOmissionRule> = LazyLock::new(|| {
	let mut followed_by = FxHashSet::<&'static [u8]>::default();
	followed_by.insert(b"address");
	followed_by.insert(b"article");
	followed_by.insert(b"aside");
	followed_by.insert(b"blockquote");
	followed_by.insert(b"details");
	followed_by.insert(b"div");
	followed_by.insert(b"dl");
	followed_by.insert(b"fieldset");
	followed_by.insert(b"figcaption");
	followed_by.insert(b"figure");
	followed_by.insert(b"footer");
	followed_by.insert(b"form");
	followed_by.insert(b"h1");
	followed_by.insert(b"h2");
	followed_by.insert(b"h3");
	followed_by.insert(b"h4");
	followed_by.insert(b"h5");
	followed_by.insert(b"h6");
	followed_by.insert(b"header");
	followed_by.insert(b"hgroup");
	followed_by.insert(b"hr");
	followed_by.insert(b"main");
	followed_by.insert(b"menu");
	followed_by.insert(b"nav");
	followed_by.insert(b"ol");
	followed_by.insert(b"p");
	followed_by.insert(b"pre");
	followed_by.insert(b"section");
	followed_by.insert(b"table");
	followed_by.insert(b"ul");

	ClosingTagOmissionRule { followed_by, is_last: ClosingTagOmissionRuleIfLast::ParentClosesChildren }
});

static RT_CLOSING_TAG_OMISSION_RULE: LazyLock<ClosingTagOmissionRule> = LazyLock::new(|| ClosingTagOmissionRule {
	followed_by: {
		let mut s = FxHashSet::<&'static [u8]>::default();
		s.insert(b"rt");
		s.insert(b"rp");
		s
	},
	is_last: ClosingTagOmissionRuleIfLast::Always,
});

static RP_CLOSING_TAG_OMISSION_RULE: LazyLock<ClosingTagOmissionRule> = LazyLock::new(|| ClosingTagOmissionRule {
	followed_by: {
		let mut s = FxHashSet::<&'static [u8]>::default();
		s.insert(b"rt");
		s.insert(b"rp");
		s
	},
	is_last: ClosingTagOmissionRuleIfLast::Always,
});

static OPTGROUP_CLOSING_TAG_OMISSION_RULE: LazyLock<ClosingTagOmissionRule> =
	LazyLock::new(|| ClosingTagOmissionRule {
		followed_by: {
			let mut s = FxHashSet::<&'static [u8]>::default();
			s.insert(b"optgroup");
			s
		},
		is_last: ClosingTagOmissionRuleIfLast::Always,
	});

static OPTION_CLOSING_TAG_OMISSION_RULE: LazyLock<ClosingTagOmissionRule> = LazyLock::new(|| ClosingTagOmissionRule {
	followed_by: {
		let mut s = FxHashSet::<&'static [u8]>::default();
		s.insert(b"option");
		s.insert(b"optgroup");
		s
	},
	is_last: ClosingTagOmissionRuleIfLast::Always,
});

static THEAD_CLOSING_TAG_OMISSION_RULE: LazyLock<ClosingTagOmissionRule> = LazyLock::new(|| ClosingTagOmissionRule {
	followed_by: {
		let mut s = FxHashSet::<&'static [u8]>::default();
		s.insert(b"tbody");
		s.insert(b"tfoot");
		s
	},
	is_last: ClosingTagOmissionRuleIfLast::Never,
});

static TBODY_CLOSING_TAG_OMISSION_RULE: LazyLock<ClosingTagOmissionRule> = LazyLock::new(|| ClosingTagOmissionRule {
	followed_by: {
		let mut s = FxHashSet::<&'static [u8]>::default();
		s.insert(b"tbody");
		s.insert(b"tfoot");
		s
	},
	is_last: ClosingTagOmissionRuleIfLast::Always,
});

static TFOOT_CLOSING_TAG_OMISSION_RULE: LazyLock<ClosingTagOmissionRule> = LazyLock::new(|| ClosingTagOmissionRule {
	followed_by: FxHashSet::<&'static [u8]>::default(),
	is_last: ClosingTagOmissionRuleIfLast::Always,
});

static TR_CLOSING_TAG_OMISSION_RULE: LazyLock<ClosingTagOmissionRule> = LazyLock::new(|| ClosingTagOmissionRule {
	followed_by: {
		let mut s = FxHashSet::<&'static [u8]>::default();
		s.insert(b"tr");
		s
	},
	is_last: ClosingTagOmissionRuleIfLast::Always,
});

static TD_CLOSING_TAG_OMISSION_RULE: LazyLock<ClosingTagOmissionRule> = LazyLock::new(|| ClosingTagOmissionRule {
	followed_by: {
		let mut s = FxHashSet::<&'static [u8]>::default();
		s.insert(b"td");
		s.insert(b"th");
		s
	},
	is_last: ClosingTagOmissionRuleIfLast::Always,
});

static TH_CLOSING_TAG_OMISSION_RULE: LazyLock<ClosingTagOmissionRule> = LazyLock::new(|| ClosingTagOmissionRule {
	followed_by: {
		let mut s = FxHashSet::<&'static [u8]>::default();
		s.insert(b"td");
		s.insert(b"th");
		s
	},
	is_last: ClosingTagOmissionRuleIfLast::Always,
});

static CLOSING_TAG_OMISSION_RULES: LazyLock<FxHashMap<&'static [u8], &'static ClosingTagOmissionRule>> =
	LazyLock::new(|| {
		let mut m = FxHashMap::<&'static [u8], &'static ClosingTagOmissionRule>::default();
		m.insert(b"html", &HTML_CLOSING_TAG_OMISSION_RULE);
		m.insert(b"head", &HEAD_CLOSING_TAG_OMISSION_RULE);
		m.insert(b"body", &BODY_CLOSING_TAG_OMISSION_RULE);
		m.insert(b"li", &LI_CLOSING_TAG_OMISSION_RULE);
		m.insert(b"dt", &DT_CLOSING_TAG_OMISSION_RULE);
		m.insert(b"dd", &DD_CLOSING_TAG_OMISSION_RULE);
		m.insert(b"p", &P_CLOSING_TAG_OMISSION_RULE);
		m.insert(b"rt", &RT_CLOSING_TAG_OMISSION_RULE);
		m.insert(b"rp", &RP_CLOSING_TAG_OMISSION_RULE);
		m.insert(b"optgroup", &OPTGROUP_CLOSING_TAG_OMISSION_RULE);
		m.insert(b"option", &OPTION_CLOSING_TAG_OMISSION_RULE);
		m.insert(b"thead", &THEAD_CLOSING_TAG_OMISSION_RULE);
		m.insert(b"tbody", &TBODY_CLOSING_TAG_OMISSION_RULE);
		m.insert(b"tfoot", &TFOOT_CLOSING_TAG_OMISSION_RULE);
		m.insert(b"tr", &TR_CLOSING_TAG_OMISSION_RULE);
		m.insert(b"td", &TD_CLOSING_TAG_OMISSION_RULE);
		m.insert(b"th", &TH_CLOSING_TAG_OMISSION_RULE);
		m
	});

// Use an empty slice for `parent` if no parent.
pub fn can_omit_as_last_node(parent: &[u8], child: &[u8]) -> bool {
	CLOSING_TAG_OMISSION_RULES
		.get(child)
		.filter(|r| match &r.is_last {
			ClosingTagOmissionRuleIfLast::Always => true,
			ClosingTagOmissionRuleIfLast::Never => false,
			ClosingTagOmissionRuleIfLast::ParentClosesChildren => closing_tag_closes_children(parent),
		})
		.is_some()
}

// Use an empty slice for `before` or `after` if no previous/next sibling element.
pub fn can_omit_as_before(before: &[u8], after: &[u8]) -> bool {
	CLOSING_TAG_OMISSION_RULES.get(before).filter(|r| r.followed_by.contains(after)).is_some()
}
