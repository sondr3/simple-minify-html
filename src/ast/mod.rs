use std::{
    borrow::Cow,
    fmt::{Debug, Formatter},
    str::from_utf8,
};

use crate::spec::tag::ns::Namespace;

pub mod c14n;

#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub enum ElementClosingTag {
    Omitted,
    Present,
    SelfClosing,
    Void,
}

#[derive(Copy, Clone, Eq, PartialEq, Debug)]
#[allow(clippy::upper_case_acronyms)]
pub enum ScriptOrStyleLang {
    CSS,
    Data,
    JS,
    JSModule,
}

/// Bytes that borrow from the source unless they had to be changed.
pub type Bytes<'s> = Cow<'s, [u8]>;

pub const EMPTY: Bytes<'static> = Cow::Borrowed(&[]);

pub struct AttrVal<'s> {
    // For serialisation only, not used for equality or value.
    pub quote: Option<u8>,
    pub value: Bytes<'s>,
}

impl AttrVal<'_> {
    pub fn as_slice(&self) -> &[u8] {
        &self.value
    }
}

/// Attributes in source order, without duplicate names.
pub type Attributes<'s> = Vec<(Bytes<'s>, AttrVal<'s>)>;

pub fn get_attr<'a>(attributes: &'a [(Bytes, AttrVal)], name: &[u8]) -> Option<&'a AttrVal<'a>> {
    attributes
        .iter()
        .find(|(n, _)| n.as_ref() == name)
        .map(|(_, v)| v)
}

impl Debug for AttrVal<'_> {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        f.write_str(from_utf8(&self.value).unwrap())
    }
}

impl PartialEq for AttrVal<'_> {
    fn eq(&self, other: &Self) -> bool {
        self.value == other.value
    }
}

impl Eq for AttrVal<'_> {}

#[derive(Eq, PartialEq, Debug, Copy, Clone)]
pub enum RcdataContentType {
    Textarea,
    Title,
}

// Derive Eq for testing.
#[derive(Eq, PartialEq)]
pub enum NodeData<'s> {
    Bang {
        code: Bytes<'s>,
        // If the source unexpectedly ended before `>`, we can't add it, as otherwise output could be longer than source.
        ended: bool,
    },
    Comment {
        code: Bytes<'s>,
        // If the source unexpectedly ended before `-->`, we can't add it, as otherwise output could be longer than source.
        ended: bool,
    },
    Doctype {
        // If the source unexpectedly ended before `>`, we can't add it, as otherwise output could be longer than source.
        ended: bool,
    },
    Element {
        attributes: Attributes<'s>,
        children: Vec<NodeData<'s>>,
        // If the source doesn't have a closing tag, then we can't add one, as otherwise output could be longer than source.
        closing_tag: ElementClosingTag,
        name: Bytes<'s>,
        namespace: Namespace,
        // WARNING: This should only be set during minification, as minification can alter tree (e.g. remove text nodes completely).
        // If the next text or element sibling is an element, this will be set to its tag name.
        // Otherwise, this will be empty. It should be empty on creation.
        next_sibling_element_name: Bytes<'s>,
    },
    Instruction {
        code: Bytes<'s>,
        // Everything between `<?` and `>`, including any trailing `?`.
        ended: bool,
    },
    // <title> or <textarea> element contents.
    RcdataContent {
        typ: RcdataContentType,
        text: Bytes<'s>,
    },
    // Entities should not be decoded in ScriptOrStyleContent.
    ScriptOrStyleContent {
        code: Bytes<'s>,
        lang: ScriptOrStyleLang,
    },
    Text {
        value: Bytes<'s>,
    },
}

impl Debug for NodeData<'_> {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            NodeData::Bang { code, ended } => f
                .debug_struct("Bang")
                .field("code", &from_utf8(code).unwrap().to_string())
                .field("ended", ended)
                .finish(),
            NodeData::Comment { code, ended } => f
                .debug_struct("Comment")
                .field("code", &from_utf8(code).unwrap().to_string())
                .field("ended", ended)
                .finish(),
            NodeData::Doctype { ended } => f.debug_struct("Doctype").field("ended", ended).finish(),
            NodeData::Element {
                attributes,
                children,
                closing_tag,
                name,
                namespace,
                next_sibling_element_name,
            } => f
                .debug_struct("Element")
                .field("tag", &{
                    let mut out = format!("{:?}:{}", namespace, from_utf8(name).unwrap());
                    for (n, v) in attributes {
                        out.push_str(format!(" {}={:?}", from_utf8(n).unwrap(), v).as_str());
                    }
                    out
                })
                .field("children", children)
                .field("closing_tag", closing_tag)
                .field(
                    "next_sibling_element_name",
                    &from_utf8(next_sibling_element_name).unwrap().to_string(),
                )
                .finish(),
            NodeData::Instruction { code, ended } => f
                .debug_struct("Instruction")
                .field("code", &from_utf8(code).unwrap().to_string())
                .field("ended", ended)
                .finish(),
            NodeData::RcdataContent { typ, text } => f
                .debug_struct("RcdataContent")
                .field("typ", typ)
                .field("text", &from_utf8(text).unwrap().to_string())
                .finish(),
            NodeData::ScriptOrStyleContent { code, lang } => f
                .debug_struct("ScriptOrStyleContent")
                .field("code", &from_utf8(code).unwrap().to_string())
                .field("lang", lang)
                .finish(),
            NodeData::Text { value } => f.write_str(from_utf8(value).unwrap()),
        }
    }
}
