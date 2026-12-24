use owl_structural_model::{Axiom, EntityKind, OwlLiteral};

use crate::{
    declaration_index::{AnnotationOrdinal, Coverage, DeclarationIndex},
    literal::owl_literal_datatype,
    scan::{AxiomPosition, ClosureCheck},
    vocabulary_iri::VocabularyIri,
};

/// A missing annotation-property declaration and its first occurrence.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MissingAnnotationPropertyDeclaration {
    pub position: AxiomPosition,
    pub property: VocabularyIri,
    /// The nested annotation when the property occurs in an axiom annotation.
    pub annotation: Option<AnnotationOrdinal>,
}

/// The check exhausted its caller-owned axiom and annotation visit budget.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AnnotationDeclarationWorkLimit {
    pub limit: usize,
}

impl std::fmt::Display for AnnotationDeclarationWorkLimit {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            formatter,
            "annotation declaration check exceeded {} axiom and annotation visits",
            self.limit
        )
    }
}

impl std::error::Error for AnnotationDeclarationWorkLimit {}

/// Checks typing of annotation-property occurrences under OWL 2 Structural
/// Specification §5.8.1. Scan the complete axiom closure, including imports.
/// The budget charges one visit per axiom and one per nested annotation.
/// Declarations may follow their uses, so the verdict is the earliest
/// uncovered use once the closure ends. State holds one entry per
/// annotation property, never an axiom. Table 5 built-ins require no input
/// declaration. An ontology annotation is not an axiom, so its annotation
/// property needs no declaration; see
/// [`check_ontology_annotation_reserved_properties`](crate::check_ontology_annotation_reserved_properties)
/// for the rule it does have. Other entity roles require separate checks.
pub struct AnnotationPropertyDeclarationCoverage {
    index: DeclarationIndex,
}

impl AnnotationPropertyDeclarationCoverage {
    /// Allow at most `max_visits` axiom and annotation visits.
    #[must_use]
    pub fn new(max_visits: usize) -> Self {
        Self {
            index: DeclarationIndex::new(max_visits, Coverage::AnnotationProperties),
        }
    }

    fn limit(&self) -> AnnotationDeclarationWorkLimit {
        AnnotationDeclarationWorkLimit {
            limit: self.index.limit(),
        }
    }
}

impl<L: Send + Sync + 'static, B: Send + Sync + 'static> ClosureCheck<Axiom<L, B>>
    for AnnotationPropertyDeclarationCoverage
{
    type Violation = MissingAnnotationPropertyDeclaration;
    type Error = AnnotationDeclarationWorkLimit;

    async fn observe(
        &mut self,
        position: AxiomPosition,
        axiom: &Axiom<L, B>,
    ) -> Result<(), Self::Error> {
        let limit = self.limit();
        self.index
            .observe(position, axiom, None)
            .await
            .map_err(|_| limit)
    }

    async fn finish(self) -> Result<Option<Self::Violation>, Self::Error> {
        Ok(self.index.first_missing().map(|(_, property, site)| {
            MissingAnnotationPropertyDeclaration {
                position: site.position,
                property,
                annotation: site.annotation,
            }
        }))
    }
}

/// The missing declaration kind, exact name, and its first occurrence.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MissingEntityDeclaration {
    pub kind: EntityKind,
    pub iri: VocabularyIri,
    pub position: AxiomPosition,
    /// The nested annotation containing the missing property or literal datatype.
    pub annotation: Option<AnnotationOrdinal>,
}

/// The closure scan exhausted its visit budget.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EntityDeclarationWorkLimit {
    pub limit: usize,
}

impl std::fmt::Display for EntityDeclarationWorkLimit {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            formatter,
            "entity declaration check exceeded {} visits",
            self.limit
        )
    }
}

impl std::error::Error for EntityDeclarationWorkLimit {}

/// The OWL 2 datatype of a shared-model literal.
pub type OwlLiteralDatatype = for<'a> fn(&'a OwlLiteral) -> &'a str;

/// Checks OWL 2 DL §5.8.1 declaration coverage of classes, datatypes, and
/// property entities throughout the scanned axiom closure, including imports.
///
/// The budget counts axiom visits, visits to each class expression, data
/// range, literal and axiom annotation, each object/data property operand,
/// and named class or datatype axiom heads. Direct annotation property
/// positions are covered by the axiom visit because there are at most two.
/// Declarations may follow their uses, so the verdict is the earliest
/// uncovered use once the closure ends. State holds one entry per declared
/// or used IRI, never an axiom. Ontology annotations are not axioms and
/// need no declarations (§5.8.1 speaks of what "occurs in some axiom").
/// Literal validity and the global rules for datatype definitions require
/// separate checks.
pub struct EntityDeclarationCoverage<F = OwlLiteralDatatype> {
    index: DeclarationIndex,
    literal_datatype: F,
}

impl EntityDeclarationCoverage {
    /// Check shared-model axioms. Ordinary language-tagged literals have the
    /// OWL 2 datatype rdf:PlainLiteral; other literals use their stored
    /// datatype IRI.
    #[must_use]
    pub fn new(max_visits: usize) -> Self {
        Self::with_literal_datatype(max_visits, owl_literal_datatype)
    }
}

impl<F> EntityDeclarationCoverage<F> {
    /// Check axioms of a custom literal representation, whose OWL 2 datatype
    /// IRI `literal_datatype` supplies.
    #[must_use]
    pub fn with_literal_datatype(max_visits: usize, literal_datatype: F) -> Self {
        Self {
            index: DeclarationIndex::new(max_visits, Coverage::Entities),
            literal_datatype,
        }
    }
}

impl<L: Send + Sync + 'static, B: Send + Sync + 'static, F: Fn(&L) -> &str + Send + Sync>
    ClosureCheck<Axiom<L, B>> for EntityDeclarationCoverage<F>
{
    type Violation = MissingEntityDeclaration;
    type Error = EntityDeclarationWorkLimit;

    async fn observe(
        &mut self,
        position: AxiomPosition,
        axiom: &Axiom<L, B>,
    ) -> Result<(), Self::Error> {
        let limit = EntityDeclarationWorkLimit {
            limit: self.index.limit(),
        };
        self.index
            .observe(position, axiom, Some(&self.literal_datatype))
            .await
            .map_err(|_| limit)
    }

    async fn finish(self) -> Result<Option<Self::Violation>, Self::Error> {
        Ok(self
            .index
            .first_missing()
            .map(|(kind, iri, site)| MissingEntityDeclaration {
                kind,
                iri,
                position: site.position,
                annotation: site.annotation,
            }))
    }
}
