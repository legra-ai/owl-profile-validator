//! The OWL 2 DL rules on the names inside an ontology annotation: its
//! annotation properties and the datatypes of its literals.
//!
//! An ontology annotation is not an axiom (Structural Specification §3:
//! "Apart from axioms, ontologies can also contain ontology annotations"),
//! so the rules stated for the axiom closure — the typing constraints of
//! §5.8.1 and the restriction on datatypes of §11.2 — do not reach it. No
//! declaration is required for anything in an ontology annotation. The
//! rules stated for "an OWL 2 DL ontology" as a whole do apply, and these
//! two checks apply them.

use owl_structural_model::{Annotation, BlankNodeId, EntityKind, OwlLiteral};

use crate::{
    datatype_admission::DatatypeAdmission,
    literal::{check_annotation_literals, find_annotation, owl_literal_datatype},
    reserved_vocabulary::misuses_reserved_iri,
};

/// An ontology annotation, or an annotation nested in one, whose annotation
/// property is a reserved IRI other than a built-in annotation property.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReservedOntologyAnnotationProperty<'a, L = OwlLiteral, B = BlankNodeId> {
    pub annotation: &'a Annotation<L, B>,
}

/// Find the first ontology annotation, nested annotations included, whose
/// annotation property is an IRI of the reserved vocabulary that is not one
/// of the built-in annotation properties.
///
/// Structural Specification §5.5: "IRIs from the reserved vocabulary other
/// than the ones listed above MUST NOT be used to identify annotation
/// properties in an OWL 2 DL ontology." Whether the property is declared
/// plays no part: §5.8.1 requires declarations only of what occurs in an
/// axiom. Callers may pass one annotation at a time as documents stream in.
pub async fn check_ontology_annotation_reserved_properties<L, B>(
    annotations: &[Annotation<L, B>],
) -> Option<ReservedOntologyAnnotationProperty<'_, L, B>> {
    find_annotation(annotations, |annotation| {
        misuses_reserved_iri(
            annotation.property().as_str(),
            EntityKind::AnnotationProperty,
        )
        .then_some(ReservedOntologyAnnotationProperty { annotation })
    })
    .await
}

/// A literal of an ontology annotation whose datatype is not in the OWL 2
/// datatype map, in the exact annotation holding it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UndefinedAnnotationDatatype<'a, B = BlankNodeId> {
    pub annotation: &'a Annotation<OwlLiteral, B>,
    pub literal: &'a OwlLiteral,
}

/// Find the first literal in the ontology annotations, nested annotations
/// included, whose datatype is neither `rdfs:Literal` nor a member of the
/// OWL 2 datatype map.
///
/// No other datatype can type a literal of an OWL 2 DL ontology:
///
/// - a reserved IRI outside the map, such as `xsd:date`, is excluded by
///   Structural Specification §5.2 ("An IRI used to identify a datatype in
///   an OWL 2 DL ontology MUST be rdfs:Literal, or identify a datatype in
///   the OWL 2 datatype map, or not be in the reserved vocabulary");
/// - a datatype with a datatype definition has an empty lexical space and
///   "MUST NOT occur in literals" (§9.4);
/// - a datatype without a definition has no lexical space at all, so the
///   literal cannot meet §5.7 ("The lexical form of each literal occurring
///   in an OWL 2 DL ontology MUST belong to the lexical space of the
///   literal's datatype"). §11.2 asks for a definition only of datatypes
///   occurring in the axiom closure, but §5.2 concludes that the rules
///   "require each datatype in an OWL 2 DL ontology" to be `rdfs:Literal`,
///   in the map or defined, and this check follows that reading.
///
/// The rule therefore needs no knowledge of the closure and is checked one
/// annotation at a time. `rdfs:Literal` is admitted as
/// [`DatatypeAdmission`] admits it for the literals of axioms; the lexical
/// check reports such a literal, because no text is valid for it. Ordinary
/// language-tagged literals have the datatype `rdf:PlainLiteral`. Lexical
/// validity is checked separately.
pub async fn check_ontology_annotation_datatype_admission<B>(
    annotations: &[Annotation<OwlLiteral, B>],
) -> Option<UndefinedAnnotationDatatype<'_, B>> {
    check_annotation_literals(annotations, |annotation, literal| {
        (!DatatypeAdmission::is_predefined(owl_literal_datatype(literal))).then_some(
            UndefinedAnnotationDatatype {
                annotation,
                literal,
            },
        )
    })
    .await
}
