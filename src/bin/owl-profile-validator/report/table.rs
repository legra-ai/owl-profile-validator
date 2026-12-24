//! The table of results.

use owl_profile_validator::{Profile, Target};

use super::{
    count::Count,
    paint::{Paint, Tone},
    reason::ProfileName,
    summary::Summary,
};
use crate::scan::{Answer, TargetAnswer};

/// One row per target.
pub struct ResultTable;

impl ResultTable {
    pub fn render(summary: &Summary, paint: Paint) -> String {
        let mut text = format!(
            "  {}\n",
            paint.text(
                Tone::Heading,
                format!("{:<10}{:<14}{}", "Profile", "Result", "Violations")
            )
        );
        for one in summary.answers.iter() {
            let (word, tone) = Self::word(one.answer);
            text.push_str(&format!(
                "  {:<10}{:<14}{}\n",
                Self::name(one.target),
                paint.text(tone, word),
                Self::violations(one)
            ));
        }
        text
    }

    pub const fn name(target: Target) -> &'static str {
        match target {
            Target::OwlDl => "OWL 2 DL",
            Target::Profile(Profile::El) => ProfileName::of(Profile::El),
            Target::Profile(Profile::Ql) => ProfileName::of(Profile::Ql),
            Target::Profile(Profile::Rl) => ProfileName::of(Profile::Rl),
        }
    }

    const fn word(answer: Answer) -> (&'static str, Tone) {
        match answer {
            Answer::Fits => ("fits", Tone::Good),
            Answer::DoesNotFit => ("does not fit", Tone::Bad),
            Answer::Unreadable | Answer::Undecided => ("undecided", Tone::Doubtful),
        }
    }

    fn violations(one: &TargetAnswer) -> String {
        let count = match (one.violations, one.at_least) {
            (0, _) => "none found".to_owned(),
            (count, true) => format!("at least {}", Count(count)),
            (count, false) => Count(count).to_string(),
        };
        if one.gave_up {
            format!("{count}, some rules not fully checked")
        } else {
            count
        }
    }
}
