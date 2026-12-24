//! Statements short enough to read.

use std::borrow::Cow;

/// Shortens a statement written with full IRIs for display.
pub struct Shorten;

impl Shorten {
    /// The most characters of a statement shown to people.
    const CHARACTERS: usize = 240;

    /// The namespaces every OWL author knows by their prefix.
    const STANDARD: [(&str, &str); 4] = [
        ("http://www.w3.org/2002/07/owl#", "owl"),
        ("http://www.w3.org/1999/02/22-rdf-syntax-ns#", "rdf"),
        ("http://www.w3.org/2000/01/rdf-schema#", "rdfs"),
        ("http://www.w3.org/2001/XMLSchema#", "xsd"),
    ];

    /// `<http://example.org/ns#Dog>` becomes `Dog`, and
    /// `<http://www.w3.org/2002/07/owl#Thing>` `owl:Thing`; quoted text is
    /// kept.
    pub fn statement(text: &str) -> String {
        let mut short = String::with_capacity(text.len());
        let mut rest = text;
        while let Some(start) = rest.find(['<', '"']) {
            short.push_str(&rest[..start]);
            let from = &rest[start..];
            let end = if from.starts_with('"') {
                Self::end_of_literal(from)
            } else {
                from.find('>').map_or(from.len(), |end| end + 1)
            };
            let (piece, after) = from.split_at(end);
            if piece.starts_with('<') {
                short.push_str(&Self::name(piece));
            } else {
                short.push_str(piece);
            }
            rest = after;
        }
        short.push_str(rest);
        match short.char_indices().nth(Self::CHARACTERS) {
            Some((end, _)) => format!("{}…", &short[..end]),
            None => short,
        }
    }

    /// The last part of an IRI, or the IRI itself when it has none.
    fn name(iri: &str) -> Cow<'_, str> {
        let bare = iri.trim_start_matches('<').trim_end_matches('>');
        for (namespace, prefix) in Self::STANDARD {
            if let Some(local) = bare.strip_prefix(namespace) {
                return format!("{prefix}:{local}").into();
            }
        }
        match bare.rsplit(['#', '/', ':']).next() {
            Some(name) if !name.is_empty() => name.into(),
            _ => iri.into(),
        }
    }

    /// The length of the quoted text `from` starts with.
    fn end_of_literal(from: &str) -> usize {
        let mut escaped = false;
        for (index, letter) in from.char_indices().skip(1) {
            match letter {
                _ if escaped => escaped = false,
                '\\' => escaped = true,
                '"' => return index + 1,
                _ => {}
            }
        }
        from.len()
    }
}

#[cfg(test)]
mod tests {
    use super::Shorten;

    #[test]
    fn names_lose_their_namespace_and_literals_stay() {
        assert_eq!(
            Shorten::statement(
                r#"SubClassOf(<http://e.org/a#Dog> <http://e.org/a/Pet>) "<x:y> \" <x:z>"^^<http://www.w3.org/2001/XMLSchema#date>"#
            ),
            r#"SubClassOf(Dog Pet) "<x:y> \" <x:z>"^^xsd:date"#
        );
        assert_eq!(Shorten::name("<http://e.org/a#>"), "<http://e.org/a#>");
        assert_eq!(Shorten::name("http://e.org/a"), "a");
        assert_eq!(Shorten::statement(&"é".repeat(500)).chars().count(), 241);
    }
}
