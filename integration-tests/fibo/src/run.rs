//! One measured run of the validator over a FIBO imports closure.

use std::{
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

use owl_profile_validator::CheckBudget;

use crate::{
    catalog::Catalog,
    closure::ImportsClosure,
    decode::DecodeReport,
    membership::{GENEROUS_BUDGET, TargetReport, TargetScans},
    quickstart::{MergedFile, Quickstart},
    rss::PeakRss,
    source::FiboRelease,
};

/// Where the documents of a run come from.
#[derive(Debug, Clone)]
pub enum Source {
    /// The FIBO repository: a closure of RDF/XML documents resolved through
    /// its catalog.
    Repository {
        release: FiboRelease,
        /// A ready FIBO tree (`FIBO_DIR`), or `None` to download it.
        tree: Option<PathBuf>,
        /// The root document, relative to the tree.
        root: PathBuf,
    },
    /// One published Turtle file holding FIBO merged with its imports.
    Quickstart {
        quickstart: Quickstart,
        /// A ready file (`FIBO_QUICKSTART_FILE`), or `None` to download it.
        file: Option<PathBuf>,
    },
}

/// What a run reads, where downloads are cached and the checks' work budget.
#[derive(Debug, Clone)]
pub struct RunConfig {
    pub source: Source,
    pub cache: PathBuf,
    pub budget: CheckBudget,
}

impl RunConfig {
    /// The pinned release rooted at `AboutFIBOProd.rdf`, with `FIBO_DIR`
    /// and `FIBO_ROOT` overrides.
    #[must_use]
    pub fn from_env(cache: &Path) -> Self {
        Self {
            source: Source::Repository {
                release: FiboRelease::PINNED,
                tree: std::env::var_os("FIBO_DIR").map(PathBuf::from),
                root: std::env::var_os("FIBO_ROOT")
                    .map_or_else(|| PathBuf::from("AboutFIBOProd.rdf"), PathBuf::from),
            },
            cache: cache.to_path_buf(),
            budget: GENEROUS_BUDGET,
        }
    }

    /// The production Quickstart file, with a `FIBO_QUICKSTART_FILE`
    /// override.
    #[must_use]
    pub fn quickstart_from_env(cache: &Path) -> Self {
        Self {
            source: Source::Quickstart {
                quickstart: Quickstart::PROD,
                file: std::env::var_os("FIBO_QUICKSTART_FILE").map(PathBuf::from),
            },
            cache: cache.to_path_buf(),
            budget: GENEROUS_BUDGET,
        }
    }
}

/// The acquired documents of a run.
struct Acquired {
    tree: PathBuf,
    root: PathBuf,
    catalog: Catalog,
    merged: Option<MergedFile>,
}

impl Source {
    async fn acquire(self, cache: &Path) -> Result<Acquired, String> {
        tokio::fs::create_dir_all(cache)
            .await
            .map_err(|e| format!("{}: {e}", cache.display()))?;
        match self {
            Self::Repository {
                release,
                tree,
                root,
            } => {
                let tree = match tree {
                    Some(tree) => tree,
                    None => release.checkout(cache).map_err(|e| e.to_string())?,
                };
                let catalog = Catalog::load(&tree.join("catalog-v001.xml"))?;
                Ok(Acquired {
                    tree,
                    root,
                    catalog,
                    merged: None,
                })
            }
            Self::Quickstart { quickstart, file } => {
                let merged = match file {
                    Some(file) => MergedFile::describe(file, None).await,
                    None => quickstart.fetch(cache).await,
                }
                .map_err(|e| e.to_string())?;
                Acquired::merged(merged)
            }
        }
    }
}

impl Acquired {
    /// A merged file is its own closure: nothing to resolve, so no catalog.
    fn merged(merged: MergedFile) -> Result<Self, String> {
        let tree = merged
            .path
            .parent()
            .ok_or_else(|| format!("{}: no parent directory", merged.path.display()))?
            .to_path_buf();
        let root = merged
            .path
            .file_name()
            .map(PathBuf::from)
            .ok_or_else(|| format!("{}: no file name", merged.path.display()))?;
        Ok(Self {
            tree,
            root,
            catalog: Catalog::default(),
            merged: Some(merged),
        })
    }
}

/// Peak RSS after each phase.
#[derive(Debug, Clone, Copy)]
pub struct Phases {
    pub after_discovery: PeakRss,
    pub after_checks: PeakRss,
}

/// Everything one run measured.
#[derive(Debug)]
pub struct FiboRun {
    pub tree: PathBuf,
    pub root: PathBuf,
    /// The merged file the run read, when the source is not the repository.
    pub merged: Option<MergedFile>,
    pub catalog_entries: usize,
    pub closure: ImportsClosure,
    pub decode: DecodeReport,
    /// One report per target, in `Target::ALL` order.
    pub targets: Vec<TargetReport>,
    pub peaks: Phases,
    pub total: Duration,
}

impl FiboRun {
    /// Acquire the documents, discover the closure, then stream its items once
    /// through the validator's scan of every target.
    ///
    /// # Errors
    ///
    /// Returns a description of an acquisition or catalog failure, or of a
    /// closure the scans refuse.
    pub async fn execute(config: RunConfig) -> Result<Self, String> {
        let start = Instant::now();
        let Acquired {
            tree,
            root: relative_root,
            catalog,
            merged,
        } = config.source.acquire(&config.cache).await?;
        let root = tree.join(&relative_root);
        let closure = ImportsClosure::discover(&root, &catalog).await;
        let after_discovery = PeakRss::now().map_err(|e| e.to_string())?;
        let mut scans = TargetScans::new(config.budget);
        let decode = DecodeReport::decode(&closure, &mut scans)
            .await
            .map_err(|error| format!("the closure is not scannable: {error}"))?;
        let targets = scans.finish().await;
        let after_checks = PeakRss::now().map_err(|e| e.to_string())?;
        Ok(Self {
            tree,
            root: relative_root,
            merged,
            catalog_entries: catalog.len(),
            closure,
            decode,
            targets,
            peaks: Phases {
                after_discovery,
                after_checks,
            },
            total: start.elapsed(),
        })
    }
}
