use std::process::Command;

#[test]
fn the_published_crate_holds_only_what_builds_tests_and_documents_it() {
    let listed = Command::new(env!("CARGO"))
        .args(["package", "--list", "--allow-dirty", "--offline"])
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .output()
        .unwrap();
    assert!(
        listed.status.success(),
        "{}",
        String::from_utf8_lossy(&listed.stderr)
    );
    let listed = String::from_utf8(listed.stdout).unwrap();
    const KEPT: [&str; 4] = ["src/", "tests/", "assets/", "contrib/"];
    const FILES: [&str; 7] = [
        ".cargo_vcs_info.json",
        "Cargo.lock",
        "Cargo.toml",
        "Cargo.toml.orig",
        "CHANGELOG.md",
        "LICENSE",
        "README.md",
    ];
    for file in listed.lines() {
        assert!(
            FILES.contains(&file) || KEPT.iter().any(|dir| file.starts_with(dir)),
            "{file} is published"
        );
    }
    for needed in ["README.md", "tests/cli.rs", "contrib/prayer-times.service"] {
        assert!(listed.lines().any(|file| file == needed), "no {needed}");
    }
}
