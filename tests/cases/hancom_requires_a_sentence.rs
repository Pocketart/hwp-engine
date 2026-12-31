//! Hancom permits the use of its format documents if one sentence is in the user interface, the manual, the help and the source.

use std::path::Path;
use std::process::Command;

#[test]
fn the_help_of_both_programs_has_the_sentence() {
    for program in [env!("CARGO_BIN_EXE_rhwp"), env!("CARGO_BIN_EXE_rhwp-q")] {
        let help = Command::new(program).arg("--help").output().unwrap();
        let text = String::from_utf8(help.stdout).unwrap();
        assert!(text.contains(rhwp::HANCOM_NOTICE), "{program}");
    }
}

#[test]
fn the_manuals_and_the_editor_have_the_sentence() {
    for file in [
        "README.md",
        "THIRD_PARTY_LICENSES.md",
        "npm/editor/README.md",
        "rhwp-studio/src/ui/credits.ts",
    ] {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(file);
        let text = std::fs::read_to_string(path).unwrap();
        assert!(text.contains(rhwp::HANCOM_NOTICE), "{file}");
    }
}
