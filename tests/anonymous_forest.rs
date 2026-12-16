mod common;

use common::{documents, scan};
use iri_rfc3987::Iri;
use owl_profile_validator::{
    AnonymousForestCondition, AnonymousForestWorkLimit, AnonymousIndividualForest, AxiomPosition,
    DocumentScanError,
};
use owl_structural_model::{Axiom, BlankNodeId, Individual, ObjectPropertyExpression};

fn iri(text: &str) -> Iri<String> {
    Iri::parse_owned(text.to_owned()).unwrap()
}

fn role() -> ObjectPropertyExpression {
    ObjectPropertyExpression::named(iri("urn:p"))
}

fn edge(left: u32, right: u32) -> Axiom<(), u32> {
    Axiom::object_property_assertion(
        role(),
        Individual::Anonymous(left),
        Individual::Anonymous(right),
    )
}

#[tokio::test]
async fn reports_first_assertion_closing_undirected_cycle() {
    let axioms = [edge(1, 0), edge(1, 2), edge(3, 4), edge(0, 2), edge(3, 3)];
    let violation = scan(AnonymousIndividualForest::new(32), &documents(&[&axioms]))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(violation.condition, AnonymousForestCondition::Cycle);
    assert_eq!(violation.position, AxiomPosition::new(3));
    let self_loop = [edge(1, 1)];
    let violation = scan(AnonymousIndividualForest::new(1), &documents(&[&self_loop]))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(violation.condition, AnonymousForestCondition::SelfLoop);
    assert_eq!(violation.position, AxiomPosition::new(0));
}

#[tokio::test]
async fn repeated_pairs_and_non_edges_do_not_manufacture_cycles() {
    let axioms = [
        edge(0, 1),
        edge(1, 0),
        edge(0, 1),
        edge(1, 2),
        Axiom::negative_object_property_assertion(
            role(),
            Individual::Anonymous(0),
            Individual::Anonymous(2),
        ),
        Axiom::object_property_assertion(
            role(),
            Individual::Named(iri("urn:named")),
            Individual::Anonymous(0),
        ),
    ];
    assert_eq!(
        scan(AnonymousIndividualForest::new(20), &documents(&[&axioms]))
            .await
            .unwrap(),
        None
    );
    assert_eq!(
        scan(
            AnonymousIndividualForest::new(2),
            &documents(&[&axioms[..1]])
        )
        .await,
        Err(DocumentScanError::WorkLimit(AnonymousForestWorkLimit {
            limit: 2
        })),
    );
    assert_eq!(
        scan(
            AnonymousIndividualForest::new(3),
            &documents(&[&axioms[..1]])
        )
        .await
        .unwrap(),
        None
    );
}

#[tokio::test]
async fn keeps_anonymous_ids_from_different_ontologies_apart() {
    let blank =
        |scope| Individual::Anonymous(BlankNodeId::try_new(iri(scope), "same".to_owned()).unwrap());
    let left: Axiom<()> =
        Axiom::object_property_assertion(role(), blank("urn:scope:one"), blank("urn:scope:two"));
    let right = Axiom::object_property_assertion(
        ObjectPropertyExpression::inverse_of(iri("urn:q")),
        blank("urn:scope:two"),
        blank("urn:scope:three"),
    );
    assert_eq!(
        scan(
            AnonymousIndividualForest::new(20),
            &documents(&[&[left, right]])
        )
        .await
        .unwrap(),
        None
    );
}

#[tokio::test]
async fn matches_an_independent_reachability_oracle_for_all_four_node_graphs() {
    let pairs = [(0, 1), (0, 2), (0, 3), (1, 2), (1, 3), (2, 3)];
    for selected in 0..(1 << pairs.len()) {
        let mut axioms = Vec::new();
        let mut adjacency = [[false; 4]; 4];
        let mut closing = None;
        for (bit, (left, right)) in pairs.into_iter().enumerate() {
            if selected & (1 << bit) == 0 {
                continue;
            }
            let mut reached = [false; 4];
            let mut pending = vec![left];
            reached[left] = true;
            while let Some(vertex) = pending.pop() {
                for (next, connected) in adjacency[vertex].iter().copied().enumerate() {
                    if connected && !reached[next] {
                        reached[next] = true;
                        pending.push(next);
                    }
                }
            }
            if reached[right] && closing.is_none() {
                closing = Some(axioms.len());
            }
            adjacency[left][right] = true;
            adjacency[right][left] = true;
            axioms.push(edge(left as u32, right as u32));
        }
        let actual = scan(AnonymousIndividualForest::new(48), &documents(&[&axioms]))
            .await
            .unwrap()
            .map(|violation| {
                assert_eq!(violation.condition, AnonymousForestCondition::Cycle);
                usize::try_from(violation.position.ordinal()).unwrap()
            });
        assert_eq!(actual, closing, "edge mask {selected:06b}");
    }
}
