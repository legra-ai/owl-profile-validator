//! The OASIS XML catalog that maps FIBO ontology IRIs to local files.

use std::{
    collections::HashMap,
    path::{Path, PathBuf},
};

use quick_xml::{Reader, XmlVersion, events::Event};

/// Ontology IRI to document path, as listed by `catalog-v001.xml`.
#[derive(Debug, Default)]
pub struct Catalog {
    // bounded: one entry per ontology document of the release.
    entries: HashMap<String, PathBuf>,
}

impl Catalog {
    /// Read the `<uri name=".." uri=".."/>` entries of a catalog file.
    ///
    /// # Errors
    ///
    /// Returns a description of the I/O or XML failure.
    pub fn load(path: &Path) -> Result<Self, String> {
        let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
        let base = path.parent().unwrap_or(Path::new("."));
        let mut reader = Reader::from_str(&text);
        let mut catalog = Self::default();
        loop {
            match reader.read_event() {
                Ok(Event::Empty(element) | Event::Start(element))
                    if element.local_name().as_ref() == "uri" =>
                {
                    let mut name = None;
                    let mut location = None;
                    for attribute in element.attributes().flatten() {
                        let value = attribute
                            .normalized_value(XmlVersion::Implicit1_0)
                            .map_err(|e| format!("{}: {e}", path.display()))?
                            .into_owned();
                        match attribute.key.as_ref() {
                            "name" => name = Some(value),
                            "uri" => location = Some(value),
                            _ => {}
                        }
                    }
                    if let (Some(name), Some(location)) = (name, location) {
                        catalog.entries.insert(name, base.join(location));
                    }
                }
                Ok(Event::Eof) => return Ok(catalog),
                Ok(_) => {}
                Err(error) => return Err(format!("{}: {error}", path.display())),
            }
        }
    }

    /// The local document for an ontology IRI.
    #[must_use]
    pub fn resolve(&self, iri: &str) -> Option<&Path> {
        self.entries.get(iri).map(PathBuf::as_path)
    }

    /// The number of catalog entries.
    #[must_use]
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// True when the catalog lists nothing.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}
