use crate::formula::ast::Expr;
use crate::formula::eval::eval_expr_at;
use crate::model::{CellError, CellPos, CellValue, Sheet};
use crate::visual::{SparklineKind, Visualization};

/// Receives every argument already evaluated, with ranges flattened into
/// their individual cell values.
pub type EagerFn = fn(&[CellValue]) -> CellValue;

/// Receives the unevaluated argument expressions, so it can decide which
/// arguments to evaluate (e.g. short-circuiting `IF`). The final argument is
/// the home position used to resolve relative references in cached expressions.
pub type LazyFn = fn(&[Expr], &Sheet, CellPos) -> CellValue;

#[derive(Debug, Clone, Copy)]
pub enum BuiltIn {
    Eager(EagerFn),
    Lazy(LazyFn),
}

/// Name-indexed table of formula functions. To add a function, register it
/// in [`BUILTINS`] and add a matching `HelpEntry` to `FORMULA_ENTRIES`.
pub struct FunctionRegistry {
    functions: &'static [(&'static str, BuiltIn)],
}

impl FunctionRegistry {
    /// Look up a function by name (case-insensitive).
    pub fn get(&self, name: &str) -> Option<BuiltIn> {
        self.functions
            .iter()
            .find(|(n, _)| n.eq_ignore_ascii_case(name))
            .map(|(_, f)| *f)
    }

    /// Registered function names, in their canonical upper-case spelling.
    pub fn names(&self) -> impl Iterator<Item = &'static str> + '_ {
        self.functions.iter().map(|(n, _)| *n)
    }
}

pub static BUILTINS: FunctionRegistry = FunctionRegistry {
    functions: &[
        ("SUM", BuiltIn::Eager(fn_sum)),
        ("AVERAGE", BuiltIn::Eager(fn_average)),
        ("COUNT", BuiltIn::Eager(fn_count)),
        ("MIN", BuiltIn::Eager(fn_min)),
        ("MAX", BuiltIn::Eager(fn_max)),
        ("ROUND", BuiltIn::Eager(fn_round)),
        ("IF", BuiltIn::Lazy(fn_if_at)),
        ("BAR", BuiltIn::Eager(fn_bar)),
        ("SPARKLINE", BuiltIn::Lazy(fn_sparkline)),
    ],
};

fn collect_numbers(values: &[CellValue]) -> Result<Vec<f64>, CellError> {
    let mut nums = Vec::new();
    for v in values {
        match v {
            CellValue::Number(n) => nums.push(*n),
            CellValue::Error(e) => return Err(e.clone()),
            CellValue::Empty => {}
            CellValue::Text(_) => {}
            CellValue::Bool(_) => {}
            CellValue::Visual(_) => {}
        }
    }
    Ok(nums)
}

/// Neumaier's improved Kahan compensated summation.
///
/// Unlike naive accumulation, it captures the rounding error lost when a
/// large and a small value are added, so it handles catastrophic cancellation
/// (e.g. `[1e16, 1.0, -1e16]`) and long sequences of small floats correctly.
fn neumaier_sum(nums: &[f64]) -> f64 {
    let mut sum = 0.0f64;
    let mut c = 0.0f64;
    for &x in nums {
        let t = sum + x;
        c += if sum.abs() >= x.abs() {
            (sum - t) + x
        } else {
            (x - t) + sum
        };
        sum = t;
    }
    sum + c
}

pub fn fn_sum(values: &[CellValue]) -> CellValue {
    match collect_numbers(values) {
        Ok(nums) => CellValue::Number(neumaier_sum(&nums)),
        Err(e) => CellValue::Error(e),
    }
}

pub fn fn_average(values: &[CellValue]) -> CellValue {
    match collect_numbers(values) {
        Ok(nums) if nums.is_empty() => CellValue::Error(CellError::DivZero),
        // Reuse the compensated sum so the mean inherits its accuracy;
        // a naive sum/n approach has the same catastrophic-cancellation
        // problem when individual values are very large.
        Ok(nums) => CellValue::Number(neumaier_sum(&nums) / nums.len() as f64),
        Err(e) => CellValue::Error(e),
    }
}

