#[test]
fn version_prints_the_manifest_version() {
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_yb"))
        .arg("--version")
        .output()
        .unwrap();
    assert!(out.status.success());
    assert_eq!(String::from_utf8_lossy(&out.stdout).trim(), "yb 0.0.0");
}
