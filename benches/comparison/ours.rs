use std::num::NonZeroUsize;

use owl_functional_codec::{Event, FunctionalReader, Limits};
use owl_profile_validator::{
    AnnotationPropertyDeclarationCoverage, AnonymousIndividualForest, AnonymousIndividualGraph,
    AnonymousOperands, AxiomPosition, ClosureCheck, DatatypeAdmission, DatatypeDefinitionOrder,
    DatatypeDefinitions, DeclarationDisjointness, DefinedDatatypeUses, DocumentId, ElChainRanges,
    EntityDeclarationCoverage, Profile, PropertyHierarchyRegularity, ReservedDeclarations,
    ScopedAxiom, SimpleObjectProperties, check_annotation_anonymous_individuals,
    check_assertion_individuals, check_axiom_data_ranges, check_axiom_form,
    check_axiom_literal_datatypes, check_axiom_literal_lexical_forms, check_datatype_declaration,
    check_el_axiom_object_properties, check_el_class_expressions, check_ql_class_positions,
    check_rl_class_positions, check_rl_predefined_properties, check_top_data_property_usage,
};
use owl_structural_model::Axiom;
use tokio::runtime::Runtime;

/// The validator, driven through its async API on a current-thread runtime.
pub struct Validator {
    runtime: Runtime,
}

/// The parsed axioms of the corpus, each placed in the one document.
pub type Axioms = Vec<ScopedAxiom>;

/// The closure checks' work budget: far above the corpus's needs.
const BUDGET: usize = 1 << 40;
const PROFILES: [Profile; 3] = [Profile::El, Profile::Ql, Profile::Rl];

/// Feed every axiom to one closure check and count a violation.
macro_rules! closure {
    ($violations:ident, $axioms:ident, $view:ident: $item:ty, $($check:expr),+ $(,)?) => {
        $(
            let mut check = $check;
            for (index, item) in $axioms.iter().enumerate() {
                if ClosureCheck::<$item>::is_decided(&check) {
                    break;
                }
                ClosureCheck::<$item>::observe(&mut check, AxiomPosition::new(index as u64), $view(item))
                    .await
                    .expect("the check reaches a verdict");
            }
            $violations += usize::from(ClosureCheck::<$item>::finish(check).await.expect("verdict").is_some());
        )+
    };
}

fn plain(item: &ScopedAxiom) -> &Axiom {
    item.axiom()
}

fn scoped(item: &ScopedAxiom) -> &ScopedAxiom {
    item
}

impl Validator {
    pub fn new() -> Self {
        Self {
            runtime: tokio::runtime::Builder::new_current_thread()
                .build()
                .expect("current-thread runtime"),
        }
    }

    pub fn read(&self, text: &str) -> Axioms {
        self.runtime.block_on(async {
            let limits = Limits {
                token_bytes: NonZeroUsize::new(4096).expect("nonzero"),
                prefixes: 16,
            };
            let mut reader = FunctionalReader::new(text.as_bytes(), limits);
            let document = DocumentId::new(0);
            let mut axioms = Vec::new();
            while let Some(event) = reader.next_event().await.expect("corpus reads") {
                if let Event::Axiom(axiom) = event {
                    axioms.push(ScopedAxiom::new(document, *axiom));
                }
            }
            axioms
        })
    }

    /// Run every check and return the number of violated checks and rules.
    pub fn check(&self, axioms: &Axioms) -> usize {
        self.runtime.block_on(async {
            let mut violations = 0;
            closure!(
                violations,
                axioms,
                plain: Axiom,
                AnnotationPropertyDeclarationCoverage::new(BUDGET),
                EntityDeclarationCoverage::new(BUDGET),
                ReservedDeclarations::new(BUDGET),
                DeclarationDisjointness::new(BUDGET),
                DatatypeAdmission::new(BUDGET),
                DatatypeDefinitions::new(BUDGET),
                DatatypeDefinitionOrder::new(BUDGET),
                DefinedDatatypeUses::new(BUDGET),
                SimpleObjectProperties::new(BUDGET),
                PropertyHierarchyRegularity::new(BUDGET),
                ElChainRanges::new(BUDGET),
            );
            closure!(
                violations,
                axioms,
                scoped: ScopedAxiom,
                AnonymousOperands::new(BUDGET),
                AnonymousIndividualForest::new(BUDGET),
                AnonymousIndividualGraph::new(BUDGET),
            );
            for item in axioms {
                violations += Self::rules(item.axiom()).await;
            }
            violations
        })
    }

    async fn rules(axiom: &Axiom) -> usize {
        let mut violations = usize::from(!matches!(
            check_axiom_literal_lexical_forms(axiom).await,
            Ok(None)
        ));
        violations += usize::from(check_top_data_property_usage(axiom).await.is_some());
        violations += usize::from(check_el_class_expressions(axiom).await.is_some());
        violations += usize::from(check_el_axiom_object_properties(axiom).await.is_some());
        violations += usize::from(check_ql_class_positions(axiom).await.is_some());
        violations += usize::from(check_rl_class_positions(axiom).await.is_some());
        violations += usize::from(check_rl_predefined_properties(axiom).await.is_some());
        for profile in PROFILES {
            violations += usize::from(check_axiom_form(profile, axiom).await.is_some());
            violations += usize::from(check_axiom_data_ranges(profile, axiom).await.is_some());
            violations += usize::from(check_assertion_individuals(profile, axiom).await.is_some());
            violations += usize::from(
                check_axiom_literal_datatypes(profile, axiom)
                    .await
                    .is_some(),
            );
            violations += usize::from(check_datatype_declaration(profile, axiom).await.is_some());
            violations += usize::from(
                check_annotation_anonymous_individuals(profile, axiom)
                    .await
                    .is_some(),
            );
        }
        violations
    }
}
