//! Spotium speaks English. The engine still words its texts through these
//! functions, so a translation can be added in one place.

use std::borrow::Cow;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Locale {
    #[default]
    English,
}

pub fn gettext(_: Locale, text: &'static str) -> Cow<'static, str> {
    Cow::Borrowed(text)
}

pub fn pgettext(_: Locale, _context: &str, text: &'static str) -> Cow<'static, str> {
    Cow::Borrowed(text)
}

pub fn ngettext(_: Locale, one: &'static str, many: &'static str, count: u32) -> Cow<'static, str> {
    Cow::Borrowed(if count == 1 { one } else { many })
}
