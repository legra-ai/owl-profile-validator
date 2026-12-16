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

async fn excluded(profile: Profile, datatype: &str) -> bool {
    check_datatype_declaration(profile, &declare(datatype))
        .await
        .is_some()
}

#[tokio::test]
async fn excluded_map_datatypes_are_reported_per_profile() {
    let double = "http://www.w3.org/2001/XMLSchema#double";
    let real = "http://www.w3.org/2002/07/owl#real";
    let string = "http://www.w3.org/2001/XMLSchema#string";
    assert!(excluded(Profile::El, double).await);
    assert!(excluded(Profile::Ql, double).await);
    assert!(!excluded(Profile::Rl, double).await);
    assert!(!excluded(Profile::El, real).await);
    assert!(excluded(Profile::Rl, real).await);
    for profile in [Profile::El, Profile::Ql, Profile::Rl] {
        assert!(!excluded(profile, string).await);
        assert!(!excluded(profile, "urn:custom").await);
        assert!(!excluded(profile, "http://www.w3.org/2000/01/rdf-schema#Literal").await);
    }
    let axiom = declare(double);
    let violation = check_datatype_declaration(Profile::El, &axiom)
        .await
        .unwrap();
    assert_eq!(violation.datatype, double);
}
