//! The IRIs an ontology file goes by, read from its header alone.

use std::{num::NonZeroUsize, path::Path};

use iri_rfc3987::Iri;
use owl_ontology_pool::{LoaderError, LocalLoader};
use owl_structural_model::{DocumentSource, DocumentSyntax, NoDeclarations, OntologyLoader};
use rdf_structural_model::{DatasetItem, Subject, Term, Triple};
use rdf_turtle_codec::{RdfVersion, ReadLimits, Syntax, TurtleReader};
use rdf_xml_codec::{Config, RdfXmlReader};
use tokio::{fs::File, io::BufReader};

/// The largest token of a Turtle header.
const TOKEN_BYTES: NonZeroUsize = NonZeroUsize::new(1 << 20).expect("nonzero");
/// The most prefixes of a Turtle document.
const PREFIXES: usize = 4096;

/// The ontology IRI and version IRI a file declares.
///
/// Many files may lie next to an ontology, some of them very large, so the
/// RDF syntaxes are read only until the statements about the ontology
/// itself end.
#[derive(Debug, Default)]
pub struct DeclaredIris {
    /// Whether anything, named or not, is said to be an ontology.
    any: bool,
    ontology: Option<Iri<String>>,
    // bounded: the version IRIs one header states, normally one.
    versions: Vec<(Iri<String>, Iri<String>)>,
}

impl DeclaredIris {
    const RDF_TYPE: &str = "http://www.w3.org/1999/02/22-rdf-syntax-ns#type";
    const ONTOLOGY: &str = "http://www.w3.org/2002/07/owl#Ontology";
    const VERSION_IRI: &str = "http://www.w3.org/2002/07/owl#versionIRI";

    /// Read the header of the file at `path`.
    pub async fn read(
        path: &Path,
        source: &DocumentSource,
        loader: &LocalLoader,
    ) -> Result<Self, LoaderError> {
        match source.syntax() {
            DocumentSyntax::Turtle | DocumentSyntax::NTriples => {
                Self::read_turtle(path, source).await
            }
            DocumentSyntax::RdfXml => Self::read_rdf_xml(path, source).await,
            _ => {
                let opened = loader.open(source, NoDeclarations).await?;
                let id = opened.header().id();
                let ontology = id.ontology_iri().cloned();
                let versions = ontology
                    .clone()
                    .zip(id.version_iri().cloned())
                    .into_iter()
                    .collect();
                Ok(Self {
                    any: true,
                    ontology,
                    versions,
                })
            }
        }
    }

    /// Whether the file says it is an ontology at all.
    pub const fn any(&self) -> bool {
        self.any
    }

    /// The IRIs an import may use for the file.
    pub fn iris(&self) -> impl Iterator<Item = &str> {
        let ontology = self.ontology.as_ref();
        let versions = self
            .versions
            .iter()
            .filter(move |(subject, _)| Some(subject) == ontology)
            .map(|(_, version)| version);
        ontology.into_iter().chain(versions).map(|iri| iri.as_str())
    }

    async fn read_turtle(path: &Path, source: &DocumentSource) -> Result<Self, LoaderError> {
        let decode = |error| Self::decode(source, error);
        let base = source.location().iri().clone();
        let limits = ReadLimits {
            token_bytes: TOKEN_BYTES,
            prefixes: PREFIXES,
        };
        let reader = BufReader::new(Self::open(path).await?);
        let mut reader = TurtleReader::new(
            reader,
            Syntax::Turtle,
            RdfVersion::V12,
            base.clone(),
            limits,
        )
        .with_base(base)
        .map_err(|error| decode(error.into()))?;
        let mut declared = Self::default();
        while let Some(item) = reader
            .next_item()
            .await
            .map_err(|error| decode(error.into()))?
        {
            if let DatasetItem::Quad(quad) = item
                && declared.ends_with(&quad.into_parts().0)
            {
                break;
            }
        }
        Ok(declared)
    }

    async fn read_rdf_xml(path: &Path, source: &DocumentSource) -> Result<Self, LoaderError> {
        let file = Self::open(path).await?;
        let size = file
            .metadata()
            .await
            .map_err(|error| Self::io(path, error))?
            .len();
        let size = usize::try_from(size)
            .ok()
            .and_then(NonZeroUsize::new)
            .unwrap_or(NonZeroUsize::MIN);
        let base = source.location().iri().clone();
        let config = Config::new(base.clone(), base, size);
        let mut reader = RdfXmlReader::new(BufReader::new(file), config);
        let mut declared = Self::default();
        while let Some(triple) = reader
            .next_triple()
            .await
            .map_err(|error| Self::decode(source, error.into()))?
        {
            if declared.ends_with(&triple) {
                break;
            }
        }
        Ok(declared)
    }

    /// Take one triple; true once the ontology is known and another named
    /// subject has begun. Blank nodes inside the header do not end it.
    fn ends_with(&mut self, triple: &Triple) -> bool {
        self.any |= triple.predicate().as_str() == Self::RDF_TYPE
            && matches!(triple.object(), Term::Iri(class) if class.as_str() == Self::ONTOLOGY);
        let Subject::Iri(subject) = triple.subject() else {
            return false;
        };
        if let Term::Iri(object) = triple.object() {
            match triple.predicate().as_str() {
                Self::RDF_TYPE if object.as_str() == Self::ONTOLOGY => {
                    self.ontology.get_or_insert_with(|| subject.clone());
                }
                Self::VERSION_IRI => self.versions.push((subject.clone(), object.clone())),
                _ => {}
            }
        }
        self.ontology
            .as_ref()
            .is_some_and(|ontology| ontology != subject)
    }

    async fn open(path: &Path) -> Result<File, LoaderError> {
        File::open(path)
            .await
            .map_err(|error| Self::io(path, error))
    }

    fn io(path: &Path, source: std::io::Error) -> LoaderError {
        LoaderError::Io {
            path: path.to_path_buf(),
            source,
        }
    }

    fn decode(
        source: &DocumentSource,
        error: Box<dyn std::error::Error + Send + Sync>,
    ) -> LoaderError {
        LoaderError::Decode {
            location: Box::new(source.location().clone()),
            source: error,
        }
    }
}
