//! A statement as text, in OWL functional syntax.

use std::num::NonZeroUsize;

use owl_functional_codec::{Event, FunctionalWriter, WriteError, WriteLimits};
use owl_profile_validator::ClosureItem;
use owl_structural_model::OntologyId;

/// The text of a violating statement.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Quote {
    /// The whole statement, with full IRIs.
    Statement(String),
    /// The statement cannot be written out, for example because it is longer
    /// than this tool quotes. Holds the reason.
    Omitted(String),
    /// Nobody asked for the text.
    None,
}

impl Quote {
    /// The longest statement quoted.
    const BYTES: NonZeroUsize = NonZeroUsize::new(64 * 1024).expect("nonzero");

    /// Write out `item`.
    pub async fn of(item: &ClosureItem) -> Self {
        match Self::written(item).await {
            Ok(text) => Self::Statement(text),
            Err(error) => Self::Omitted(error.to_string()),
        }
    }

    /// The text, when there is one.
    pub fn text(&self) -> Option<&str> {
        match self {
            Self::Statement(text) => Some(text),
            Self::Omitted(_) | Self::None => None,
        }
    }

    /// Why there is no text although it was asked for.
    pub fn omitted(&self) -> Option<&str> {
        match self {
            Self::Omitted(reason) => Some(reason),
            Self::Statement(_) | Self::None => None,
        }
    }

    async fn written(item: &ClosureItem) -> Result<String, WriteError> {
        let limits = WriteLimits {
            event_bytes: Self::BYTES,
            prefixes: 0,
        };
        // bounded: the header and one event of at most `BYTES`.
        let mut writer = FunctionalWriter::new(Vec::new(), limits);
        let event = match item {
            ClosureItem::Ontology { id, .. } => {
                writer.write_event(&Event::Ontology(id.clone())).await?;
                let header = Self::text_of(writer);
                return Ok(format!("{})", header.trim_end()));
            }
            ClosureItem::OntologyAnnotation { annotation, .. } => {
                Event::OntologyAnnotation(Box::new(annotation.clone()))
            }
            ClosureItem::Axiom(scoped) => Event::Axiom(Box::new(scoped.axiom().clone())),
        };
        writer
            .write_event(&Event::Ontology(OntologyId::anonymous()))
            .await?;
        writer.write_event(&event).await?;
        let text = Self::text_of(writer);
        // The first line opens the ontology.
        let statement = text.split_once('\n').map_or("", |(_, rest)| rest);
        Ok(statement.trim_end().to_owned())
    }

    fn text_of(writer: FunctionalWriter<Vec<u8>>) -> String {
        String::from_utf8_lossy(&writer.into_inner()).into_owned()
    }
}
