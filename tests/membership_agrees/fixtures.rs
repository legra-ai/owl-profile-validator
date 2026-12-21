//! A few representative closures and the targets each is a member of.

use owl_profile_validator::{ClosureItem, DocumentId, Profile, Target};
use owl_structural_model::{
    Annotation, AnnotationValue, Axiom, ClassExpression, DataRange, Entity, Individual,
    ObjectPropertyChain, OntologyId, OwlLiteral, SubObjectPropertyExpression,
};

use crate::common::closure::{
    Ax, Item, class, declare_class, declare_object_property, iri, property,
};

pub const RL: Target = Target::Profile(Profile::Rl);

/// One ontology document of a closure.
#[derive(Clone)]
pub struct Document {
    pub id: OntologyId,
    pub annotations: Vec<Annotation<OwlLiteral, u32>>,
    pub axioms: Vec<Ax>,
}

impl Document {
    fn of(index: usize, axioms: Vec<Ax>) -> Self {
        Self {
            id: OntologyId::named(iri(&format!("urn:ontology:{index}"))),
            annotations: Vec::new(),
            axioms,
        }
    }
}

/// A closure with the targets it is expected to be a member of.
pub struct Case {
    pub label: &'static str,
    pub documents: Vec<Document>,
    pub members: Vec<Target>,
}

impl Case {
    fn new(label: &'static str, documents: Vec<Document>, members: &[Target]) -> Self {
        Self {
            label,
            documents,
            members: members.to_vec(),
        }
    }

    /// The closure as the stream a scan reads.
    pub fn items(&self) -> Vec<Item> {
        let mut items = Vec::new();
        for (index, document) in self.documents.iter().enumerate() {
            let id = DocumentId::new(index);
            items.push(ClosureItem::ontology(id, document.id.clone()));
            for annotation in &document.annotations {
                items.push(ClosureItem::ontology_annotation(id, annotation.clone()));
            }
            for axiom in &document.axioms {
                items.push(ClosureItem::axiom(id, axiom.clone()));
            }
        }
        items
    }
}

fn taxonomy() -> Vec<Ax> {
    vec![
        declare_class("urn:A"),
        declare_class("urn:B"),
        declare_object_property("urn:p"),
        declare_object_property("urn:q"),
        declare_object_property("urn:r"),
        Axiom::declaration(Entity::data_property(iri("urn:d"))),
        Axiom::declaration(Entity::named_individual(iri("urn:i"))),
        Axiom::sub_class_of(class("urn:A"), class("urn:B")),
    ]
}

fn with(extra: impl IntoIterator<Item = Ax>) -> Vec<Ax> {
    let mut axioms = taxonomy();
    axioms.extend(extra);
    axioms
}

fn typed(lexical: &str, datatype: &str) -> OwlLiteral {
    OwlLiteral::typed(
        lexical,
        iri(&format!("http://www.w3.org/2001/XMLSchema#{datatype}")),
    )
    .unwrap()
}

fn edge(left: u32, right: u32) -> Ax {
    Axiom::object_property_assertion(
        property("urn:p"),
        Individual::Anonymous(left),
        Individual::Anonymous(right),
    )
}

pub fn clean_taxonomy() -> Case {
    Case::new("taxonomy", vec![Document::of(0, taxonomy())], &Target::ALL)
}

pub fn profile_grammar_violations() -> Case {
    let universal = ClassExpression::object_all_values_from(property("urn:p"), class("urn:B"));
    let axioms = with([
        Axiom::symmetric_object_property(property("urn:p")),
        Axiom::transitive_object_property(property("urn:q")),
        Axiom::reflexive_object_property(property("urn:r")),
        Axiom::sub_class_of(class("urn:A"), universal),
    ]);
    Case::new("grammar", vec![Document::of(0, axioms)], &[Target::OwlDl])
}

pub fn datatypes_and_literals() -> [Case; 2] {
    let individual = || Individual::Named(iri("urn:i"));
    let rl_only = with([Axiom::data_property_assertion(
        iri("urn:d"),
        individual(),
        typed("1.5", "double"),
    )]);
    let integer = DataRange::Datatype(iri("http://www.w3.org/2001/XMLSchema#integer"));
    let broken = with([
        Axiom::data_property_assertion(iri("urn:d"), individual(), typed("one", "integer")),
        Axiom::datatype_definition(iri("urn:Undeclared"), integer),
    ]);
    [
        Case::new(
            "xsd:double",
            vec![Document::of(0, rl_only)],
            &[Target::OwlDl, RL],
        ),
        Case::new("ill-typed literal", vec![Document::of(0, broken)], &[]),
    ]
}

pub fn property_hierarchy_and_chains() -> Case {
    let chain = ObjectPropertyChain::try_new(vec![property("urn:p"), property("urn:q")]).unwrap();
    let axioms = with([
        Axiom::sub_object_property_of(SubObjectPropertyExpression::Chain(chain), property("urn:r")),
        Axiom::object_property_range(property("urn:r"), class("urn:A")),
        Axiom::functional_object_property(property("urn:r")),
    ]);
    Case::new("chains", vec![Document::of(0, axioms)], &[])
}

pub fn several_documents() -> [Case; 4] {
    let split = vec![
        Document::of(0, taxonomy()),
        Document::of(1, vec![edge(1, 2), edge(2, 3)]),
        Document::of(2, vec![edge(3, 1)]),
    ];
    let cyclic = vec![
        Document::of(0, taxonomy()),
        Document::of(1, vec![edge(1, 2), edge(2, 3), edge(3, 1)]),
    ];
    let mut annotated = Document::of(0, taxonomy());
    annotated.annotations = vec![
        Annotation::new(
            iri("urn:note"),
            AnnotationValue::Literal(typed("1.5", "double")),
        ),
        Annotation::new(iri("urn:note"), AnnotationValue::AnonymousIndividual(4)),
    ];
    // Names an ontology annotation may not use in OWL 2 DL: a reserved IRI
    // as its property, and a datatype outside the OWL 2 datatype map.
    let mut misnamed = Document::of(0, taxonomy());
    misnamed.annotations = vec![
        Annotation::new(
            iri("http://www.w3.org/1999/02/22-rdf-syntax-ns#value"),
            AnnotationValue::Literal(typed("1", "integer")),
        ),
        Annotation::new(
            iri("urn:note"),
            AnnotationValue::Literal(typed("2026-12-21", "date")),
        ),
    ];
    [
        Case::new("ontology annotation names", vec![misnamed], &[]),
        Case::new("split forest", split, &[Target::OwlDl, RL]),
        Case::new("cycle", cyclic, &[]),
        Case::new(
            "ontology annotations",
            vec![annotated],
            &[Target::OwlDl, RL],
        ),
    ]
}

/// Every case.
pub fn all() -> Vec<Case> {
    let mut cases = vec![
        clean_taxonomy(),
        profile_grammar_violations(),
        property_hierarchy_and_chains(),
    ];
    cases.extend(datatypes_and_literals());
    cases.extend(several_documents());
    cases
}
