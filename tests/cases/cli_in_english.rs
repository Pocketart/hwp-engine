//! The command line prints English. `RHWP_LANG=ko` prints the texts of rhwp, which its tests read.

use std::process::{Command, Output};

/// Runs the program as a person does, without the variable of `.cargo/config.toml`.
fn run(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_rhwp"))
        .args(args)
        .env_remove("RHWP_LANG")
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .output()
        .expect("rhwp runs")
}

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

/// The lines with Korean text. The names of two fonts are correct, and Hancom requires one sentence in Korean.
fn korean_lines(text: &str) -> Vec<String> {
    text.lines()
        .filter(|line| {
            line.replace("HY견명조", "")
                .replace("함초롬바탕", "")
                .replace(rhwp::HANCOM_NOTICE, "")
                .chars()
                .any(|letter| ('가'..='힣').contains(&letter))
        })
        .map(str::to_string)
        .collect()
}

/// The names of the commands in a help text: two or six spaces, then the name.
fn commands(help: &str, indent: &str) -> Vec<String> {
    help.lines()
        .filter_map(|line| line.strip_prefix(indent))
        .filter(|line| line.starts_with(|letter: char| letter.is_ascii_lowercase()))
        .filter_map(|line| line.split_whitespace().next())
        .filter(|name| *name != "rhwp")
        .map(str::to_string)
        .collect()
}

#[test]
fn the_help_of_each_command_is_in_english() {
    let root = stdout(&run(&["--help"]));
    let mut pages = vec![(String::new(), root.clone())];
    for name in commands(&root, "  ") {
        let page = stdout(&run(&[&name, "--help"]));
        if name == "edit" || name == "inspect" {
            for sub in commands(&page, "      ") {
                pages.push((
                    format!("{name} {sub}"),
                    stdout(&run(&[&name, &sub, "--help"])),
                ));
            }
        }
        pages.push((name, page));
    }
    assert!(pages.len() > 150, "only {} help pages", pages.len());
    let korean: Vec<_> = pages
        .iter()
        .flat_map(|(name, page)| {
            korean_lines(page)
                .into_iter()
                .map(move |line| format!("{name}: {line}"))
        })
        .collect();
    assert!(
        korean.is_empty(),
        "add these texts to src/english.txt:\n{}",
        korean.join("\n")
    );
}

#[test]
fn frequent_errors_are_in_english_and_keep_their_exit_code() {
    for (args, code, expected) in [
        (&["info"][..], 2, "Error: Give the path of the document."),
        (
            &["info", "no-such-file.hwp"][..],
            1,
            "Error: Cannot read the file no-such-file.hwp",
        ),
        (
            &["no-such-command"][..],
            2,
            "Error: Unknown command: no-such-command",
        ),
        (
            &["export-svg", "samples/exam_kor.hwp", "-p", "999"][..],
            2,
            "Error: The page number is out of range (0 to 19)",
        ),
    ] {
        let output = run(args);
        let text = String::from_utf8_lossy(&output.stderr);
        assert!(text.contains(expected), "{args:?} printed: {text}");
        assert_eq!(output.status.code(), Some(code), "{args:?}: {text}");
    }
}

#[test]
fn the_text_of_a_document_is_never_translated() {
    for args in [
        &["export-text", "samples/exam_kor.hwp", "--json"][..],
        &["info", "samples/exam_kor.hwp", "--json"][..],
        &["search", "samples/exam_kor.hwp", "문항", "--json"][..],
        &["capabilities"][..],
    ] {
        let english = run(args);
        let korean = Command::new(env!("CARGO_BIN_EXE_rhwp"))
            .args(args)
            .env("RHWP_LANG", "ko")
            .current_dir(env!("CARGO_MANIFEST_DIR"))
            .output()
            .expect("rhwp runs");
        assert!(english.status.success(), "{args:?}");
        assert!(!english.stdout.is_empty(), "{args:?}");
        assert!(english.stdout == korean.stdout, "{args:?} differs");
    }
}
