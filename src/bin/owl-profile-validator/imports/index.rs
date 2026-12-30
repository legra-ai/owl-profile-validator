//! Which local file declares which ontology IRI.

use std::{
    collections::{BTreeSet, HashMap},
    path::{Path, PathBuf},
};

use owl_ontology_pool::{FileLocation, LoaderError};
use owl_structural_model::{DocumentSource, ImportIri};

use super::{declared::DeclaredIris, missing::WhyMissing};
use crate::{
    formats::Formats,
    input::{Depth, InputFile, OntologyFiles, RecognizedSyntax, SyntaxError},
};

/// Where to look for imported ontologies.
#[derive(Debug)]
pub struct SearchPath {
    // bounded: one entry per input file.
    inputs: Vec<InputFile>,
    // bounded: the `--search` options.
    directories: Vec<PathBuf>,
}

impl SearchPath {
    pub fn new(inputs: Vec<InputFile>, directories: Vec<PathBuf>) -> Self {
        Self {
            inputs,
            directories,
        }
    }

    /// The input file at `path`.
    pub fn input_at(&self, path: &Path) -> Option<&InputFile> {
        self.inputs.iter().find(|input| input.path == path)
    }

    /// The input files, the files next to them, and everything under the
    /// search directories.
    async fn files(&self) -> Result<BTreeSet<PathBuf>, LoaderError> {
        let io = |(path, source)| LoaderError::Io { path, source };
        // bounded: one path per ontology file searched.
        let mut files: BTreeSet<_> = self.inputs.iter().map(|input| input.path.clone()).collect();
        let siblings: BTreeSet<_> = self
            .inputs
            .iter()
            .filter_map(|input| input.path.parent())
            .collect();
        for directory in siblings {
            files.extend(
                OntologyFiles::under(directory, Depth::Itself)
                    .await
                    .map_err(io)?,
            );
        }
        for directory in &self.directories {
            let directory =
                std::path::absolute(directory).map_err(|error| io((directory.clone(), error)))?;
            files.extend(
                OntologyFiles::under(&directory, Depth::Everything)
                    .await
                    .map_err(io)?,
            );
        }
        Ok(files)
    }
}

/// The name of the ontology in a file could not be read. The report names the
/// file only.
struct Unreadable;

/// The files of a [`SearchPath`] by the IRIs they declare. Built the first
/// time a catalog does not answer.
#[derive(Debug, Default)]
pub struct DeclaredIndex {
    // bounded: one or two keys per ontology file searched.
    files: HashMap<String, Vec<(PathBuf, DocumentSource)>>,
    // bounded: one entry per file searched that has no readable header.
    unreadable: Vec<PathBuf>,
}

impl DeclaredIndex {
    /// Read the header of every file on `path`. A file that cannot be read
    /// declares nothing: it is no part of the closure unless imported.
    pub async fn build(path: &SearchPath, formats: &Formats) -> Result<Self, LoaderError> {
        let mut index = Self::default();
        for file in path.files().await? {
            match index.add(&file, path, formats).await {
                Ok(()) => {}
                Err(Unreadable) => index.unreadable.push(file),
            }
        }
        Ok(index)
    }

    async fn add(
        &mut self,
        file: &Path,
        path: &SearchPath,
        formats: &Formats,
    ) -> Result<(), Unreadable> {
        let input = path.input_at(file);
        let source = match input {
            Some(input) => input.source.clone(),
            None => match RecognizedSyntax::of(file).await {
                Ok(syntax) => {
                    let location = FileLocation::try_from_path(file)
                        .and_then(|file| file.location())
                        .map_err(|_| Unreadable)?;
                    DocumentSource::new(location, syntax)
                }
                // Not an ontology at all, such as an XML catalog.
                Err(SyntaxError::Unknown(_)) => return Ok(()),
                Err(SyntaxError::Io(..)) => return Err(Unreadable),
            },
        };
        let declared = match input.and_then(|input| input.standard_input.as_ref()) {
            Some(input) => DeclaredIris::of_standard_input(input, &source, formats).await,
            None => DeclaredIris::read(file, &source, formats).await,
        };
        let declared = declared.map_err(|_| Unreadable)?;
        for iri in declared.iris() {
            self.files
                .entry(iri.as_str().to_owned())
                .or_default()
                .push((file.to_path_buf(), source.clone()));
        }
        Ok(())
    }

    /// The one file declaring `import`. When several do, one that was named
    /// on the command line wins; otherwise the choice is the user's.
    pub fn find(
        &self,
        import: &ImportIri,
        path: &SearchPath,
    ) -> Result<DocumentSource, WhyMissing> {
        let found = self
            .files
            .get(import.iri().as_str())
            .map_or(&[][..], Vec::as_slice);
        let mut named = found
            .iter()
            .filter(|(file, _)| path.input_at(file).is_some());
        match (found, named.next(), named.next()) {
            ([], ..) => Err(WhyMissing::NotFound),
            ([(_, only)], ..) | (_, Some((_, only)), None) => Ok(only.clone()),
            _ => Err(WhyMissing::Ambiguous(
                found.iter().map(|(file, _)| file.clone()).collect(),
            )),
        }
    }

    /// Files searched whose header could not be read.
    pub fn unreadable(&self) -> &[PathBuf] {
        &self.unreadable
    }
}
