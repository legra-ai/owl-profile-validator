//! One RDF/XML ontology document of the closure, parsed by `rdf-xml-codec`.

use std::{
    num::NonZeroUsize,
    path::{Path, PathBuf},
};

use iri_rfc3987::Iri;
use owl_profile_validator::DocumentId;
use rdf_structural_model::Triple;
use rdf_xml_codec::{Config, RdfXmlReader};

use crate::dtd::ExpandedDocument;

/// A local ontology document and its position in the closure.
#[derive(Debug, Clone)]
pub struct OntologyFile {
    id: DocumentId,
    path: PathBuf,
}

/// The document could not be read completely.
#[derive(Debug, Clone)]
pub struct ParseFailure {
    pub path: PathBuf,
    /// Triples delivered before the failure.
    pub triples: u64,
    pub error: String,
}

/// A completely read document.
#[derive(Debug, Clone, Copy)]
pub struct Parsed {
    pub triples: u64,
    /// DTD entities the harness expanded before parsing.
    pub entities: usize,
}

impl OntologyFile {
    #[must_use]
    pub fn new(id: DocumentId, path: PathBuf) -> Self {
        Self { id, path }
    }

    #[must_use]
    pub fn id(&self) -> DocumentId {
        self.id
    }

    #[must_use]
    pub fn path(&self) -> &Path {
        &self.path
    }

    fn config(&self, size: usize) -> Result<Config, String> {
        let scope = Iri::parse_owned(format!("urn:fibo-closure:document:{}", self.id.index()))
            .map_err(|e| format!("blank-node scope: {e:?}"))?;
        let base = Iri::parse_owned(format!("file://{}", self.path.display()))
            .map_err(|e| format!("{}: base IRI: {e:?}", self.path.display()))?;
        let budget = NonZeroUsize::new(size.max(1)).ok_or("empty budget")?;
        Ok(Config::new(scope, base, budget))
    }

    /// Pull every triple of the document into `each`, one at a time, and
    /// return the triple count and how many DTD entities were expanded.
    ///
    /// Triples delivered before a failure stay delivered; the failure names
    /// how many there were.
    ///
    /// # Errors
    ///
    /// Returns the I/O or parse failure.
    pub async fn read(&self, mut each: impl FnMut(Triple)) -> Result<Parsed, ParseFailure> {
        let fail = |triples, error: String| ParseFailure {
            path: self.path.clone(),
            triples,
            error,
        };
        let bytes = tokio::fs::read(&self.path)
            .await
            .map_err(|e| fail(0, e.to_string()))?;
        let text = String::from_utf8(bytes).map_err(|e| fail(0, e.to_string()))?;
        let expanded = ExpandedDocument::expand(text);
        let config = self.config(expanded.text.len()).map_err(|e| fail(0, e))?;
        let mut reader = RdfXmlReader::new(expanded.text.as_bytes(), config);
        let mut triples = 0;
        loop {
            match reader.next_triple().await {
                Ok(Some(triple)) => {
                    triples += 1;
                    each(triple);
                }
                Ok(None) => {
                    return Ok(Parsed {
                        triples,
                        entities: expanded.entities,
                    });
                }
                Err(error) => return Err(fail(triples, error.to_string())),
            }
        }
    }
}
