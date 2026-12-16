//! Expand the internal DTD entities that FIBO documents declare.
//!
//! `rdf-xml-codec` 0.0.4 refuses any document type declaration
//! ("unsupported RDF/XML construct: DTD"), and every FIBO RDF/XML file
//! starts with one that only declares namespace abbreviations such as
//! `<!ENTITY owl "http://www.w3.org/2002/07/owl#">`. To measure the
//! validator at all, the harness performs the XML processor's internal
//! general-entity expansion itself and reports every document that needed
//! it. Anything beyond plain quoted internal entities is left untouched, so
//! the codec still refuses it.

/// A document with its internal DTD removed and its entities expanded.
#[derive(Debug)]
pub struct ExpandedDocument {
    pub text: String,
    /// How many entity declarations were expanded; zero when the document
    /// had no DTD.
    pub entities: usize,
}

impl ExpandedDocument {
    /// Expand `text`, or return it unchanged when it has no simple DTD.
    #[must_use]
    pub fn expand(text: String) -> Self {
        let Some((start, end, declarations)) = Self::internal_subset(&text) else {
            return Self { text, entities: 0 };
        };
        let Some(entities) = Self::entities(declarations) else {
            return Self { text, entities: 0 };
        };
        let mut body = String::with_capacity(text.len());
        body.push_str(&text[..start]);
        body.push_str(&text[end..]);
        for (name, value) in &entities {
            body = body.replace(&format!("&{name};"), value);
        }
        Self {
            text: body,
            entities: entities.len(),
        }
    }

    /// The byte range of `<!DOCTYPE … [ … ]>` and its internal subset.
    fn internal_subset(text: &str) -> Option<(usize, usize, &str)> {
        let start = text.find("<!DOCTYPE")?;
        let open = start + text[start..].find('[')?;
        let close = open + text[open..].find("]>")?;
        Some((start, close + 2, &text[open + 1..close]))
    }

    /// Plain `<!ENTITY name "value">` declarations; `None` for anything else.
    fn entities(subset: &str) -> Option<Vec<(String, String)>> {
        // bounded: the entity declarations of one document.
        let mut entities = Vec::new();
        let mut rest = subset.trim_start();
        while !rest.is_empty() {
            let declaration = rest.strip_prefix("<!ENTITY")?;
            let declaration = declaration.trim_start();
            let name_end = declaration.find(char::is_whitespace)?;
            let (name, after) = declaration.split_at(name_end);
            let after = after.trim_start();
            let quote = after.chars().next().filter(|c| *c == '"' || *c == '\'')?;
            let value_end = 1 + after[1..].find(quote)?;
            let value = &after[1..value_end];
            if value.contains('&') || value.contains('%') {
                return None;
            }
            let tail = after[value_end + 1..].trim_start().strip_prefix('>')?;
            entities.push((name.to_owned(), value.to_owned()));
            rest = tail.trim_start();
        }
        Some(entities)
    }
}
