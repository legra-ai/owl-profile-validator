//! One measured run of the validator over a FIBO imports closure.

use std::{
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

use crate::{
    catalog::Catalog, closure::ImportsClosure, decode::DecodeReport, probe::ProbeReport,
    probe_set::ProbeSet, rss::PeakRss, source::FiboRelease, suite,
};

/// Where the FIBO tree comes from and which document roots the closure.
#[derive(Debug, Clone)]
pub struct RunConfig {
    pub release: FiboRelease,
    /// A ready FIBO tree (`FIBO_DIR`), or `None` to download into `cache`.
    pub tree: Option<PathBuf>,
    pub cache: PathBuf,
    /// The root document, relative to the tree.
    pub root: PathBuf,
    pub budget: usize,
}

impl RunConfig {
    /// The pinned release rooted at `AboutFIBOProd.rdf`, with `FIBO_DIR`
    /// and `FIBO_ROOT` overrides.
    #[must_use]
    pub fn from_env(cache: &Path) -> Self {
        Self {
            release: FiboRelease::PINNED,
            tree: std::env::var_os("FIBO_DIR").map(PathBuf::from),
            cache: cache.to_path_buf(),
            root: std::env::var_os("FIBO_ROOT")
                .map_or_else(|| PathBuf::from("AboutFIBOProd.rdf"), PathBuf::from),
            budget: suite::GENEROUS_BUDGET,
        }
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
    pub catalog_entries: usize,
    pub closure: ImportsClosure,
    pub decode: DecodeReport,
    pub probes: Vec<ProbeReport>,
    pub peaks: Phases,
    pub total: Duration,
}

impl FiboRun {
    /// Acquire the tree, discover the closure, then stream its axioms once
    /// through every check.
    ///
    /// # Errors
    ///
    /// Returns a description of an acquisition or catalog failure.
    pub async fn execute(config: RunConfig) -> Result<Self, String> {
        let start = Instant::now();
        let tree = match config.tree {
            Some(tree) => tree,
            None => {
                std::fs::create_dir_all(&config.cache)
                    .map_err(|e| format!("{}: {e}", config.cache.display()))?;
                config
                    .release
                    .checkout(&config.cache)
                    .map_err(|e| e.to_string())?
            }
        };
        let catalog = Catalog::load(&tree.join("catalog-v001.xml"))?;
        let root = tree.join(&config.root);
        let closure = ImportsClosure::discover(&root, &catalog).await;
        let after_discovery = PeakRss::now().map_err(|e| e.to_string())?;
        let mut probes = ProbeSet::new(suite::probes(config.budget));
        let decode = DecodeReport::decode(&closure, &mut |item| probes.observe(&item)).await;
        let probes = probes.finish();
        let after_checks = PeakRss::now().map_err(|e| e.to_string())?;
        Ok(Self {
            tree,
            root: config.root,
            catalog_entries: catalog.len(),
            closure,
            decode,
            probes,
            peaks: Phases {
                after_discovery,
                after_checks,
            },
            total: start.elapsed(),
        })
    }
}
