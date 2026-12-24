//! What it means that a statement is not OWL 2.

use owl_ontology_pool::RefusalKind;

/// Explains a kind of refused statement.
pub struct Refused;

impl Refused {
    pub const SPEC: &str = "https://www.w3.org/TR/owl2-mapping-to-rdf/#Parsing_of_Axioms";

    /// The kind as written in JSON.
    pub const fn code(kind: RefusalKind) -> &'static str {
        match kind {
            RefusalKind::PropertyDeclaration => "property-declaration",
            RefusalKind::ClassDeclaration => "class-declaration",
            RefusalKind::DatatypeDeclaration => "datatype-declaration",
            RefusalKind::LeftOver => "left-over",
            RefusalKind::AnnotatedStatementAbsent => "annotated-statement-absent",
            RefusalKind::Ambiguous => "ambiguous",
            _ => "malformed",
        }
    }

    /// One sentence for ontology authors.
    pub const fn sentence(kind: RefusalKind) -> &'static str {
        match kind {
            RefusalKind::PropertyDeclaration => {
                "A property is not declared, or is declared as two kinds of property, so the \
                 statement has no clear meaning."
            }
            RefusalKind::ClassDeclaration => {
                "A class is not declared, or is also declared as a datatype."
            }
            RefusalKind::DatatypeDeclaration => {
                "A datatype is not declared, or is also declared as a class."
            }
            RefusalKind::LeftOver => "The statement is not part of anything OWL 2 can express.",
            RefusalKind::AnnotatedStatementAbsent => {
                "An annotation is about a statement that is not in the file."
            }
            RefusalKind::Ambiguous => "Something has several values where OWL 2 allows one.",
            _ => "The statement is part of an OWL construct that is incomplete or wrong.",
        }
    }
}
