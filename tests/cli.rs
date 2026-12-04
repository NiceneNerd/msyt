use std::{fs, path::PathBuf, process::Command};

struct TestDir(PathBuf);

impl Drop for TestDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn direct_file_output_and_roundtrip_work() {
    let root = TestDir(std::env::temp_dir().join(format!("msyt-cli-{}", std::process::id())));
    fs::create_dir_all(&root.0).unwrap();
    let source = root.0.join("source.msyt");
    fs::write(
        &source,
        "group_count: 3\natr1_unknown: 4\nentries:\n  Talk_01:\n    attributes: NPC_GodVoice\n    contents:\n      - !text Hello, 世界 😀\n",
    )
    .unwrap();
    let output = root.0.join("output");
    let binary = output.join("source.msbt");

    let status = Command::new(env!("CARGO_BIN_EXE_msyt"))
        .args(["create", "--platform", "switch", "--output"])
        .arg(&output)
        .arg(&source)
        .status()
        .unwrap();
    assert!(status.success());
    assert!(binary.exists());

    let status = Command::new(env!("CARGO_BIN_EXE_msyt"))
        .arg("export")
        .arg(&binary)
        .status()
        .unwrap();
    assert!(status.success());
    let exported = output.join("source.msyt");
    assert!(exported.exists());

    let original = fs::read(&binary).unwrap();
    let status = Command::new(env!("CARGO_BIN_EXE_msyt"))
        .arg("import")
        .arg(&exported)
        .status()
        .unwrap();
    assert!(status.success());
    assert_eq!(fs::read(&binary).unwrap(), original);
    assert_eq!(fs::read(output.join("source.msbt.bak")).unwrap(), original);
}
