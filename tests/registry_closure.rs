//! A resolved registry closure of `owl-structural-model` feeds a membership
//! scan through a thin adapter: one document per ontology handle, in
//! dependency order.
//!
//! The adapter below type-checks against the registry contracts, and that is
//! all this file proves. It is not offered by the library, because the
//! contracts cannot supply a complete closure yet: neither `OntologyHeader`,
//! `OpenedDocument` nor the axiom streams of `OntologyLoader` and
//! `OntologyPool` carry an ontology's own annotations. A scan fed this way
//! would never see them, and so would skip the three ontology-annotation
//! checks while still answering "member".

use futures_util::StreamExt;
use owl_profile_validator::{
    CheckBudget, ClosureItem, DocumentId, MembershipError, MembershipScan, SinkFlow, Target,
    Verdict, ViolationSink,
};
use owl_structural_model::{
    ContentOf, ImportComponent, OntologyRegistry, RegistryErrorOf, Resolution,
};

/// Scan every axiom of a resolved closure, without its ontology annotations.
#[expect(dead_code, reason = "type-checked against the contracts, never run")]
async fn scan_axioms_of_resolved_closure<R, K>(
    registry: &R,
    resolution: &Resolution<ContentOf<R>>,
    target: Target,
    budget: CheckBudget,
    sink: &mut K,
) -> Result<Verdict, MembershipError<RegistryErrorOf<R>, K::Error>>
where
    R: OntologyRegistry,
    K: ViolationSink + Send,
    K::Error: Send,
{
    let mut scan = MembershipScan::new(target, budget);
    let handles = resolution
        .graph()
        .components_in_dependency_order()
        .flat_map(ImportComponent::members);
    'documents: for (index, handle) in handles.enumerate() {
        let document = DocumentId::new(index);
        let header = ClosureItem::ontology(document, handle.id().clone());
        let flow = scan.observe(&header, sink).await;
        if flow.map_err(MembershipError::with_source)? == SinkFlow::Stop {
            break;
        }
        let mut axioms = registry
            .axioms(handle)
            .await
            .map_err(MembershipError::Source)?;
        while let Some(axiom) = axioms.next().await {
            let item = ClosureItem::axiom(document, axiom.map_err(MembershipError::Source)?);
            let flow = scan.observe(&item, sink).await;
            if flow.map_err(MembershipError::with_source)? == SinkFlow::Stop {
                break 'documents;
            }
        }
    }
    scan.finish(sink).await.map_err(MembershipError::Sink)
}
