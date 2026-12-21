//! The question a membership scan answers.

use std::fmt;

use crate::Profile;

/// What an ontology's imports closure is validated against.
///
/// OWL 2 Profiles defines each profile on top of OWL 2 DL: the axiom closure
/// of an EL ontology "MUST obey the restrictions described in Section 11" of
/// the Structural Specification (§2.2.6), and every QL and RL ontology "must
/// satisfy the global restrictions on axioms defined in Section 11" (§3.2,
/// §4.2). A profile target therefore always includes every OWL 2 DL check;
/// there is no target that asks about a profile's grammar alone. A caller
/// who wants that narrower answer reads it from the report, whose outcomes
/// are listed per check with their [`CheckScope`](crate::CheckScope).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Target {
    /// The OWL 2 DL restrictions of the Structural Specification: typing and
    /// reserved vocabulary (§5), defined datatypes (§9.4), literals (§5.7)
    /// and the restrictions on the axiom closure (§11).
    OwlDl,
    /// Membership in a profile: the profile's own grammar and global
    /// restrictions, and every OWL 2 DL restriction.
    Profile(Profile),
}

impl Target {
    /// Every target, OWL 2 DL first.
    pub const ALL: [Self; 4] = [
        Self::OwlDl,
        Self::Profile(Profile::El),
        Self::Profile(Profile::Ql),
        Self::Profile(Profile::Rl),
    ];

    /// The position of the target in [`Self::ALL`].
    pub(super) const fn index(self) -> usize {
        match self {
            Self::OwlDl => 0,
            Self::Profile(Profile::El) => 1,
            Self::Profile(Profile::Ql) => 2,
            Self::Profile(Profile::Rl) => 3,
        }
    }

    /// The profile of a profile target.
    #[must_use]
    pub const fn profile(self) -> Option<Profile> {
        match self {
            Self::OwlDl => None,
            Self::Profile(profile) => Some(profile),
        }
    }
}

impl fmt::Display for Target {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::OwlDl => "OWL 2 DL",
            Self::Profile(Profile::El) => "OWL 2 EL",
            Self::Profile(Profile::Ql) => "OWL 2 QL",
            Self::Profile(Profile::Rl) => "OWL 2 RL",
        })
    }
}
