//! OWL 2 Profiles §§2.2.1, 3.2.1, 4.2.1: excluded datatypes "MUST NOT be
//! used", including in their declarations.

use iri_rfc3987::Iri;
use owl_profile_validator::{Profile, check_datatype_declaration};
use owl_structural_model::{Axiom, AxiomAnnotations, Entity};

fn declare(datatype: &str) -> Axiom<(), u32> {
    Axiom::Declaration {
        entity: Entity::datatype(Iri::parse_owned(datatype.to_owned()).unwrap()),
        annotations: AxiomAnnotations::empty(),
    }
}

fn excluded(profile: Profile, datatype: &str) -> bool {
    check_datatype_declaration(profile, &declare(datatype)).is_some()
}

#[test]
fn excluded_map_datatypes_are_reported_per_profile() {
    let double = "http://www.w3.org/2001/XMLSchema#double";
    let real = "http://www.w3.org/2002/07/owl#real";
    let string = "http://www.w3.org/2001/XMLSchema#string";
    assert!(excluded(Profile::El, double));
    assert!(excluded(Profile::Ql, double));
    assert!(!excluded(Profile::Rl, double));
    assert!(!excluded(Profile::El, real));
    assert!(excluded(Profile::Rl, real));
    for profile in [Profile::El, Profile::Ql, Profile::Rl] {
        assert!(!excluded(profile, string));
        assert!(!excluded(profile, "urn:custom"));
        assert!(!excluded(
            profile,
            "http://www.w3.org/2000/01/rdf-schema#Literal"
        ));
    }
    let axiom = declare(double);
    let violation = check_datatype_declaration(Profile::El, &axiom).unwrap();
    assert_eq!(violation.datatype, double);
}
