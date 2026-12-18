use iri_rfc3987::Iri;
use owl_profile_validator::{DataRangeCondition, Profile, check_data_range};
use owl_structural_model::{DataRange, DataRangeKind, OwlLiteral};

fn datatype(iri: &str) -> DataRange {
    DataRange::datatype(Iri::parse_owned(iri.to_owned()).unwrap())
}

#[tokio::test]
async fn profile_specific_datatypes_are_checked_at_the_exact_operand() {
    let integer = datatype("http://www.w3.org/2001/XMLSchema#integer");
    let rational = datatype("http://www.w3.org/2002/07/owl#rational");
    let boolean = datatype("http://www.w3.org/2001/XMLSchema#boolean");
    let intersection =
        DataRange::data_intersection_of(vec![integer.clone(), rational.clone()]).unwrap();

    for profile in [Profile::El, Profile::Ql, Profile::Rl] {
        assert!(check_data_range(profile, &integer).await.is_none());
        assert!(
            check_data_range(profile, &datatype("urn:custom"))
                .await
                .is_some()
        );
    }
    assert!(check_data_range(Profile::El, &intersection).await.is_none());
    assert!(check_data_range(Profile::Ql, &intersection).await.is_none());
    let violation = check_data_range(Profile::Rl, &intersection).await.unwrap();
    assert_eq!(violation.range, &rational);
    assert_eq!(violation.condition, DataRangeCondition::UnsupportedDatatype);
    assert!(check_data_range(Profile::Rl, &boolean).await.is_none());
    assert!(check_data_range(Profile::El, &boolean).await.is_some());
    assert!(check_data_range(Profile::Ql, &boolean).await.is_some());
}

#[tokio::test]
async fn grammar_rejects_complement_and_checks_enumeration_arity() {
    let literal = OwlLiteral::string("value");
    let one = DataRange::data_one_of(vec![literal.clone()]).unwrap();
    let two = DataRange::data_one_of(vec![literal.clone(), literal]).unwrap();
    assert!(check_data_range(Profile::El, &one).await.is_none());
    assert_eq!(
        check_data_range(Profile::El, &two).await.unwrap().condition,
        DataRangeCondition::EnumerationArity { actual: 2 },
    );
    for profile in [Profile::Ql, Profile::Rl] {
        assert_eq!(
            check_data_range(profile, &one).await.unwrap().condition,
            DataRangeCondition::DisallowedKind(DataRangeKind::DataOneOf),
        );
    }
    let complement = DataRange::data_complement_of(one);
    for profile in [Profile::El, Profile::Ql, Profile::Rl] {
        assert_eq!(
            check_data_range(profile, &complement)
                .await
                .unwrap()
                .condition,
            DataRangeCondition::DisallowedKind(DataRangeKind::DataComplementOf),
        );
    }
}

#[tokio::test]
async fn no_profile_admits_a_datatype_of_arity_two_or_more() {
    let arity = owl_structural_model::DataArity::try_new(2).unwrap();
    let integer = Iri::parse_owned("http://www.w3.org/2001/XMLSchema#integer".to_owned()).unwrap();
    let pair: DataRange = DataRange::nary_datatype(integer, arity).unwrap();
    for profile in [Profile::El, Profile::Ql, Profile::Rl] {
        let violation = check_data_range(profile, &pair).await.unwrap();
        assert_eq!(violation.range, &pair);
        assert_eq!(violation.condition, DataRangeCondition::UnsupportedDatatype);
    }
}
