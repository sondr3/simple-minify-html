use crate::spec::tag::ns::Namespace;

/// How the value of an attribute may be minified.
///
/// Everything here must be safe for any document: an entry may only be added if a browser treats
/// the minified form identically to the original.
#[derive(Default, Clone, Copy, PartialEq, Eq, Debug)]
pub struct AttributeMinification {
    /// The presence of the attribute is all that matters, so the value can be dropped.
    pub boolean: bool,
    /// The value is matched ASCII case-insensitively, so it can be lowercased.
    pub case_insensitive: bool,
    /// Runs of whitespace in the value can be collapsed to a single space.
    pub collapse: bool,
    /// The attribute can be removed if it has this value.
    pub default_value: Option<&'static [u8]>,
    /// The attribute can be removed if its value is empty.
    pub redundant_if_empty: bool,
    /// Leading and trailing whitespace in the value can be removed.
    pub trim: bool,
}

const NONE: AttributeMinification = AttributeMinification {
    boolean: false,
    case_insensitive: false,
    collapse: false,
    default_value: None,
    redundant_if_empty: false,
    trim: false,
};

const BOOLEAN: AttributeMinification = AttributeMinification {
    boolean: true,
    ..NONE
};

const REDUNDANT_IF_EMPTY: AttributeMinification = AttributeMinification {
    redundant_if_empty: true,
    ..NONE
};

/// An enumerated attribute whose missing and invalid value defaults are both `value`.
const fn enumerated_default(value: &'static [u8]) -> AttributeMinification {
    AttributeMinification {
        case_insensitive: true,
        default_value: Some(value),
        redundant_if_empty: true,
        ..NONE
    }
}

/// An attribute that is redundant if it has exactly `value`.
const fn default(value: &'static [u8]) -> AttributeMinification {
    AttributeMinification {
        default_value: Some(value),
        ..NONE
    }
}

/// Boolean attributes as defined by the HTML specification.
///
/// Attributes that look boolean but are really enumerated (`crossorigin`, `download`, `capture`,
/// `hidden`) must not be listed here, as their value is significant.
fn is_boolean(attr: &[u8]) -> bool {
    matches!(
        attr,
        b"allowfullscreen"
            | b"async"
            | b"autofocus"
            | b"autoplay"
            | b"checked"
            | b"controls"
            | b"default"
            | b"defer"
            | b"disabled"
            | b"disablepictureinpicture"
            | b"disableremoteplayback"
            | b"formnovalidate"
            | b"inert"
            | b"ismap"
            | b"itemscope"
            | b"loop"
            | b"multiple"
            | b"muted"
            | b"nomodule"
            | b"novalidate"
            | b"open"
            | b"playsinline"
            | b"readonly"
            | b"required"
            | b"reversed"
            | b"selected"
    )
}

fn html(tag: &[u8], attr: &[u8]) -> AttributeMinification {
    match (tag, attr) {
        (_, b"class") => AttributeMinification {
            collapse: true,
            redundant_if_empty: true,
            trim: true,
            ..NONE
        },
        (_, b"style") => AttributeMinification {
            redundant_if_empty: true,
            trim: true,
            ..NONE
        },
        (_, b"id" | b"dir") => REDUNDANT_IF_EMPTY,

        (b"area", b"shape") => enumerated_default(b"rect"),
        (b"button", b"type") => AttributeMinification {
            trim: true,
            ..enumerated_default(b"submit")
        },
        (b"col" | b"colgroup", b"span") => AttributeMinification {
            redundant_if_empty: true,
            ..default(b"1")
        },
        (b"form", b"enctype") => enumerated_default(b"application/x-www-form-urlencoded"),
        (b"form", b"method") => enumerated_default(b"get"),
        (b"iframe" | b"img", b"loading") => enumerated_default(b"eager"),
        (b"img", b"decoding") => enumerated_default(b"auto"),
        (b"input", b"type") => enumerated_default(b"text"),
        (b"link" | b"style", b"type") => AttributeMinification {
            redundant_if_empty: true,
            ..default(b"text/css")
        },
        // The JavaScript MIME types are handled by the caller.
        (b"script", b"type") => AttributeMinification {
            case_insensitive: true,
            redundant_if_empty: true,
            trim: true,
            ..NONE
        },
        (b"style", b"media") => AttributeMinification {
            redundant_if_empty: true,
            ..default(b"all")
        },

        // `hidden` is enumerated since `until-found` was added, see `minify_attr`.
        (_, b"hidden") => BOOLEAN,
        // The value of a boolean attribute is only known to be meaningless on built-in elements.
        _ if is_boolean(attr) && !tag.contains(&b'-') => BOOLEAN,

        _ => NONE,
    }
}

fn svg(attr: &[u8]) -> AttributeMinification {
    match attr {
        b"class" | b"id" => REDUNDANT_IF_EMPTY,
        b"style" => AttributeMinification {
            redundant_if_empty: true,
            trim: true,
            ..NONE
        },
        b"d" => AttributeMinification {
            collapse: true,
            redundant_if_empty: true,
            trim: true,
            ..NONE
        },
        _ => NONE,
    }
}

/// Look up how the attribute `attr` on the element `tag` may be minified. Both names must be
/// lowercase.
pub fn attribute_minification(ns: Namespace, tag: &[u8], attr: &[u8]) -> AttributeMinification {
    match ns {
        Namespace::Html => html(tag, attr),
        Namespace::Svg => svg(attr),
    }
}
