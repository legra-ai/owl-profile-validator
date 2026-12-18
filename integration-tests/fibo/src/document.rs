//! One ontology document of the closure: RDF/XML parsed by `rdf-xml-codec`, or
//! Turtle parsed by `rdf-turtle-codec`, chosen by the file extension.

use std::{
    num::NonZeroUsize,
    path::{Path, PathBuf},
};

use iri_rfc3987::Iri;
use owl_profile_validator::DocumentId;
use rdf_structural_model::{DatasetItem, Triple};
use rdf_turtle_codec::{RdfVersion, ReadLimits, Syntax, TurtleReader};
use rdf_xml_codec::{Config, RdfXmlReader};
use tokio::{fs::File, io::BufReader};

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
}

/// The longest Turtle token or resolved IRI accepted: FIBO's longest
/// literals are definitions of a few KiB.
const TURTLE_TOKEN_BYTES: NonZeroUsize = NonZeroUsize::new(1 << 20).unwrap();

/// The number of prefix bindings one Turtle document may declare.
const TURTLE_PREFIXES: usize = 4096;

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

    fn is_turtle(&self) -> bool {
        self.path
            .extension()
            .is_some_and(|extension| extension == "ttl")
    }

    fn scope(&self) -> Result<Iri<String>, String> {
        Iri::parse_owned(format!("urn:fibo-closure:document:{}", self.id.index()))
            .map_err(|e| format!("blank-node scope: {e:?}"))
    }

    fn base(&self) -> Result<Iri<String>, String> {
        Iri::parse_owned(format!("file://{}", self.path.display()))
            .map_err(|e| format!("{}: base IRI: {e:?}", self.path.display()))
    }

    fn config(&self, size: usize) -> Result<Config, String> {
        let scope = self.scope()?;
        let base = self.base()?;
        let budget = NonZeroUsize::new(size.max(1)).ok_or("empty budget")?;
        Ok(Config::new(scope, base, budget))
    }

    /// Pull every triple of the document into `each`, one at a time, and
    /// return the triple count. The file is streamed; the internal DTD
    /// entities of an RDF/XML document are expanded by the codec.
    ///
    /// Triples delivered before a failure stay delivered; the failure names
    /// how many there were.
    ///
    /// # Errors
    ///
    /// Returns the I/O or parse failure.
    pub async fn read(&self, each: impl FnMut(Triple)) -> Result<Parsed, ParseFailure> {
        if self.is_turtle() {
            self.read_turtle(each).await
        } else {
            self.read_rdf_xml(each).await
        }
    }

    async fn read_turtle(&self, mut each: impl FnMut(Triple)) -> Result<Parsed, ParseFailure> {
        let fail = |triples, error: String| ParseFailure {
            path: self.path.clone(),
            triples,
            error,
        };
        let file = File::open(&self.path)
            .await
            .map_err(|e| fail(0, e.to_string()))?;
        let scope = self.scope().map_err(|e| fail(0, e))?;
        let base = self.base().map_err(|e| fail(0, e))?;
        let limits = ReadLimits {
            token_bytes: TURTLE_TOKEN_BYTES,
            prefixes: TURTLE_PREFIXES,
        };
        let mut reader = TurtleReader::new(
            BufReader::new(file),
            Syntax::Turtle,
            RdfVersion::V11,
            scope,
            limits,
        )
        .with_base(base)
        .map_err(|e| fail(0, e.to_string()))?;
        let mut triples = 0;
        loop {
            match reader.next_item().await {
                Ok(Some(DatasetItem::Quad(quad))) => {
                    triples += 1;
                    each(quad.into_parts().0);
                }
                Ok(Some(_)) => {}
                Ok(None) => return Ok(Parsed { triples }),
                Err(error) => return Err(fail(triples, error.to_string())),
            }
        }
    }

    async fn read_rdf_xml(&self, mut each: impl FnMut(Triple)) -> Result<Parsed, ParseFailure> {
        let fail = |triples, error: String| ParseFailure {
            path: self.path.clone(),
            triples,
            error,
        };
        let file = File::open(&self.path)
            .await
            .map_err(|e| fail(0, e.to_string()))?;
        let size = file
            .metadata()
            .await
            .map_err(|e| fail(0, e.to_string()))?
            .len();
        let size = usize::try_from(size).map_err(|e| fail(0, e.to_string()))?;
        let config = self.config(size).map_err(|e| fail(0, e))?;
        let mut reader = RdfXmlReader::new(BufReader::new(file), config);
        let mut triples = 0;
        loop {
            match reader.next_triple().await {
                Ok(Some(triple)) => {
                    triples += 1;
                    each(triple);
                }
                Ok(None) => {
                    return Ok(Parsed { triples });
                }
                Err(error) => return Err(fail(triples, error.to_string())),
            }
        }
    }
}
