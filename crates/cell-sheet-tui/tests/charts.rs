use std::process::Command;

#[test]
fn chart_example_is_valid_and_headless_output_contains_data_not_glyphs() {
    let example = concat!(env!("CARGO_MANIFEST_DIR"), "/../../examples/charts.cell");
    let output = Command::new(env!("CARGO_BIN_EXE_cell"))
        .args([example, "--read", "F2:I4"])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        "90\t10;35;60;90\t10;35;60;90\t10;35;60;90\n\
         25\t50;-20;0;25\t50;-20;0;25\t50;-20;0;25\n\
         50\t50;50;50;50\t50;50;50;50\t50;50;50;50\n"
    );
}
