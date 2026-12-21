//! A membership scan over a closure resolved by an ontology registry.
//!
//! The registry and pool contracts of `owl-structural-model` say which
//! documents an imports closure holds and stream each document's ontology
//! annotations and axioms. This adapter feeds them to a [`MembershipScan`]
//! one document at a time. The library names the contracts only; which
//! registry, pool and loader implement them is the caller's choice.

use std::{future::poll_fn, pin::Pin};

use futures_core::Stream;
use owl_structural_model::{
    BlankNodeId, ContentOf, DocumentItem, ImportComponent, OntologyHandle, OntologyPin,
    OntologyPool, OntologyRegistry, RegistryError, RegistryErrorOf, Resolution,
};

use crate::{
    DocumentId,
    cooperative::Cooperation,
    membership::{
        error::MembershipError,
        item::ClosureItem,
        scan::MembershipScan,
        selection::TargetSelection,
        sink::{SinkFlow, ViolationSink},
    },
};

/// Why a scan through a registry ended without a verdict: the registry's own
/// typed error, the sink's, or a broken document protocol.
type ResolvedError<R, K> = MembershipError<RegistryErrorOf<R>, K>;

impl<T: TargetSelection> MembershipScan<BlankNodeId, T> {
    /// Validate the imports closure `resolution` holds, reading every
    /// document through `registry` and its pool, and return the answer: one
    /// verdict for a single target, one per target for a set. A set of
    /// targets still reads, pins and releases each document once.
    ///
    /// Documents are visited in dependency order, imported ontologies
    /// first, one at a time: the document is pinned in the pool, its
    /// header and then its ontology annotations and axioms, in the order
    /// the registry yields them, are streamed into the scan, and the pin
    /// is released before the next document is touched. The registry
    /// contract promises no order between a document's ontology
    /// annotations and its axioms, and the scan needs none. Nothing of a document is kept after it, so the pool may
    /// evict it. The document at position `n` of
    /// `resolution.graph().components_in_dependency_order()`, flattened
    /// over the members of each component, has [`DocumentId::new`]`(n)`;
    /// a [`Site`](crate::Site) names its document that way.
    ///
    /// The next item is pulled only after the previous one has been
    /// checked, its violations delivered and the item dropped. Reading
    /// stops when the sink has stopped every target. The future is `Send`.
    ///
    /// # Errors
    ///
    /// Returns [`MembershipError::Source`] with the registry's typed error
    /// when a document cannot be read or its pin cannot be released. That
    /// includes [`RegistryError::ContentChanged`] (a document changed since
    /// it was resolved) and [`RegistryError::Thrashing`], whose report
    /// names the reloads, the window and the pool's memory budget; neither
    /// is ever turned into a verdict. Returns [`MembershipError::Sink`] with the
    /// sink's error. The adapter follows the document protocol itself, so
    /// [`MembershipError::Input`] does not occur.
    pub async fn scan_resolution<R, K>(
        mut self,
        registry: &R,
        resolution: &Resolution<ContentOf<R>>,
        sink: &mut K,
    ) -> Result<T::Answer, ResolvedError<R, K::Error>>
    where
        R: OntologyRegistry,
        K: ViolationSink + Send,
        K::Error: Send,
    {
        let handles = resolution
            .graph()
            .components_in_dependency_order()
            .flat_map(ImportComponent::members);
        let mut cooperation = Cooperation::new();
        for (index, handle) in handles.enumerate() {
            let pin = registry.pool().pin(handle);
            let read = self
                .observe_document(registry, handle, DocumentId::new(index), sink)
                .await;
            // The pin is released whether or not the read failed; a failed
            // read is the error reported.
            let released = pin.release().await.map_err(RegistryError::pool);
            let flow = read?;
            released.map_err(MembershipError::Source)?;
            if flow == SinkFlow::Stop {
                break;
            }
            cooperation.tick().await;
        }
        self.finish(sink).await.map_err(MembershipError::Sink)
    }

    /// Stream one pinned document into the scan: its header, then its
    /// ontology annotations and axioms as the registry yields them.
    async fn observe_document<R, K>(
        &mut self,
        registry: &R,
        handle: &OntologyHandle<ContentOf<R>>,
        document: DocumentId,
        sink: &mut K,
    ) -> Result<SinkFlow, ResolvedError<R, K::Error>>
    where
        R: OntologyRegistry,
        K: ViolationSink + Send,
        K::Error: Send,
    {
        let header = ClosureItem::ontology(document, handle.id().clone());
        let flow = self.observe(&header, sink).await;
        if flow.map_err(MembershipError::with_source)? == SinkFlow::Stop {
            return Ok(SinkFlow::Stop);
        }
        let mut items = registry
            .items(handle)
            .await
            .map_err(MembershipError::Source)?;
        let mut cooperation = Cooperation::new();
        while let Some(item) = poll_fn(|context| Pin::new(&mut items).poll_next(context)).await {
            let item = match item.map_err(MembershipError::Source)? {
                DocumentItem::OntologyAnnotation(annotation) => {
                    ClosureItem::ontology_annotation(document, *annotation)
                }
                DocumentItem::Axiom(axiom) => ClosureItem::axiom(document, axiom),
            };
            let flow = self.observe(&item, sink).await;
            if flow.map_err(MembershipError::with_source)? == SinkFlow::Stop {
                return Ok(SinkFlow::Stop);
            }
            cooperation.tick().await;
        }
        Ok(SinkFlow::Continue)
    }
}
