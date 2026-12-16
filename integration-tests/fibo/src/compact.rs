//! Shorten the `Debug` form of diagnostics: IRIs print as `<…>`.

const IRI_OPEN: &str = "Iri { scheme: \"";

/// Rewrite every `Iri { scheme: …, path: …, … }` debug struct as `<iri>`.
#[must_use]
pub fn compact_iris(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find(IRI_OPEN) {
        out.push_str(&rest[..start]);
        let tail = &rest[start..];
        match closing_brace(tail) {
            Some(end) => {
                out.push('<');
                out.push_str(&iri_text(&tail[..end]));
                out.push('>');
                rest = &tail[end..];
            }
            None => {
                out.push_str(tail);
                rest = "";
            }
        }
    }
    out.push_str(rest);
    out
}

/// The byte offset just past the brace that closes the struct at `text`.
fn closing_brace(text: &str) -> Option<usize> {
    let mut depth = 0usize;
    let mut quoted = false;
    for (offset, character) in text.char_indices() {
        match character {
            '"' => quoted = !quoted,
            '{' if !quoted => depth += 1,
            '}' if !quoted => {
                depth = depth.checked_sub(1)?;
                if depth == 0 {
                    return Some(offset + 1);
                }
            }
            _ => {}
        }
    }
    None
}

/// Reassemble scheme, host, path and fragment from one debug struct.
fn iri_text(debug: &str) -> String {
    let field = |name: &str| -> Option<&str> {
        let start = debug.find(&format!("{name}: \""))? + name.len() + 3;
        let length = debug[start..].find('"')?;
        Some(&debug[start..start + length])
    };
    let fragment = debug.find("fragment: Some(\"").and_then(|start| {
        let start = start + "fragment: Some(\"".len();
        debug[start..]
            .find('"')
            .map(|length| &debug[start..start + length])
    });
    let mut iri = format!("{}:", field("scheme").unwrap_or("?"));
    if let Some(host) = field("host") {
        iri.push_str("//");
        iri.push_str(host);
    }
    iri.push_str(field("path").unwrap_or(""));
    if let Some(fragment) = fragment {
        iri.push('#');
        iri.push_str(fragment);
    }
    iri
}
