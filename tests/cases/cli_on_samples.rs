//! The program `rhwp` run on sample documents: what it writes to stdout, and its exit code.
#![cfg(not(target_arch = "wasm32"))]

use serde_json::Value;
use std::path::PathBuf;
use std::process::{Command, Output};

fn run(args: &[&str]) -> Output {
    let program = std::env::var("CARGO_BIN_EXE_rhwp")
        .unwrap_or_else(|_| env!("CARGO_BIN_EXE_rhwp").to_string());
    Command::new(program)
        .args(args)
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .output()
        .expect("rhwp starts")
}

/// Runs `rhwp`, checks the exit code and gives back stdout.
fn stdout(args: &[&str], code: i32) -> String {
    let output = run(args);
    assert_eq!(
        output.status.code(),
        Some(code),
        "rhwp {}\n{}",
        args.join(" "),
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).expect("stdout is UTF-8")
}

fn json(args: &[&str]) -> Value {
    serde_json::from_str(&stdout(args, 0)).expect("stdout is JSON")
}

fn new_path(name: &str) -> PathBuf {
    std::env::temp_dir().join(format!("rhwp-on-samples-{}-{name}", std::process::id()))
}

const FORM: &str = "samples/form-01.hwp";
const NO_FIELDS: &str = "samples/hwp3-sample.hwp";

#[test]
fn export_text_gives_an_object() {
    assert!(json(&["export-text", FORM, "--json"]).is_object());
}

#[test]
fn a_search_in_the_capabilities_finds_the_commands_for_fields() {
    let found = stdout(&["capabilities", "--search", "누름틀"], 0);
    assert!(
        found.contains("fields") || found.contains("fill"),
        "{found}"
    );
}

#[test]
fn fields_lists_the_only_field_of_a_form() {
    let v = json(&["fields", FORM, "--json"]);
    assert_eq!(v["schemaVersion"], "1.0", "{v}");
    assert_eq!(v["fieldCount"], 1, "{v}");
    assert_eq!(v["fields"][0]["name"], "myMsg01", "{v}");
}

#[test]
fn a_document_without_fields_is_no_error() {
    let v = json(&["fields", NO_FIELDS, "--json"]);
    assert_eq!(v["fieldCount"], 0, "{v}");
}

#[test]
fn a_dry_run_fills_a_field_and_writes_no_file() {
    let out = new_path("dry.hwp");
    let v = json(&[
        "edit",
        "fill-fields",
        FORM,
        "--data",
        r#"{"myMsg01":"홍길동 귀하"}"#,
        "-o",
        out.to_str().unwrap(),
        "--dry-run",
        "--json",
    ]);
    assert_eq!(v["dryRun"], true, "{v}");
    assert_eq!(v["filledCount"], 1, "{v}");
    assert!(!out.exists(), "{}", out.display());
}

#[test]
fn a_table_of_data_without_rows_is_a_usage_error() {
    let csv = new_path("empty.csv");
    let folder = new_path("empty");
    std::fs::write(&csv, "성명,myMsg01\n").unwrap();
    std::fs::create_dir_all(&folder).unwrap();
    stdout(
        &[
            "batch",
            "fill",
            "--form",
            FORM,
            "--data",
            csv.to_str().unwrap(),
            "--out-dir",
            folder.to_str().unwrap(),
            "--json",
        ],
        2,
    );
    let _ = std::fs::remove_file(csv);
    let _ = std::fs::remove_dir_all(folder);
}

#[test]
fn a_document_looks_the_same_after_hwpx() {
    assert!(stdout(&["render-diff", FORM, "--via", "hwpx"], 0).contains("status: PASS"));
}

#[test]
fn a_document_looks_like_itself() {
    assert!(stdout(&["render-diff", FORM, FORM], 0).contains("status: PASS"));
}

#[test]
fn a_document_has_the_same_content_as_itself() {
    let v = json(&["ir-diff", NO_FIELDS, NO_FIELDS, "--json"]);
    assert_eq!(v["schemaVersion"], "1.0", "{v}");
    assert_eq!(v["identical"], true, "{v}");
    assert_eq!(v["diffCount"], 0, "{v}");
}

#[test]
fn render_diff_of_a_missing_file_is_an_error() {
    let code = run(&["render-diff", "samples/no-such-file.hwp"])
        .status
        .code();
    assert!(code == Some(1) || code == Some(2), "{code:?}");
}
