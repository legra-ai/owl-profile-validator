//! Violations grouped by rule, without keeping them.

use std::{borrow::Cow, collections::BTreeMap};

use super::{finding::Finding, rule::Rule};

/// The violations of one rule for one reason: how many, and the first few.
#[derive(Debug, Default)]
pub struct ReasonGroup {
    pub count: u64,
    // bounded: `Groups::EXAMPLES`.
    pub examples: Vec<Finding>,
}

/// Counts every violation and keeps the first few of each group.
///
/// Memory is bounded by the rules, not by the ontology: there are at most as
/// many groups as pairs of a rule and a reason, a reason names only kinds of
/// OWL constructs, and a group holds at most [`EXAMPLES`](Self::EXAMPLES)
/// statements of at most 64 KiB each.
#[derive(Debug, Default)]
pub struct Groups {
    // bounded: rules times kinds of OWL constructs, see above.
    groups: BTreeMap<Rule, BTreeMap<Cow<'static, str>, ReasonGroup>>,
}

impl Groups {
    /// Statements shown for one reason.
    pub const EXAMPLES: usize = 3;

    /// Whether `finding` would become an example.
    pub fn has_room(&self, finding: &Finding) -> bool {
        self.groups
            .get(&finding.rule)
            .and_then(|reasons| reasons.get(&finding.reason.sentence))
            .is_none_or(|group| group.examples.len() < Self::EXAMPLES)
    }

    pub fn add(&mut self, finding: Finding) {
        let group = self
            .groups
            .entry(finding.rule)
            .or_default()
            .entry(finding.reason.sentence.clone())
            .or_default();
        group.count += 1;
        if group.examples.len() < Self::EXAMPLES {
            group.examples.push(finding);
        }
    }

    /// The groups by rule, the rules of OWL 2 DL first, each with its
    /// reasons, the most frequent first.
    pub fn by_rule(&self) -> impl Iterator<Item = (Rule, Vec<(&str, &ReasonGroup)>)> {
        self.groups.iter().map(|(rule, reasons)| {
            let mut reasons: Vec<_> = reasons
                .iter()
                .map(|(sentence, group)| (sentence.as_ref(), group))
                .collect();
            reasons.sort_by_key(|(_, group)| std::cmp::Reverse(group.count));
            (*rule, reasons)
        })
    }
}
