//! The XML catalogs of a run.

use std::{
    collections::BTreeSet,
    path::{Path, PathBuf},
};

use owl_ontology_pool::{LoaderError, XmlCatalog};
use owl_structural_model::ImportIri;

use crate::input::InputFile;

/// The catalogs named with `--catalog`, then those lying with the inputs.
#[derive(Debug, Default)]
pub struct Catalogs {
    // bounded: one entry per catalog named or found.
    catalogs: Vec<XmlCatalog>,
}

impl Catalogs {
    /// The name Protégé gives the catalog it writes next to an ontology.
    const FILE_NAME: &str = "catalog-v001.xml";

    /// Load the `named` catalogs and the nearest one of each input.
    pub async fn load(named: &[PathBuf], inputs: &[InputFile]) -> Result<Self, LoaderError> {
        // bounded: the directories holding inputs.
        let directories: BTreeSet<_> = inputs
            .iter()
            .filter_map(|input| input.path.parent())
            .collect();
        // bounded: one path per catalog.
        let mut paths = named.to_vec();
        for directory in directories {
            if let Some(found) = Self::nearest(directory).await
                && !paths.contains(&found)
            {
                paths.push(found);
            }
        }
        let mut catalogs = Vec::with_capacity(paths.len());
        for path in paths {
            catalogs.push(XmlCatalog::load(&path).await?);
        }
        Ok(Self { catalogs })
    }

    /// The file the first catalog that knows `import` maps it to.
    pub fn resolve(&self, import: &ImportIri) -> Option<&Path> {
        self.catalogs
            .iter()
            .find_map(|catalog| catalog.resolve(import))
    }

    /// The catalog in `directory`. Inside a Git repository the parent
    /// directories up to the repository's top count too, because a project
    /// keeps one catalog for all its ontologies.
    async fn nearest(directory: &Path) -> Option<PathBuf> {
        let exists = async |path: PathBuf| tokio::fs::try_exists(&path).await.unwrap_or(false);
        let own = directory.join(Self::FILE_NAME);
        if exists(own.clone()).await {
            return Some(own);
        }
        let mut found = None;
        for ancestor in directory.ancestors() {
            let catalog = ancestor.join(Self::FILE_NAME);
            if found.is_none() && exists(catalog.clone()).await {
                found = Some(catalog);
            }
            if exists(ancestor.join(".git")).await {
                return found;
            }
        }
        None
    }
}
