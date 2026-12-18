use std::io::Cursor;

use horned_owl::{
    io::{ParserConfiguration, ofn},
    model::{RcAnnotatedComponent, RcStr},
    ontology::component_mapped::ComponentMappedOntology,
};
use horned_profile::Profile;

pub type HornedOntology = ComponentMappedOntology<RcStr, RcAnnotatedComponent>;

/// horned-profile over horned-owl's parsed ontology.
pub struct Horned;

impl Horned {
    const PROFILES: [Profile; 4] = [Profile::OWL2DL, Profile::EL, Profile::QL, Profile::RL];

    pub fn read(text: &str) -> HornedOntology {
        ofn::reader::read(&mut Cursor::new(text), ParserConfiguration::default())
            .expect("horned-owl reads the corpus")
            .0
    }

    /// Check every profile and return how many the ontology conforms to.
    pub fn check(ontology: &HornedOntology) -> usize {
        Self::PROFILES
            .into_iter()
            .filter(|profile| horned_profile::check(ontology, *profile).is_conformant())
            .count()
    }
}
