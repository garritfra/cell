//! Width-independent chart values. Terminal glyphs belong to the UI, not the sheet.
//!
//! To add a series chart, extend [`SparklineKind`], its name lookup, and the
//! TUI's visual renderer. The existing SPARKLINE formula handles data, bounds,
//! dependency tracking, and export. Charts with a different data shape can add
//! a [`Visualization`] variant and a formula in the function registry. Document
//! new chart kinds and formulas in the help entries as well.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SparklineKind {
    Column,
    Line,
    WinLoss,
}

impl SparklineKind {
    pub fn parse(name: &str) -> Option<Self> {
        if name.eq_ignore_ascii_case("column") {
            Some(Self::Column)
        } else if name.eq_ignore_ascii_case("line") {
            Some(Self::Line)
        } else if name.eq_ignore_ascii_case("winloss") {
            Some(Self::WinLoss)
        } else {
            None
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Visualization {
    Bar {
        value: f64,
        max: f64,
    },
    Sparkline {
        values: Vec<f64>,
        kind: SparklineKind,
        /// None selects the minimum and maximum of the data at render time.
        bounds: Option<(f64, f64)>,
    },
}

impl std::fmt::Display for Visualization {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Bar { value, .. } => write!(f, "{value}"),
            Self::Sparkline { values, .. } => {
                for (i, value) in values.iter().enumerate() {
                    if i > 0 {
                        write!(f, ";")?;
                    }
                    write!(f, "{value}")?;
                }
                Ok(())
            }
        }
    }
}
