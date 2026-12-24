use std::io::Cursor;

use horned_owl::{
    io::{ParserConfiguration, ofn},
    model::{RcAnnotatedComponent, RcStr},
    ontology::component_mapped::ComponentMappedOntology,
};
use horned_profile::Profile;

use crate::subjects::Verdict;

pub type HornedOntology = ComponentMappedOntology<RcStr, RcAnnotatedComponent>;

/// horned-profile over horned-owl's parsed ontology.
pub struct Horned;

impl Horned {
    pub fn read(text: &str) -> HornedOntology {
        ofn::reader::read(&mut Cursor::new(text), ParserConfiguration::default())
            .expect("horned-owl reads the corpus")
            .0
    }

    /// Check each profile in turn, as the library's interface requires.
    pub fn check(ontology: &HornedOntology, profiles: &[Profile]) -> Verdict {
        profiles
            .iter()
            .map(|profile| horned_profile::check(ontology, *profile).is_conformant())
            .collect()
    }
}
