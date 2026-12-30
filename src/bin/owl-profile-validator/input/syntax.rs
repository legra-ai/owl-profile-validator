//! Telling an ontology's syntax from its name and first bytes.

use std::{
    io,
    path::{Path, PathBuf},
};

use owl_ontology_pool::LoaderError;
use owl_structural_model::DocumentSyntax;
use tokio::io::AsyncReadExt;

use crate::place::FileName;

/// A file whose content looks like none of the supported syntaxes.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error(
    "{}: not a recognised ontology file; supported are Turtle, N-Triples, Notation3, \
     RDF/XML, JSON-LD, RDFa in HTML, OWL functional syntax, OWL/XML, Manchester syntax and \
     OWL/JSON",
    FileName::of(.0)
)]
pub struct Unsniffable(pub PathBuf);

/// Why a syntax could not be recognised.
#[derive(Debug)]
pub enum SyntaxError {
    Io(PathBuf, io::Error),
    Unknown(Unsniffable),
}

impl From<SyntaxError> for LoaderError {
    fn from(error: SyntaxError) -> Self {
        match error {
            SyntaxError::Io(path, source) => Self::Io { path, source },
            SyntaxError::Unknown(Unsniffable(path)) => Self::UnknownSyntax(path),
        }
    }
}

/// Recognises the syntax of ontology files.
pub struct RecognizedSyntax;

impl RecognizedSyntax {
    /// Leading bytes inspected. Large, because an RDF/XML file may start with
    /// a long list of entity declarations before its first element.
    pub const HEAD_BYTES: usize = 64 * 1024;

    /// The member with which every OWL/JSON document starts.
    const OWL_JSON: &str = "\"owlJson\"";

    /// Whether a file found in a directory may be an ontology, by its name.
    ///
    /// An HTML page is not: most pages are documentation, so it is read only
    /// when somebody names it.
    pub fn is_candidate(path: &Path) -> bool {
        match Self::by_name(path) {
            Some(syntax) => syntax != DocumentSyntax::Rdfa,
            None => Self::is_ambiguous(path),
        }
    }

    /// The syntax of `path`: from its extension where that settles it,
    /// otherwise from its first bytes.
    pub async fn of(path: &Path) -> Result<DocumentSyntax, SyntaxError> {
        if let Some(syntax) = Self::by_name(path) {
            return Ok(syntax);
        }
        let failed = |error| SyntaxError::Io(path.to_path_buf(), error);
        let file = tokio::fs::File::open(path).await.map_err(failed)?;
        // bounded: the first `HEAD_BYTES` of the file.
        let mut head = Vec::new();
        file.take(Self::HEAD_BYTES as u64)
            .read_to_end(&mut head)
            .await
            .map_err(failed)?;
        Self::of_head(path, &head)
    }

    /// The syntax of a document that goes by `path` and starts with `head`.
    pub fn of_head(path: &Path, head: &[u8]) -> Result<DocumentSyntax, SyntaxError> {
        Self::by_content(&String::from_utf8_lossy(head))
            // A page called `.xml` was found, not named.
            .filter(|syntax| *syntax != DocumentSyntax::Rdfa || !Self::is_ambiguous(path))
            .ok_or_else(|| SyntaxError::Unknown(Unsniffable(path.to_path_buf())))
    }

    fn extension(path: &Path) -> Option<String> {
        path.extension()
            .and_then(|extension| extension.to_str())
            .map(str::to_ascii_lowercase)
    }

    fn by_name(path: &Path) -> Option<DocumentSyntax> {
        Some(match Self::extension(path)?.as_str() {
            "ofn" | "fss" => DocumentSyntax::Functional,
            "owx" => DocumentSyntax::OwlXml,
            "omn" => DocumentSyntax::Manchester,
            "ttl" => DocumentSyntax::Turtle,
            "nt" => DocumentSyntax::NTriples,
            "n3" => DocumentSyntax::N3,
            "jsonld" => DocumentSyntax::JsonLd,
            "owj" | "owjl" => DocumentSyntax::OwlJson,
            "html" | "htm" | "xhtml" => DocumentSyntax::Rdfa,
            _ => return None,
        })
    }

    /// Extensions used for several syntaxes.
    fn is_ambiguous(path: &Path) -> bool {
        matches!(
            Self::extension(path).as_deref(),
            Some("owl" | "rdf" | "rdfs" | "xml")
        )
    }

