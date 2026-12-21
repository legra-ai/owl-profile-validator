//! A set of targets answered by one membership scan.

use std::{fmt, ops::BitOr};

use crate::membership::target::Target;

/// One or more [`Target`]s, each at most once.
///
/// A scan over a set of targets reads the closure once and answers every
/// target of the set. The set is never empty: a scan always has a question
/// to answer. Build one from [`TargetSet::ALL`], from a single target with
/// [`TargetSet::only`] or `.into()`, or by joining targets with `|`:
///
/// ```
/// use owl_profile_validator::{Profile, Target, TargetSet};
///
/// let targets = Target::OwlDl | Target::Profile(Profile::El);
/// assert!(targets.contains(Target::OwlDl));
/// assert_eq!(targets.len(), 2);
/// assert_eq!(TargetSet::ALL.iter().count(), 4);
/// ```
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct TargetSet {
    /// One bit per target, at [`Target::index`]; never zero.
    bits: u8,
}

impl TargetSet {
    /// Every target: OWL 2 DL and the three profiles.
    pub const ALL: Self = Self { bits: 0b1111 };

    /// The three profiles, without OWL 2 DL as a target of its own. Each
    /// profile still includes the OWL 2 DL restrictions.
    pub const PROFILES: Self = Self { bits: 0b1110 };

    const fn bit(target: Target) -> u8 {
        1 << target.index()
    }

    const fn checked(bits: u8) -> Option<Self> {
        if bits == 0 { None } else { Some(Self { bits }) }
    }

    /// The set holding `target` alone.
    #[must_use]
    pub const fn only(target: Target) -> Self {
        Self {
            bits: Self::bit(target),
        }
    }

    /// The set of `targets`, duplicates counted once; `None` when there are
    /// none.
    #[must_use]
    pub fn from_targets(targets: impl IntoIterator<Item = Target>) -> Option<Self> {
        Self::checked(
            targets
                .into_iter()
                .fold(0, |bits, target| bits | Self::bit(target)),
        )
    }

    /// This set and `target`.
    #[must_use]
    pub const fn with(self, target: Target) -> Self {
        Self {
            bits: self.bits | Self::bit(target),
        }
    }

    /// Every target of either set.
    #[must_use]
    pub const fn union(self, other: Self) -> Self {
        Self {
            bits: self.bits | other.bits,
        }
    }

    /// The targets in both sets; `None` when they share none.
    #[must_use]
    pub const fn intersection(self, other: Self) -> Option<Self> {
        Self::checked(self.bits & other.bits)
    }

    /// The targets of this set that are not in `other`; `None` when none
    /// is left.
    #[must_use]
    pub const fn without(self, other: Self) -> Option<Self> {
        Self::checked(self.bits & !other.bits)
    }

    /// True when the set holds `target`.
    #[must_use]
    pub const fn contains(self, target: Target) -> bool {
        self.bits & Self::bit(target) != 0
    }

    /// How many targets the set holds: one to four.
    #[expect(clippy::len_without_is_empty, reason = "a target set is never empty")]
    #[must_use]
    pub const fn len(self) -> usize {
        self.bits.count_ones() as usize
    }

    /// The targets of the set, in the order of [`Target::ALL`].
    pub fn iter(self) -> impl Iterator<Item = Target> {
        Target::ALL
            .into_iter()
            .filter(move |target| self.contains(*target))
    }
}

impl From<Target> for TargetSet {
    fn from(target: Target) -> Self {
        Self::only(target)
    }
}

impl BitOr for Target {
    type Output = TargetSet;

    fn bitor(self, other: Self) -> TargetSet {
        TargetSet::only(self).with(other)
    }
}

impl BitOr<Target> for TargetSet {
    type Output = Self;

    fn bitor(self, target: Target) -> Self {
        self.with(target)
    }
}

impl BitOr for TargetSet {
    type Output = Self;

    fn bitor(self, other: Self) -> Self {
        self.union(other)
    }
}

impl fmt::Debug for TargetSet {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.debug_set().entries(self.iter()).finish()
    }
}

/// The targets by name, separated by commas.
impl fmt::Display for TargetSet {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (index, target) in self.iter().enumerate() {
            if index > 0 {
                formatter.write_str(", ")?;
            }
            target.fmt(formatter)?;
        }
        Ok(())
    }
}
