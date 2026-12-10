use cell_sheet_core::visual::{SparklineKind, Visualization};

const BLOCKS: [char; 9] = [' ', '▁', '▂', '▃', '▄', '▅', '▆', '▇', '█'];

/// Render only when the display width is known. Every output glyph occupies one cell.
pub fn render(visual: &Visualization, width: usize) -> String {
    if width == 0 {
        return String::new();
    }
    match visual {
        Visualization::Bar { value, max } => {
            const FRACTIONS: [char; 8] = [' ', '▏', '▎', '▍', '▌', '▋', '▊', '▉'];
            let units = ((value / max).clamp(0.0, 1.0) * width as f64 * 8.0).round() as usize;
            (0..width)
                .map(|i| match units.saturating_sub(i * 8) {
                    n if n >= 8 => '█',
                    n => FRACTIONS[n],
                })
                .collect()
        }
        Visualization::Sparkline {
            values,
            kind,
            bounds,
        } => {
            if values.is_empty() {
                return " ".repeat(width);
            }
            let (min, max) = bounds.unwrap_or_else(|| {
                values
                    .iter()
                    .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), &n| {
                        (lo.min(n), hi.max(n))
                    })
            });
            match kind {
                SparklineKind::Line => render_line(values, min, max, width),
                SparklineKind::Column | SparklineKind::WinLoss => {
                    // Narrow columns pool samples by their largest magnitude, so a
                    // short spike is not lost. Wide columns repeat samples in order.
                    (0..width)
                        .map(|x| {
                            let start = x * values.len() / width;
                            let end = ((x + 1) * values.len() / width).max(start + 1);
                            let value = values[start..end]
                                .iter()
                                .copied()
                                .max_by(|a, b| a.abs().total_cmp(&b.abs()))
                                .unwrap();
                            if *kind == SparklineKind::WinLoss {
                                if value > 0.0 {
                                    '▀'
                                } else if value < 0.0 {
                                    '▄'
                                } else {
                                    '─'
                                }
                            } else {
                                // Keep the minimum visible, as in a conventional sparkline.
                                BLOCKS[1 + (normalize(value, min, max) * 7.0).round() as usize]
                            }
                        })
                        .collect()
                }
            }
        }
    }
}

fn normalize(value: f64, min: f64, max: f64) -> f64 {
    if min == max {
        return 0.5;
    }
    let span = max - min;
    if span.is_finite() {
        ((value - min) / span).clamp(0.0, 1.0)
    } else {
        // Halving before subtraction keeps opposite f64 extremes finite.
        ((value / 2.0 - min / 2.0) / (max / 2.0 - min / 2.0)).clamp(0.0, 1.0)
    }
}

fn render_line(values: &[f64], min: f64, max: f64, width: usize) -> String {
    let pixels = width * 2;
    let mut dots = vec![0u8; width];
    let mut previous = None;
    for x in 0..pixels {
        let at = x as f64 * (values.len() - 1) as f64 / (pixels - 1) as f64;
        let left = at.floor() as usize;
        let right = (left + 1).min(values.len() - 1);
        let fraction = at - left as f64;
        let height = normalize(values[left], min, max) * (1.0 - fraction)
            + normalize(values[right], min, max) * fraction;
        let y = 3 - (height * 3.0).round() as usize;
        let last: usize = previous.unwrap_or(y);
        for row in y.min(last)..=y.max(last) {
            let bit = [[0, 1, 2, 6], [3, 4, 5, 7]][x % 2][row];
            dots[x / 2] |= 1 << bit;
        }
        previous = Some(y);
    }
    dots.into_iter()
        .map(|bits| char::from_u32(0x2800 + bits as u32).unwrap())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bars_resize_and_clamp_without_changing_the_value() {
        let bar = Visualization::Bar {
            value: 0.5,
            max: 1.0,
        };
        assert_eq!(render(&bar, 0), "");
        assert_eq!(render(&bar, 1), "▌");
        assert_eq!(render(&bar, 4), "██  ");
        assert_eq!(render(&bar, 8), "████    ");
        assert_eq!(
            render(
                &Visualization::Bar {
                    value: -1.0,
                    max: 1.0
                },
                2
            ),
            "  "
        );
        assert_eq!(
            render(
                &Visualization::Bar {
                    value: 2.0,
                    max: 1.0
                },
                2
            ),
            "██"
        );
    }

    fn spark(values: &[f64], kind: SparklineKind, width: usize) -> String {
        render(
            &Visualization::Sparkline {
                values: values.to_vec(),
                kind,
                bounds: None,
            },
            width,
        )
    }

    #[test]
    fn columns_scale_and_keep_spikes_in_narrow_cells() {
        assert_eq!(spark(&[0.0, 1.0], SparklineKind::Column, 2), "▁█");
        assert_eq!(spark(&[0.0, 1.0], SparklineKind::Column, 4), "▁▁██");
        assert_eq!(spark(&[0.0, 9.0, 0.0], SparklineKind::Column, 1), "█");
        assert_eq!(spark(&[2.0, 2.0], SparklineKind::Column, 2), "▅▅");
        assert_eq!(
            spark(&[-f64::MAX, f64::MAX], SparklineKind::Column, 2),
            "▁█"
        );
    }

    #[test]
    fn winloss_shows_sign_and_zero() {
        assert_eq!(spark(&[-5.0, 0.0, 3.0], SparklineKind::WinLoss, 3), "▄─▀");
    }

    #[test]
    fn all_kinds_fit_zero_narrow_and_wide_cells() {
        for kind in [
            SparklineKind::Column,
            SparklineKind::Line,
            SparklineKind::WinLoss,
        ] {
            for values in [vec![1.0], vec![0.0, 1.0, -1.0], vec![0.0; 20]] {
                for width in [0, 1, 2, 10] {
                    assert_eq!(spark(&values, kind, width).chars().count(), width);
                }
            }
        }
        assert_eq!(spark(&[1.0], SparklineKind::Line, 1), "⠒");
    }

    #[test]
    fn explicit_bounds_clip_column_heights() {
        let chart = Visualization::Sparkline {
            values: vec![-10.0, 5.0, 20.0],
            kind: SparklineKind::Column,
            bounds: Some((0.0, 10.0)),
        };
        assert_eq!(render(&chart, 3), "▁▅█");
    }
}
