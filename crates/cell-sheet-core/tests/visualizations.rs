use cell_sheet_core::engine::SheetEngine;
use cell_sheet_core::formula::{adjust::adjust_formula, deps::DepGraph, eval::evaluate};
use cell_sheet_core::io::{cell_format, csv};
use cell_sheet_core::model::{CellError, CellValue, Sheet};
use cell_sheet_core::visual::{SparklineKind, Visualization};

fn eval(formula: &str) -> CellValue {
    evaluate(formula, &Sheet::new())
}

#[test]
fn bars_preserve_unclamped_data_and_validate_arguments() {
    for (formula, value, max) in [
        ("BAR(0.5)", 0.5, 1.0),
        ("bar(-2,10)", -2.0, 10.0),
        ("BAR(20,10)", 20.0, 10.0),
    ] {
        assert_eq!(
            eval(formula),
            CellValue::Visual(Visualization::Bar { value, max })
        );
    }
    for formula in [
        "BAR()",
        "BAR(1,2,3)",
        "BAR(1,0)",
        "BAR(1,-1)",
        "BAR(1,\"x\")",
        "BAR(TRUE)",
    ] {
        assert_eq!(
            eval(formula),
            CellValue::Error(CellError::Value),
            "{formula}"
        );
    }
    assert_eq!(eval("BAR(1/0)"), CellValue::Error(CellError::DivZero));
    assert_eq!(eval("BAR(1,1/0)"), CellValue::Error(CellError::DivZero));
}

#[test]
fn sparklines_support_multiple_kinds_and_explicit_scales() {
    let mut sheet = Sheet::new();
    for (pos, raw) in [
        ((0, 0), "3"),
        ((0, 1), "label"),
        ((1, 0), "-1"),
        ((1, 1), "5"),
    ] {
        sheet.set_cell(pos, raw);
    }
    for (kind, name) in [
        (SparklineKind::Column, "column"),
        (SparklineKind::Line, "LiNe"),
        (SparklineKind::WinLoss, "winloss"),
    ] {
        assert_eq!(
            evaluate(&format!("SPARKLINE(A1:B2,\"{name}\")"), &sheet),
            CellValue::Visual(Visualization::Sparkline {
                values: vec![3.0, -1.0, 5.0],
                kind,
                bounds: None,
            })
        );
    }
    assert_eq!(
        evaluate("SPARKLINE(B2:A1)", &sheet),
        evaluate("SPARKLINE(A1:B2,\"column\")", &sheet)
    );
    assert_eq!(
        eval("SPARKLINE(2+3,\"line\",0,10)"),
        CellValue::Visual(Visualization::Sparkline {
            values: vec![5.0],
            kind: SparklineKind::Line,
            bounds: Some((0.0, 10.0)),
        })
    );
}

#[test]
fn invalid_sparklines_report_errors_instead_of_silently_drawing_nothing() {
    for formula in [
        "SPARKLINE()",
        "SPARKLINE(A1:A2)",
        "SPARKLINE(\"x\")",
        "SPARKLINE(TRUE)",
        "SPARKLINE(1,\"pie\")",
        "SPARKLINE(1,2)",
        "SPARKLINE(1,\"line\",0)",
        "SPARKLINE(1,\"line\",0,0)",
        "SPARKLINE(1,\"line\",2,1)",
        "SPARKLINE(1,\"winloss\",0,1)",
        "SPARKLINE(A1:XFD1048576)",
    ] {
        assert_eq!(
            eval(formula),
            CellValue::Error(CellError::Value),
            "{formula}"
        );
    }
    for formula in [
        "SPARKLINE(1/0)",
        "SPARKLINE(1,1/0)",
        "SPARKLINE(1,\"line\",0,1/0)",
    ] {
        assert_eq!(
            eval(formula),
            CellValue::Error(CellError::DivZero),
            "{formula}"
        );
    }
    let mut sheet = Sheet::new();
    for raw in ["NaN", "inf", "-inf"] {
        sheet.set_cell((0, 0), raw);
        for formula in [
            "SPARKLINE(A1:A2)",
            "BAR(A1)",
            "BAR(1,A1)",
            "SPARKLINE(1,\"line\",0,A1)",
        ] {
            assert_eq!(
                evaluate(formula, &sheet),
                CellValue::Error(CellError::Value),
                "{raw}: {formula}"
            );
        }
    }
    sheet.cells.get_mut(&(0, 0)).unwrap().value = CellValue::Error(CellError::Ref);
    assert_eq!(
        evaluate("SPARKLINE(A1:A2)", &sheet),
        CellValue::Error(CellError::Ref)
    );
}

