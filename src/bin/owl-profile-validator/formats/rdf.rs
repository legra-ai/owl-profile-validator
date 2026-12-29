//! What the formats of all RDF syntaxes share: `owl-rdf-mapping` makes the
//! axioms, and a [`TripleSource`] gives the triples.

use std::marker::PhantomData;

use futures_util::Stream;
use iri_rfc3987::Iri;
use owl_rdf_mapping::{Limits, MappedItems, MappingRefusals, RdfDocument};
use owl_structural_model::{
    DeclarationContext, DeclarationFacts, DocumentBytes, DocumentSummary, DocumentSyntax,
    EntityKinds, FormatError, FormatInput, OntologyFormat, OntologyId, OpenedDocument,
};
use rdf_structural_model::Triple;

/// Reads the triples of a document's default graph: only they are the
/// ontology.
pub trait TripleSource: Send + Sync {
    fn reads(syntax: DocumentSyntax) -> bool;

    fn triples<S: DocumentBytes + 'static>(
        input: &mut FormatInput<'_, S>,
    ) -> impl Future<
        Output = Result<
            impl Stream<Item = Result<Triple, FormatError>> + Send + use<Self, S>,
            FormatError,
        >,
    > + Send;
}

/// The ontologies of one RDF syntax.
#[derive(Debug, Clone)]
pub struct RdfFormat<T> {
    refusals: MappingRefusals,
    limits: Limits,
    source: PhantomData<fn() -> T>,
}

impl<T> RdfFormat<T> {
    /// `refusals` decides about statements that have no meaning in OWL 2;
    /// `limits` says how deep and how large one axiom may be.
    pub const fn new(refusals: MappingRefusals, limits: Limits) -> Self {
        Self {
            refusals,
            limits,
            source: PhantomData,
        }
    }
}

impl<T: TripleSource> OntologyFormat for RdfFormat<T> {
    type Items<S, D>
        = MappedItems
    where
        S: DocumentBytes + 'static,
        D: DeclarationContext + 'static;

    fn reads(&self, syntax: DocumentSyntax) -> bool {
        T::reads(syntax)
    }

    async fn open<S, D>(
        &self,
        mut input: FormatInput<'_, S>,
        declarations: D,
    ) -> Result<OpenedDocument<MappedItems>, FormatError>
    where
        S: DocumentBytes + 'static,
        D: DeclarationContext + 'static,
    {
        let triples = T::triples(&mut input).await?;
        let document = RdfDocument::read_within(triples, input.location(), self.limits).await?;
        Ok(document.open(&self.refusals, declarations))
    }

    async fn summarize<S: DocumentBytes + 'static>(
        &self,
        mut input: FormatInput<'_, S>,
    ) -> Result<DocumentSummary<DeclarationFacts>, FormatError> {
        let triples = T::triples(&mut input).await?;
        let document = RdfDocument::read_within(triples, input.location(), self.limits).await?;
        Ok(document.into_summary())
    }

    async fn name<S: DocumentBytes + 'static>(
        &self,
        mut input: FormatInput<'_, S>,
    ) -> Result<Option<OntologyId>, FormatError> {
        RdfDocument::name(T::triples(&mut input).await?).await
    }

    async fn declared_kinds<S: DocumentBytes + 'static>(
        &self,
        mut input: FormatInput<'_, S>,
        term: &Iri<String>,
    ) -> Result<EntityKinds, FormatError> {
        RdfDocument::declared_kinds(T::triples(&mut input).await?, term).await
    }
}
