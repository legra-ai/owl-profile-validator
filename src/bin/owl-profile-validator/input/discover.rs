//! From command-line paths to ontology documents.

use std::path::{Path, PathBuf};

use owl_ontology_pool::{FileLocation, LoaderError};
use owl_structural_model::{DocumentSource, DocumentSyntax, RegistryError};

use super::{Depth, OntologyFiles, RecognizedSyntax, StandardInput, SyntaxError};
use crate::{args::InputPath, failure::Failure};

/// One ontology document to check.
#[derive(Debug, Clone)]
pub struct InputFile {
    /// Its absolute path.
    pub path: PathBuf,
    /// Its location and syntax.
    pub source: DocumentSource,
    /// Its bytes, when it is no file.
    pub standard_input: Option<StandardInput>,
}

/// Every ontology document to check.
#[derive(Debug, Default)]
pub struct Inputs {
    // bounded: one entry per ontology file named or found.
    files: Vec<InputFile>,
    // bounded: one entry per file passed over in a named directory.
    skipped: Vec<PathBuf>,
}

impl Inputs {
    /// Find the documents `paths` name. Standard input was copied before.
    pub async fn discover(
        paths: &[InputPath],
        standard_input: Option<&StandardInput>,
    ) -> Result<Self, Failure> {
        let mut inputs = Self::default();
        for path in paths {
            match path {
                InputPath::StandardInput => {
                    if let Some(input) = standard_input {
                        let syntax = RecognizedSyntax::of_head(input.path(), input.head());
                        inputs.add(input.path(), syntax, Some(input))?;
                    }
                }
                InputPath::Path(path) => inputs.add_path(path).await?,
            }
        }
        Ok(inputs)
    }

    /// The documents, in the order given.
    pub fn files(&self) -> &[InputFile] {
        &self.files
    }

    /// Files of named directories that turned out not to be ontologies this
    /// tool reads.
    pub fn skipped(&self) -> &[PathBuf] {
        &self.skipped
    }

    async fn add_path(&mut self, path: &Path) -> Result<(), Failure> {
        let file = |source| Failure::File {
            path: path.to_path_buf(),
            source,
        };
        let path = std::path::absolute(path).map_err(file)?;
        if tokio::fs::metadata(&path).await.map_err(file)?.is_dir() {
            self.add_directory(&path).await
        } else {
            self.add_file(&path).await
        }
    }

    async fn add_file(&mut self, path: &Path) -> Result<(), Failure> {
        self.add(path, RecognizedSyntax::of(path).await, None)
    }

    fn add(
        &mut self,
        path: &Path,
        syntax: Result<DocumentSyntax, SyntaxError>,
        standard_input: Option<&StandardInput>,
    ) -> Result<(), Failure> {
        match syntax {
            Ok(syntax) => {
                let source = FileLocation::try_from_path(path)
                    .and_then(|file| file.location())
                    .map(|location| DocumentSource::new(location, syntax))
                    .map_err(|error| Failure::Closure(RegistryError::Source(error.into())))?;
                if !self.files.iter().any(|file| file.path == path) {
                    self.files.push(InputFile {
                        path: path.to_path_buf(),
                        source,
                        standard_input: standard_input.cloned(),
                    });
                }
                Ok(())
            }
            Err(SyntaxError::Unknown(unknown)) => Err(Failure::Syntax(unknown)),
            Err(error @ SyntaxError::Io(..)) => Err(Failure::Closure(RegistryError::Source(
                LoaderError::from(error).into(),
            ))),
        }
    }

    /// Add a directory's ontology files. An `.xml` or `.rdf` file that holds
    /// something else, such as an XML catalog, is passed over.
    async fn add_directory(&mut self, directory: &Path) -> Result<(), Failure> {
        let found = OntologyFiles::under(directory, Depth::Everything)
            .await
            .map_err(|(path, source)| Failure::File { path, source })?;
        let before = self.files.len();
        for path in found {
            match self.add_file(&path).await {
                Ok(()) => {}
                Err(Failure::Syntax(_)) => {
                    if !Self::is_catalog(&path) {
                        self.skipped.push(path);
                    }
                }
                Err(failure) => return Err(failure),
            }
        }
        if self.files.len() == before {
            return Err(Failure::EmptyDirectory(directory.to_path_buf()));
        }
        Ok(())
    }

    fn is_catalog(path: &Path) -> bool {
        path.file_name()
            .and_then(|name| name.to_str())
            .is_some_and(|name| name.starts_with("catalog"))
    }
}