#[test]
fn copied_sparklines_with_shared_structure_read_their_own_rows() {
    let mut sheet = Sheet::new();
    let mut deps = DepGraph::new();
    let mut engine = SheetEngine::new(&mut sheet, &mut deps);
    for (pos, raw) in [((0, 0), "1"), ((0, 1), "2"), ((1, 0), "3"), ((1, 1), "4")] {
        engine.set_cell_raw(pos, raw);
    }
    engine.set_cell_raw((0, 2), "=SPARKLINE(A1:B1,\"line\",0,A1+9)");
    engine.set_cell_raw((1, 2), "=SPARKLINE(A2:B2,\"line\",0,A2+9)");
    engine.recalculate();
    assert_eq!(
        sheet.get_cell((1, 2)).unwrap().value,
        CellValue::Visual(Visualization::Sparkline {
            values: vec![3.0, 4.0],
            kind: SparklineKind::Line,
            bounds: Some((0.0, 12.0)),
        })
    );
}

#[test]
fn visual_values_are_not_accidentally_used_as_numbers() {
    assert_eq!(eval("BAR(1)+1"), CellValue::Error(CellError::Value));
    assert_eq!(eval("ROUND(BAR(1))"), CellValue::Error(CellError::Value));
    assert_eq!(eval("SUM(BAR(1),2)"), CellValue::Number(2.0));
    assert_eq!(eval("COUNT(SPARKLINE(1))"), CellValue::Number(0.0));
    assert_eq!(eval("IF(TRUE,BAR(0.5),1/0)"), eval("BAR(0.5)"));
    assert_eq!(eval("BAR(1)=BAR(1)"), CellValue::Bool(true));
    assert_eq!(eval("BAR(1)=1"), CellValue::Bool(false));
}

#[test]
fn charts_recalculate_copy_with_relative_references_and_roundtrip() {
    let mut sheet = Sheet::new();
    let mut deps = DepGraph::new();
    {
        let mut engine = SheetEngine::new(&mut sheet, &mut deps);
        engine.set_cell_raw((0, 0), "2");
        engine.set_cell_raw((1, 0), "4");
        engine.set_cell_raw((0, 1), "=BAR(A1,10)");
        engine.set_cell_raw((0, 2), "=SPARKLINE(A1:A2,\"line\",0,10)");
        engine.set_cell_raw((0, 3), "=B1");
        engine.recalculate();
    }
    let copied = adjust_formula(&sheet.get_cell((0, 1)).unwrap().raw, 1, 0);
    assert_eq!(copied, "=BAR(A2,10)");
    SheetEngine::new(&mut sheet, &mut deps).set_cell_raw_and_recalculate((1, 1), &copied);
    SheetEngine::new(&mut sheet, &mut deps).set_cell_raw_and_recalculate((0, 0), "6");
    assert_eq!(sheet.get_cell((0, 1)).unwrap().value.to_string(), "6");
    assert_eq!(sheet.get_cell((1, 1)).unwrap().value.to_string(), "4");
    assert_eq!(sheet.get_cell((0, 2)).unwrap().value.to_string(), "6;4");
    assert_eq!(
        sheet.get_cell((0, 3)).unwrap().value,
        sheet.get_cell((0, 1)).unwrap().value
    );

    sheet.col_widths = vec![10, 15, 20];
    let mut native = Vec::new();
    cell_format::write_cell_format(&sheet, &mut native).unwrap();
    let mut loaded = cell_format::read_cell_format(native.as_slice()).unwrap();
    SheetEngine::new(&mut loaded, &mut DepGraph::new()).rebuild_formulas_and_recalculate();
    for (pos, cell) in &sheet.cells {
        assert_eq!(loaded.get_cell(*pos).unwrap().raw, cell.raw);
        assert_eq!(loaded.get_cell(*pos).unwrap().value, cell.value);
    }
    assert_eq!(loaded.col_widths, sheet.col_widths);
    for delimiter in *b",\t;" {
        let mut output = Vec::new();
        csv::write_csv(&sheet, &mut output, delimiter).unwrap();
        let flattened = csv::read_csv(output.as_slice(), delimiter).unwrap();
        assert_eq!(flattened.get_cell((0, 1)).unwrap().raw, "6");
        assert_eq!(flattened.get_cell((0, 2)).unwrap().raw, "6;4");
        assert!(!String::from_utf8(output).unwrap().contains('█'));
    }
}
