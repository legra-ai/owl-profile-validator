//! Declarations of datatype-map members that a profile excludes, OWL 2
//! Profiles §§2.2.1, 3.2.1 and 4.2.1.

use owl_structural_model::{Axiom, BlankNodeId, EntityKind, OwlLiteral};

use crate::{LexicalSpace, Profile, data_range::admits_datatype};

/// A declaration of a predefined datatype that the profile excludes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExcludedDatatypeDeclaration<'a, L = OwlLiteral, B = BlankNodeId> {
    pub profile: Profile,
    pub axiom: &'a Axiom<L, B>,
    pub datatype: &'a str,
}

/// Check that a `Declaration(Datatype(DT))` does not name a datatype of the
/// OWL 2 datatype map that the profile's datatype list excludes, such as
/// `xsd:double` in EL and QL or `owl:real` in RL, which "MUST NOT be used".
/// Datatypes outside the map are ontology-defined; their uses in data ranges
/// are checked by `check_axiom_data_ranges`.
pub async fn check_datatype_declaration<L, B>(
    profile: Profile,
    axiom: &Axiom<L, B>,
) -> Option<ExcludedDatatypeDeclaration<'_, L, B>> {
    let Axiom::Declaration { entity, .. } = axiom else {
        return None;
    };
    let datatype = entity.iri().as_str();
    (entity.kind() == EntityKind::Datatype
        && LexicalSpace::of(datatype).is_some()
        && !admits_datatype(profile, datatype))
    .then_some(ExcludedDatatypeDeclaration {
        profile,
        axiom,
        datatype,
    })
}