pub fn fn_count(values: &[CellValue]) -> CellValue {
    match collect_numbers(values) {
        Ok(nums) => CellValue::Number(nums.len() as f64),
        Err(e) => CellValue::Error(e),
    }
}

pub fn fn_min(values: &[CellValue]) -> CellValue {
    match collect_numbers(values) {
        Ok(nums) if nums.is_empty() => CellValue::Number(0.0),
        Ok(nums) => CellValue::Number(nums.iter().cloned().fold(f64::INFINITY, f64::min)),
        Err(e) => CellValue::Error(e),
    }
}

pub fn fn_max(values: &[CellValue]) -> CellValue {
    match collect_numbers(values) {
        Ok(nums) if nums.is_empty() => CellValue::Number(0.0),
        Ok(nums) => CellValue::Number(nums.iter().cloned().fold(f64::NEG_INFINITY, f64::max)),
        Err(e) => CellValue::Error(e),
    }
}

/// `IF(condition, then, else)` — only the selected branch is evaluated.
pub fn fn_if(args: &[Expr], sheet: &Sheet) -> CellValue {
    fn_if_at(args, sheet, (0, 0))
}

fn fn_if_at(args: &[Expr], sheet: &Sheet, home: CellPos) -> CellValue {
    let [cond, then, otherwise] = args else {
        return CellValue::Error(CellError::Value);
    };
    let take_then = match eval_expr_at(cond, sheet, home) {
        CellValue::Bool(b) => b,
        CellValue::Number(n) => n != 0.0,
        CellValue::Error(e) => return CellValue::Error(e),
        _ => return CellValue::Error(CellError::Value),
    };
    eval_expr_at(if take_then { then } else { otherwise }, sheet, home)
}

/// `ROUND(number, [digits])` — rounds half away from zero, like Excel.
/// Negative `digits` round to the left of the decimal point.
pub fn fn_round(args: &[CellValue]) -> CellValue {
    let (n, digits) = match args {
        [CellValue::Number(n)] => (*n, 0.0),
        [CellValue::Number(n), CellValue::Number(d)] => (*n, d.trunc()),
        [CellValue::Error(e), ..] | [_, CellValue::Error(e)] => return CellValue::Error(e.clone()),
        _ => return CellValue::Error(CellError::Value),
    };
    let factor = 10f64.powi(digits as i32);
    CellValue::Number((n * factor).round() / factor)
}

/// `BAR(value, [max])` — a width-independent horizontal bar.
pub fn fn_bar(args: &[CellValue]) -> CellValue {
    if let Some(CellValue::Error(e)) = args.iter().find(|v| matches!(v, CellValue::Error(_))) {
        return CellValue::Error(e.clone());
    }
    let (value, max) = match args {
        [CellValue::Number(value)] => (*value, 1.0),
        [CellValue::Number(value), CellValue::Number(max)] => (*value, *max),
        _ => return CellValue::Error(CellError::Value),
    };
    if !value.is_finite() || !max.is_finite() || max <= 0.0 {
        return CellValue::Error(CellError::Value);
    }
    CellValue::Visual(Visualization::Bar { value, max })
}

