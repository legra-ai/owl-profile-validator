//! The loader of a run: local files, with stand-ins for missing imports.

use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::{Mutex, MutexGuard, PoisonError},
};

use owl_ontology_pool::{FileLocation, LoaderError, LocalLoader};
use owl_structural_model::{
    ByteDigest, DeclarationContext, DeclarationFacts, DigestAlgorithm, DocumentLocation,
    DocumentSource, DocumentSummary, DocumentSyntax, ImportIri, OntologyFormat, OntologyHeader,
    OntologyId, OntologyLoader, OpenedDocument, SourceFingerprint,
};
use tokio::sync::OnceCell;

use super::{
    ImportError, MissingImport, WhyMissing,
    catalogs::Catalogs,
    index::{DeclaredIndex, SearchPath},
    items::ImportItems,
};
use crate::{
    formats::Formats,
    input::{InputFile, RecognizedSyntax, StandardInput},
    place::FileName,
};

/// Finds imports in catalogs, next to the inputs and in the search
/// directories, and never on the network.
///
/// A missing import does not end the run. The loader answers it with an
/// empty stand-in and remembers it, so that one run names every missing
/// import and still reports the violations that do not depend on them.
#[derive(Debug)]
pub struct ImportLoader {
    local: LocalLoader<Formats>,
    formats: Formats,
    catalogs: Catalogs,
    path: SearchPath,
    index: OnceCell<DeclaredIndex>,
    notes: Mutex<Notes>,
}

/// What was learned while resolving.
#[derive(Debug, Default)]
struct Notes {
    // bounded: one entry per import statement of the closure.
    importers: HashMap<ImportIri, FileName>,
    // bounded: one entry per missing import.
    missing: Vec<MissingImport>,
}

impl ImportLoader {
    /// A loader that decodes with `formats`.
    pub async fn try_new(
        formats: Formats,
        inputs: &[InputFile],
        catalogs: &[PathBuf],
        searches: Vec<PathBuf>,
    ) -> Result<Self, LoaderError> {
        Ok(Self {
            local: LocalLoader::reading(formats.clone()).build(),
            formats,
            catalogs: Catalogs::load(catalogs, inputs).await?,
            path: SearchPath::new(inputs.to_vec(), searches),
            index: OnceCell::new(),
            notes: Mutex::default(),
        })
    }

    /// The imports no file was found for.
    pub fn missing(&self) -> Vec<MissingImport> {
        self.notes().missing.clone()
    }

    /// Files searched for imports whose header could not be read.
    pub fn unreadable(&self) -> &[PathBuf] {
        self.index.get().map_or(&[], DeclaredIndex::unreadable)
    }

    /// Whether `source` stands in for a missing import.
    pub fn is_stand_in(source: &DocumentSource) -> bool {
        // No file has this syntax: it means "a graph held in a store".
        source.syntax() == DocumentSyntax::StoredGraph
    }

    /// Standard input, when `source` is it.
    fn standard_input(&self, source: &DocumentSource) -> Option<&StandardInput> {
        let path = FileName::path_at(source.location())?;
        self.path.input_at(&path)?.standard_input.as_ref()
    }

