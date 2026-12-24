//! Colour, on a terminal only.

use std::{fmt, io::IsTerminal};

/// Marks up text for a terminal, or leaves it alone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Paint {
    coloured: bool,
}

/// How a piece of text stands out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    Good,
    Bad,
    Doubtful,
    Heading,
    Quiet,
}

/// Text with its tone, padded before it is coloured.
pub struct Painted<T> {
    text: T,
    tone: Option<Tone>,
}

impl Paint {
    /// Colour only when standard output is a terminal and nobody asked for
    /// none (<https://no-color.org>).
    pub fn for_stdout() -> Self {
        let refused = std::env::var_os("NO_COLOR").is_some_and(|value| !value.is_empty())
            || std::env::var_os("TERM").is_some_and(|value| value == "dumb");
        Self {
            coloured: !refused && std::io::stdout().is_terminal(),
        }
    }

    pub fn text<T: fmt::Display>(self, tone: Tone, text: T) -> Painted<T> {
        Painted {
            text,
            tone: self.coloured.then_some(tone),
        }
    }
}

impl<T: fmt::Display> fmt::Display for Painted<T> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let code = match self.tone {
            None => return self.text.fmt(formatter),
            Some(Tone::Good) => "32",
            Some(Tone::Bad) => "31",
            Some(Tone::Doubtful) => "33",
            Some(Tone::Heading) => "1",
            Some(Tone::Quiet) => "2",
        };
        write!(formatter, "\u{1b}[{code}m")?;
        self.text.fmt(formatter)?;
        formatter.write_str("\u{1b}[0m")
    }
}

#[cfg(test)]
mod tests {
    use super::{Paint, Tone};

    #[test]
    fn colour_surrounds_padded_text() {
        let plain = Paint { coloured: false };
        assert_eq!(format!("{:<5}|", plain.text(Tone::Good, "ok")), "ok   |");
        let coloured = Paint { coloured: true };
        assert_eq!(
            format!("{:<5}|", coloured.text(Tone::Good, "ok")),
            "\u{1b}[32mok   \u{1b}[0m|"
        );
    }
}