/// `SPARKLINE(data, [kind], [min, max])` — keep options out of range flattening.
pub fn fn_sparkline(args: &[Expr], sheet: &Sheet, home: CellPos) -> CellValue {
    use crate::formula::eval::eval_args_flat;

    if !matches!(args.len(), 1 | 2 | 4) {
        return CellValue::Error(CellError::Value);
    }
    let kind = if args.len() >= 2 {
        match eval_expr_at(&args[1], sheet, home) {
            CellValue::Text(name) => match SparklineKind::parse(&name) {
                Some(kind) => kind,
                None => return CellValue::Error(CellError::Value),
            },
            CellValue::Error(e) => return CellValue::Error(e),
            _ => return CellValue::Error(CellError::Value),
        }
    } else {
        SparklineKind::Column
    };
    let bounds = if args.len() == 4 {
        let min = eval_expr_at(&args[2], sheet, home);
        let max = eval_expr_at(&args[3], sheet, home);
        match (min, max) {
            (CellValue::Number(min), CellValue::Number(max))
                if min.is_finite()
                    && max.is_finite()
                    && min < max
                    && kind != SparklineKind::WinLoss =>
            {
                Some((min, max))
            }
            (CellValue::Error(e), _) | (_, CellValue::Error(e)) => return CellValue::Error(e),
            _ => return CellValue::Error(CellError::Value),
        }
    } else {
        None
    };
    let values = match eval_args_flat(&args[..1], sheet, home).and_then(|v| collect_numbers(&v)) {
        Ok(values) if !values.is_empty() && values.iter().all(|n| n.is_finite()) => values,
        Ok(_) => return CellValue::Error(CellError::Value),
        Err(e) => return CellValue::Error(e),
    };
    CellValue::Visual(Visualization::Sparkline {
        values,
        kind,
        bounds,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::formula::parser;
    use crate::help::{entries::FORMULA_ENTRIES, HelpRegistry};

    #[test]
    fn registry_lookup_is_case_insensitive() {
        assert!(matches!(BUILTINS.get("SUM"), Some(BuiltIn::Eager(_))));
        assert!(matches!(BUILTINS.get("sum"), Some(BuiltIn::Eager(_))));
        assert!(matches!(BUILTINS.get("If"), Some(BuiltIn::Lazy(_))));
        assert!(BUILTINS.get("FOO").is_none());
    }

    #[test]
    fn registry_names_are_unique_and_uppercase() {
        let names: Vec<_> = BUILTINS.names().collect();
        for (i, name) in names.iter().enumerate() {
            assert_eq!(*name, name.to_uppercase(), "{name} is not upper-case");
            assert!(!names[i + 1..].contains(name), "{name} registered twice");
        }
    }

    #[test]
    fn every_registered_function_has_help() {
        let help = HelpRegistry::new();
        for name in BUILTINS.names() {
            assert!(help.find(name).is_some(), "missing HelpEntry for {name}");
        }
    }

    #[test]
    fn every_documented_function_is_registered() {
        let function_tags = FORMULA_ENTRIES
            .iter()
            .flat_map(|e| e.tags.iter())
            .filter(|t| t.chars().all(|c| c.is_ascii_uppercase()));
        for tag in function_tags {
            assert!(BUILTINS.get(tag).is_some(), "{tag} documented but missing");
        }
    }

    fn call_if(formula: &str) -> CellValue {
        let Ok(Expr::FnCall { args, .. }) = parser::parse(formula) else {
            panic!("{formula} did not parse to a function call");
        };
        fn_if(&args, &Sheet::new())
    }

    #[test]
    fn if_evaluates_only_the_selected_branch() {
        assert_eq!(call_if("IF(TRUE, 1, 1/0)"), num(1.0));
        assert_eq!(call_if("IF(0, 1/0, 2)"), num(2.0));
        assert_eq!(
            call_if("IF(1/0, 1, 2)"),
            CellValue::Error(CellError::DivZero)
        );
        assert_eq!(
            call_if("IF(\"x\", 1, 2)"),
            CellValue::Error(CellError::Value)
        );
        assert_eq!(call_if("IF(TRUE, 1)"), CellValue::Error(CellError::Value));
    }

    #[test]
    fn round_matches_excel_semantics() {
        assert_eq!(fn_round(&[num(2.5)]), num(3.0));
        assert_eq!(fn_round(&[num(-2.5)]), num(-3.0));
        assert_eq!(fn_round(&[num(1.23456), num(2.0)]), num(1.23));
        assert_eq!(fn_round(&[num(1234.5), num(-2.0)]), num(1200.0));
        assert_eq!(
            fn_round(&[num(1.0), num(2.0), num(3.0)]),
            CellValue::Error(CellError::Value)
        );
        assert_eq!(
            fn_round(&[CellValue::Text("x".into())]),
            CellValue::Error(CellError::Value)
        );
        assert_eq!(
            fn_round(&[CellValue::Error(CellError::DivZero)]),
            CellValue::Error(CellError::DivZero)
        );
    }

    fn num(n: f64) -> CellValue {
        CellValue::Number(n)
    }

    #[test]
    fn min_empty_returns_zero() {
        assert_eq!(fn_min(&[]), num(0.0));
        assert_eq!(
            fn_min(&[CellValue::Text("text".into()), CellValue::Empty]),
            num(0.0)
        );
    }

    #[test]
    fn max_empty_returns_zero() {
        assert_eq!(fn_max(&[]), num(0.0));
        assert_eq!(
            fn_max(&[CellValue::Text("text".into()), CellValue::Empty]),
            num(0.0)
        );
    }

    #[test]
    fn count_skips_text_and_empty() {
        assert_eq!(
            fn_count(&[
                num(0.0),
                CellValue::Text("42".into()),
                CellValue::Empty,
                num(-3.0),
                CellValue::Text("text".into()),
            ]),
            num(2.0)
        );
        assert_eq!(fn_count(&[]), num(0.0));
        assert_eq!(
            fn_count(&[CellValue::Text("42".into()), CellValue::Empty]),
            num(0.0)
        );
    }

    fn extract_number(v: CellValue) -> f64 {
        match v {
            CellValue::Number(n) => n,
            other => panic!("expected Number, got {:?}", other),
        }
    }

    // SUM: catastrophic cancellation — naive accumulation loses 1.0 entirely
    // because 1e16 + 1.0 rounds to 1e16 in f64.
    #[test]
    fn sum_catastrophic_cancellation_is_accurate() {
        let values = vec![num(1e16), num(1.0), num(-1e16)];
        assert_eq!(fn_sum(&values), CellValue::Number(1.0));
    }

    // SUM: long sequence — 10_000 × 0.1; the tight tolerance (1e-10)
    // catches naive per-step drift that Neumaier summation avoids.
    #[test]
    fn sum_long_sequence_of_small_floats_is_accurate() {
        let values: Vec<CellValue> = std::iter::repeat_n(num(0.1), 10_000).collect();
        let result = extract_number(fn_sum(&values));
        assert!(
            (result - 1000.0).abs() < 1e-10,
            "SUM error too large: |{result} - 1000| = {}",
            (result - 1000.0).abs()
        );
    }

    // AVERAGE: catastrophic cancellation — naive sum = 0.0, so naive mean = 0.0
    // instead of the correct 1/3.
    #[test]
    fn average_catastrophic_cancellation_is_accurate() {
        let values = vec![num(1e16), num(1.0), num(-1e16)];
        let result = extract_number(fn_average(&values));
        let expected = 1.0 / 3.0;
        assert!(
            (result - expected).abs() < 1e-10,
            "AVERAGE catastrophic error: |{result} - {expected}| = {}",
            (result - expected).abs()
        );
    }

    // AVERAGE: long sequence — compensated sum/n stays accurate without
    // accumulating intermediate drift.
    #[test]
    fn average_long_sequence_of_small_floats_is_accurate() {
        let values: Vec<CellValue> = std::iter::repeat_n(num(0.1), 10_000).collect();
        let result = extract_number(fn_average(&values));
        assert!(
            (result - 0.1).abs() < 1e-14,
            "AVERAGE error too large: |{result} - 0.1| = {}",
            (result - 0.1).abs()
        );
    }
}
