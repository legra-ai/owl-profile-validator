use std::{borrow::Borrow, fmt};

/// An owned copy of an IRI naming a vocabulary term of the scanned closure:
/// an entity, a datatype, or a property. Closure checks retain these instead
/// of axioms, so their state is bounded by the vocabulary.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct VocabularyIri(Box<str>);

impl VocabularyIri {
    /// Copy an IRI taken from a term of the input.
    pub(crate) fn copied(iri: &str) -> Self {
        Self(iri.into())
    }

    /// The IRI text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl Borrow<str> for VocabularyIri {
    fn borrow(&self) -> &str {
        &self.0
    }
}

impl PartialEq<str> for VocabularyIri {
    fn eq(&self, other: &str) -> bool {
        &*self.0 == other
    }
}

impl PartialEq<&str> for VocabularyIri {
    fn eq(&self, other: &&str) -> bool {
        &*self.0 == *other
    }
}

impl fmt::Display for VocabularyIri {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}
