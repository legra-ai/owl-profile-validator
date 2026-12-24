//! One violation, ready to be written.

use owl_profile_validator::{Site, TargetSet, Violation};

use super::{quote::Quote, reason::Reason, rule::Rule};
use crate::{place::FileName, scan::Handle};

/// Which part of an ontology a violation is in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Part {
    Header,
    OntologyAnnotation,
    Axiom,
}

/// One violation, ready to be written.
#[derive(Debug, Clone)]
pub struct Finding {
    pub rule: Rule,
    pub reason: Reason,
    pub targets: TargetSet,
    pub part: Part,
    pub quote: Quote,
    pub file: FileName,
    /// The ontology's IRI; none when it has no name.
    pub ontology: Option<String>,
    /// False when an imported ontology that is missing, or a statement that
    /// could not be read, may put it right.
    pub certain: bool,
}

impl Finding {
    pub fn new(violation: &Violation<'_>, certain: bool, document: Option<&Handle>) -> Self {
        Self {
            rule: Rule::of(violation),
            reason: Reason::of(&violation.evidence),
            targets: violation.targets,
            part: match violation.site {
                Site::Ontology(_) => Part::Header,
                Site::OntologyAnnotation { .. } => Part::OntologyAnnotation,
                Site::Axiom { .. } => Part::Axiom,
            },
            quote: Quote::None,
            file: document.map_or_else(FileName::standard_input, |handle| {
                FileName::at(handle.source().location())
            }),
            ontology: document
                .and_then(|handle| handle.id().ontology_iri())
                .map(|iri| iri.as_str().to_owned()),
            certain,
        }
    }
}
