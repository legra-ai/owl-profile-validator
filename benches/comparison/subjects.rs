use crate::{
    corpus::Corpus,
    horned::{Horned, HornedOntology},
    ours::{Axioms, Validator},
};

/// One measured operation.
#[derive(Clone, Copy)]
pub enum Subject {
    Ours,
    HornedProfile,
}

/// Which implementation a subject measures.
#[derive(Clone, Copy)]
pub enum Side {
    Ours,
    Competitor,
}

/// The parsed ontology a check starts from, prepared outside the measurement.
pub enum Input {
    Axioms(Axioms),
    Ontology(Box<HornedOntology>),
}

impl Subject {
    pub const ALL: [Self; 2] = [Self::Ours, Self::HornedProfile];

    pub fn label(self) -> &'static str {
        match self {
            Self::Ours => "owl-profile-validator",
            Self::HornedProfile => "horned-profile 7.1",
        }
    }

    pub fn operation(self) -> &'static str {
        "check-dl-el-ql-rl"
    }

    pub fn side(self) -> Side {
        match self {
            Self::Ours => Side::Ours,
            Self::HornedProfile => Side::Competitor,
        }
    }

    pub fn prepare(self, corpus: &Corpus) -> Input {
        match self {
            Self::Ours => Input::Axioms(Validator::new().read(corpus.text())),
            Self::HornedProfile => Input::Ontology(Box::new(Horned::read(corpus.text()))),
        }
    }

    /// Check once; the result is a count that keeps the work observable.
    pub fn execute(self, input: &Input, validator: &Validator) -> usize {
        match (self, input) {
            (Self::Ours, Input::Axioms(axioms)) => validator.check(axioms),
            (Self::HornedProfile, Input::Ontology(ontology)) => Horned::check(ontology),
            _ => unreachable!("prepare supplies the matching input"),
        }
    }
}

impl Side {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Ours => "ours",
            Self::Competitor => "competitor",
        }
    }
}
