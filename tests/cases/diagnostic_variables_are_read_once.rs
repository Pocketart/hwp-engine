//! The layout asks for its `RHWP_*` diagnostic variables for each paragraph, line and page. Thus the
//! engine reads the environment one time and keeps the values in `src/diagnostics/env.rs`.
#![cfg(not(target_arch = "wasm32"))]

use std::path::{Path, PathBuf};
use std::process::Command;

/// These two files read a path one time for each process, or for a test.
const OTHER_READERS: [&str; 2] = ["native_webfonts.rs", "font_paths.rs"];

fn sources(folder: &Path, out: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            sources(&path, out);
        } else if path.extension().is_some_and(|kind| kind == "rs") {
            out.push(path);
        }
    }
}

#[test]
fn no_layout_code_reads_the_environment() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut files = Vec::new();
    for folder in ["renderer", "document_core", "model"] {
        sources(&root.join(folder), &mut files);
    }
    assert!(files.len() > 300, "{} files", files.len());
    let mut readers = Vec::new();
    for path in files {
        let name = path.file_name().unwrap().to_str().unwrap();
        if OTHER_READERS.contains(&name) {
            continue;
        }
        let text = std::fs::read_to_string(&path).unwrap();
        for (line, code) in text.lines().enumerate() {
            let code = code.split("//").next().unwrap();
            let reads = code.replace("diagnostics::env::", "");
            if ["env::var", "env::{", "use std::env"]
                .iter()
                .any(|read| reads.contains(read))
            {
                readers.push(format!("{}:{}", path.display(), line + 1));
            }
        }
    }
    assert!(
        readers.is_empty(),
        "ask src/diagnostics/env.rs instead: {readers:#?}"
    );
}

/// This test starts itself again, with and without a variable.
#[test]
fn a_variable_that_is_set_before_the_start_still_works() {
    const CHILD: &str = "RHWP_TEST_VARIABLE_CHILD";
    if std::env::var_os(CHILD).is_some() {
        let bytes = std::fs::read("samples/basic/BookReview.hwp").unwrap();
        let doc = rhwp::DocumentCore::from_bytes(&bytes).unwrap();
        doc.build_page_render_tree(0).unwrap();
        return;
    }
    let name = std::thread::current().name().unwrap().to_owned();
    let run = |debug: bool| {
        let mut child = Command::new(std::env::current_exe().unwrap());
        child
            .args([name.as_str(), "--exact", "--nocapture"])
            .env(CHILD, "1")
            .env_remove("RHWP_TABLE_DRIFT");
        if debug {
            child.env("RHWP_TABLE_DRIFT", "1");
        }
        let out = child.output().unwrap();
        assert!(out.status.success());
        String::from_utf8_lossy(&out.stderr).into_owned()
    };
    assert!(!run(false).contains("LAYOUT_Y:"));
    assert!(run(true).contains("LAYOUT_Y:"));
}
