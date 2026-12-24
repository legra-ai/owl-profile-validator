use std::fmt;

use horned_profile::Profile as HornedProfile;
use owl_profile_validator::{Profile, Target, TargetSet};

use crate::{
    corpus::Corpus,
    horned::{Horned, HornedOntology},
    ours::{Closure, Validator},
};

/// The question a measurement answers.
#[derive(Clone, Copy)]
pub enum Operation {
    /// Is the ontology in OWL 2 DL?
    Dl,
    /// Is it in OWL 2 EL?
    El,
    /// Is it in OWL 2 QL?
    Ql,
    /// Is it in OWL 2 RL?
    Rl,
    /// All four questions.
    All,
}

/// Which implementation a subject measures.
#[derive(Clone, Copy)]
pub enum Side {
    Ours,
    Alternative,
}

/// One implementation answering one question.
#[derive(Clone, Copy)]
pub struct Subject {
    operation: Operation,
    side: Side,
}

/// The parsed ontology a check starts from, prepared outside the measurement.
pub enum Input {
    Closure(Closure),
    Ontology(Box<HornedOntology>),
}

/// Whether the ontology is in each profile asked about, in question order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Verdict(Vec<bool>);

impl FromIterator<bool> for Verdict {
    fn from_iter<I: IntoIterator<Item = bool>>(answers: I) -> Self {
        Self(answers.into_iter().collect())
    }
}

impl fmt::Display for Verdict {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let answers: Vec<_> = self
            .0
            .iter()
            .map(|member| if *member { "yes" } else { "no" })
            .collect();
        f.pad(&answers.join("/"))
    }
}

impl Operation {
    pub const ALL: [Self; 5] = [Self::Dl, Self::El, Self::Ql, Self::Rl, Self::All];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Dl => "check-dl",
            Self::El => "check-el",
            Self::Ql => "check-ql",
            Self::Rl => "check-rl",
            Self::All => "check-dl-el-ql-rl",
        }
    }

    fn targets(self) -> TargetSet {
        match self {
            Self::Dl => TargetSet::only(Target::OwlDl),
            Self::El => TargetSet::only(Target::Profile(Profile::El)),
            Self::Ql => TargetSet::only(Target::Profile(Profile::Ql)),
            Self::Rl => TargetSet::only(Target::Profile(Profile::Rl)),
            Self::All => TargetSet::ALL,
        }
    }

    fn horned_profiles(self) -> &'static [HornedProfile] {
        match self {
            Self::Dl => &[HornedProfile::OWL2DL],
            Self::El => &[HornedProfile::EL],
            Self::Ql => &[HornedProfile::QL],
            Self::Rl => &[HornedProfile::RL],
            Self::All => &[
                HornedProfile::OWL2DL,
                HornedProfile::EL,
                HornedProfile::QL,
                HornedProfile::RL,
            ],
        }
    }
}

impl Subject {
    pub fn all() -> impl Iterator<Item = Self> {
        Operation::ALL.into_iter().flat_map(|operation| {
            [Side::Ours, Side::Alternative].map(|side| Self { operation, side })
        })
    }

    pub fn label(self) -> &'static str {
        match self.side {
            Side::Ours => "owl-profile-validator",
            Side::Alternative => "horned-profile",
        }
    }

    pub fn operation(self) -> &'static str {
        self.operation.as_str()
    }

    pub fn side(self) -> Side {
        self.side
    }

    pub fn prepare(self, corpus: &Corpus) -> Input {
        match self.side {
            Side::Ours => Input::Closure(Validator::new().read(corpus.text())),
            Side::Alternative => Input::Ontology(Box::new(Horned::read(corpus.text()))),
        }
    }

    /// Check once; the verdict keeps the work observable.
    pub fn execute(self, input: &Input, validator: &Validator) -> Verdict {
        match input {
            Input::Closure(closure) => validator.check(closure, self.operation.targets()),
            Input::Ontology(ontology) => Horned::check(ontology, self.operation.horned_profiles()),
        }
    }
}

impl Side {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Ours => "ours",
            Self::Alternative => "alternative",
        }
    }
}
