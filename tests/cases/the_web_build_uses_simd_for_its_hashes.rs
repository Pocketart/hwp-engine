//! The web build needs SIMD in two places: the target feature in both build scripts, and the feature
//! of blake3 in Cargo.toml. One without the other is slow, or stops in a browser without SIMD.

fn read(path: &str) -> String {
    std::fs::read_to_string(path).unwrap()
}

#[test]
fn both_build_scripts_switch_on_simd_and_can_switch_it_off() {
    for script in [
        "scripts/wasm-pack-locked.sh",
        "scripts/wasm-pack-locked.ps1",
    ] {
        let script = read(script);
        assert!(script.contains("-C target-feature=+simd128"));
        assert!(script.contains("RHWP_WASM_SIMD"));
    }
}

#[test]
fn blake3_uses_simd_only_together_with_the_target_feature() {
    let manifest = read("Cargo.toml");
    let section =
        r#"[target.'cfg(all(target_arch = "wasm32", target_feature = "simd128"))'.dependencies]"#;
    let (before, after) = manifest.split_once(section).unwrap();
    assert!(after
        .trim_start()
        .starts_with(r#"blake3 = { version = "1", features = ["wasm32_simd"] }"#));
    assert!(!before.contains("wasm32_simd"));
    assert_eq!(manifest.matches(r#"features = ["wasm32_simd"]"#).count(), 1);
}