    /// Never held across an await.
    fn notes(&self) -> MutexGuard<'_, Notes> {
        self.notes.lock().unwrap_or_else(PoisonError::into_inner)
    }

    async fn find(
        &self,
        import: &ImportIri,
    ) -> Result<Result<DocumentSource, WhyMissing>, LoaderError> {
        if let Some(path) = FileName::path_at(&DocumentLocation::new(import.iri().clone())) {
            return self.at(&path, WhyMissing::NotFound).await;
        }
        if let Some(path) = self.catalogs.resolve(import) {
            let gone = WhyMissing::CatalogTarget(path.to_path_buf());
            return self.at(path, gone).await;
        }
        let index = self
            .index
            .get_or_try_init(|| DeclaredIndex::build(&self.path, &self.formats))
            .await?;
        Ok(index.find(import, &self.path))
    }

    /// The document at `path`, or `otherwise` when there is no such file.
    async fn at(
        &self,
        path: &Path,
        otherwise: WhyMissing,
    ) -> Result<Result<DocumentSource, WhyMissing>, LoaderError> {
        if let Some(input) = self.path.input_at(path) {
            return Ok(Ok(input.source.clone()));
        }
        if !tokio::fs::try_exists(path).await.unwrap_or(false) {
            return Ok(Err(otherwise));
        }
        let syntax = RecognizedSyntax::of(path).await?;
        let location = FileLocation::try_from_path(path)?.location()?;
        Ok(Ok(DocumentSource::new(location, syntax)))
    }

    /// Remember `import` as missing and stand in for it.
    fn stand_in(&self, import: &ImportIri, why: WhyMissing) -> DocumentSource {
        let mut notes = self.notes();
        let importer = notes.importers.get(import).cloned();
        notes.missing.push(MissingImport {
            import: import.clone(),
            importer,
            why,
        });
        DocumentSource::new(
            DocumentLocation::new(import.iri().clone()),
            DocumentSyntax::StoredGraph,
        )
    }

    fn header_of(source: &DocumentSource) -> OntologyHeader {
        let id = OntologyId::named(source.location().iri().clone());
        OntologyHeader::new(id, Vec::new())
    }

    /// A content identity of its own for each stand-in: its number, in a
    /// digest algorithm no real document uses here.
    fn stand_in_fingerprint(&self, source: &DocumentSource) -> SourceFingerprint {
        let number = self
            .notes()
            .missing
            .iter()
            .position(|missing| missing.import.iri() == source.location().iri())
            .unwrap_or(usize::MAX);
        let mut bytes = [0; 32];
        bytes[..size_of::<usize>()].copy_from_slice(&number.to_le_bytes());
        ByteDigest::new(DigestAlgorithm::Sha256, bytes).into()
    }
}

impl OntologyLoader for ImportLoader {
    type Error = ImportError;
    type Fingerprint = SourceFingerprint;
    type Declarations = DeclarationFacts;
    type Items<D: DeclarationContext + 'static> = ImportItems<
        <LocalLoader<Formats> as OntologyLoader>::Items<D>,
        <Formats as OntologyFormat>::Items<StandardInput, D>,
    >;

    async fn locate(&self, import: &ImportIri) -> Result<Option<DocumentSource>, ImportError> {
        Ok(Some(match self.find(import).await? {
            Ok(source) => source,
            Err(why) => self.stand_in(import, why),
        }))
    }

    async fn fingerprint(&self, source: &DocumentSource) -> Result<SourceFingerprint, ImportError> {
        if Self::is_stand_in(source) {
            return Ok(self.stand_in_fingerprint(source));
        }
        if let Some(input) = self.standard_input(source) {
            return Ok(ByteDigest::new(DigestAlgorithm::Blake3, input.digest()).into());
        }
        Ok(self.local.fingerprint(source).await?)
    }

    async fn summarize(
        &self,
        source: &DocumentSource,
    ) -> Result<DocumentSummary<DeclarationFacts>, ImportError> {
        if Self::is_stand_in(source) {
            let facts = DeclarationFacts::new();
            return Ok(DocumentSummary::new(Self::header_of(source), facts));
        }
        let summary = match self.standard_input(source) {
            Some(input) => Box::pin(self.formats.summarize(input.for_format(source)))
                .await
                .map_err(|error| ImportError::standard_input(source.location(), error))?,
            None => self.local.summarize(source).await?,
        };
        let file = FileName::at(source.location());
        let mut notes = self.notes();
        for import in summary.header().imports() {
            notes
                .importers
                .entry(import.clone())
                .or_insert_with(|| file.clone());
        }
        drop(notes);
        Ok(summary)
    }

    async fn open<D: DeclarationContext + 'static>(
        &self,
        source: &DocumentSource,
        declarations: D,
    ) -> Result<OpenedDocument<Self::Items<D>>, ImportError> {
        if Self::is_stand_in(source) {
            let header = Self::header_of(source);
            return Ok(OpenedDocument::new(header, ImportItems::None));
        }
        if let Some(input) = self.standard_input(source) {
            let input = input.for_format(source);
            let location = source.location();
            let opened = Box::pin(self.formats.open(input, declarations)).await;
            let opened = opened.map_err(|error| ImportError::standard_input(location, error))?;
            return Ok(opened
                .map_items(|items| ImportItems::StandardInput(items, Box::new(location.clone()))));
        }
        let opened = self.local.open(source, declarations).await?;
        Ok(opened.map_items(ImportItems::File))
    }
}