    /// The syntax of text that starts with `head`.
    fn by_content(head: &str) -> Option<DocumentSyntax> {
        let text = head.trim_start_matches('\u{feff}').trim_start();
        if Self::is_page(text) {
            return Some(DocumentSyntax::Rdfa);
        }
        if Self::is_xml(text) {
            return if text.contains(":RDF") || text.contains("<RDF") {
                Some(DocumentSyntax::RdfXml)
            } else if text.contains("<Ontology") || text.contains(":Ontology ") {
                Some(DocumentSyntax::OwlXml)
            } else {
                None
            };
        }
        let text = Self::after_comments(text);
        let opens = |word: &str, with: char| {
            text.strip_prefix(word)
                .is_some_and(|rest| rest.trim_start().starts_with(with))
        };
        if opens("Prefix", '(') || opens("Ontology", '(') {
            Some(DocumentSyntax::Functional)
        } else if opens("Prefix", ':') || opens("Ontology", ':') {
            Some(DocumentSyntax::Manchester)
        } else if opens("", '{') || Self::is_json_array(text) {
            Some(if text.contains(Self::OWL_JSON) {
                DocumentSyntax::OwlJson
            } else {
                DocumentSyntax::JsonLd
            })
        } else if text.is_empty() || text.contains('\0') {
            None
        } else {
            Some(DocumentSyntax::Turtle)
        }
    }

    /// Markup, as opposed to a Turtle document that starts with `<iri>`.
    fn is_xml(text: &str) -> bool {
        let Some(rest) = text.strip_prefix('<') else {
            return false;
        };
        rest.starts_with(['?', '!'])
            || rest
                .split(|letter: char| letter.is_whitespace() || letter == '>')
                .next()
                .is_some_and(|name| {
                    let local = name.rsplit(':').next().unwrap_or(name);
                    matches!(local, "RDF" | "Ontology")
                })
    }

    /// HTML, or XHTML after an XML declaration.
    fn is_page(text: &str) -> bool {
        const DOCTYPE: &str = "<!doctype html";
        const ROOT: &str = "<html";
        let text = match text
            .strip_prefix("<?xml")
            .and_then(|rest| rest.split_once("?>"))
        {
            Some((_, rest)) => rest.trim_start(),
            None => text,
        };
        [DOCTYPE, ROOT].iter().any(|start| {
            text.get(..start.len())
                .is_some_and(|text| text.eq_ignore_ascii_case(start))
        })
    }

    /// `[` also opens a blank node in Turtle; in JSON a value follows it.
    fn is_json_array(text: &str) -> bool {
        text.strip_prefix('[')
            .is_some_and(|rest| rest.trim_start().starts_with(['{', '[', '"']))
    }

    fn after_comments(mut text: &str) -> &str {
        while text.starts_with('#') {
            text = text
                .split_once('\n')
                .map_or("", |(_, rest)| rest)
                .trim_start();
        }
        text
    }
}

#[cfg(test)]
mod tests {
    use owl_structural_model::DocumentSyntax as Syntax;

    use super::RecognizedSyntax;

    #[test]
    fn the_first_bytes_tell_the_syntaxes_apart() {
        for (head, syntax) in [
            (
                "<?xml version=\"1.0\"?>\n<rdf:RDF xmlns:rdf=\"x\">",
                Some(Syntax::RdfXml),
            ),
            ("<rdf:RDF xmlns:rdf=\"x\">", Some(Syntax::RdfXml)),
            (
                "<?xml version=\"1.0\"?><!DOCTYPE rdf:RDF [",
                Some(Syntax::RdfXml),
            ),
            (
                "<?xml version=\"1.0\"?>\n<Ontology xmlns=\"x\">",
                Some(Syntax::OwlXml),
            ),
            ("<catalog/>", Some(Syntax::Turtle)),
            ("<?xml version=\"1.0\"?><catalog/>", None),
            (
                "# note\nPrefix( :=<http://example.org/>)",
                Some(Syntax::Functional),
            ),
            ("Ontology(<http://example.org/>", Some(Syntax::Functional)),
            ("Prefix: owl: <x>", Some(Syntax::Manchester)),
            ("{\"@context\": {}}", Some(Syntax::JsonLd)),
            ("[ {\"@id\": \"x\"}]", Some(Syntax::JsonLd)),
            ("{\n  \"owlJson\": \"1\"", Some(Syntax::OwlJson)),
            ("<!DOCTYPE html>\n<html>", Some(Syntax::Rdfa)),
            ("<html lang=\"en\">", Some(Syntax::Rdfa)),
            (
                "<?xml version=\"1.0\"?>\n<html xmlns=\"x\">",
                Some(Syntax::Rdfa),
            ),
            ("[] a owl:Ontology .", Some(Syntax::Turtle)),
            ("@prefix : <x> .", Some(Syntax::Turtle)),
            ("<http://example.org/o> a <x> .", Some(Syntax::Turtle)),
            ("PK\u{3}\u{4}\0\0", None),
            ("  \n", None),
        ] {
            assert_eq!(RecognizedSyntax::by_content(head), syntax, "{head}");
        }
    }
}
