//! One-line forms of diagnostics.

use std::fmt;

use crate::compact::compact_iris;

/// Shorten a diagnostic to one readable line.
#[must_use]
pub fn summarize(evidence: &impl fmt::Debug) -> String {
    const LIMIT: usize = 400;
    let text = compact_iris(&format!("{evidence:?}"));
    if text.len() <= LIMIT {
        return text;
    }
    let mut end = LIMIT;
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    format!("{}…", &text[..end])
}
