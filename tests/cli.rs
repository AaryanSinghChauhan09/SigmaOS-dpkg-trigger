use std::process::Command;

fn bin() -> Command {
    Command::new(env!("CARGO_BIN_EXE_dpkg-trigger"))
}

fn sandbox() -> (tempfile::TempDir, std::path::PathBuf) {
    let d = tempfile::tempdir().unwrap();
    let t = d.path().join("root/var/lib/dpkg/triggers");
    std::fs::create_dir_all(&t).unwrap();
    std::fs::write(t.join("Unincorp"), "").unwrap();
    let root = d.path().join("root");
    (d, root)
}

fn unincorp(root: &std::path::Path) -> String {
    std::fs::read_to_string(root.join("var/lib/dpkg/triggers/Unincorp")).unwrap()
}

#[test]
fn await_records_trigger_line() {
    let (_t, root) = sandbox();
    let r = root.to_str().unwrap();
    // Arrange + Act + Assert
    let out = bin()
        .args(["--root", r, "--by-package", "pkg", "--await", "trig"])
        .output()
        .unwrap();
    assert!(out.status.success());
    assert_eq!(unincorp(&root), "trig pkg\n");
}

#[test]
fn no_await_records_dash_and_merge_prepends() {
    let (_t, root) = sandbox();
    let r = root.to_str().unwrap();
    bin()
        .args(["--root", r, "--by-package", "a", "--await", "t"])
        .output()
        .unwrap();
    bin()
        .args(["--root", r, "--by-package", "b", "--await", "t"])
        .output()
        .unwrap();
    // newest party prepended
    assert_eq!(unincorp(&root), "t b a\n");
    bin()
        .args(["--root", r, "--by-package", "a", "--no-await", "t"])
        .output()
        .unwrap();
    assert_eq!(unincorp(&root), "t - b a\n");
    // dedup: same party not added twice
    bin()
        .args(["--root", r, "--by-package", "b", "--await", "t"])
        .output()
        .unwrap();
    assert_eq!(unincorp(&root), "t - b a\n");
}

#[test]
fn validation_errors() {
    let (_t, root) = sandbox();
    let r = root.to_str().unwrap();
    // missing awaiter
    let out = bin().args(["--root", r, "--await", "t"]).output().unwrap();
    assert_eq!(out.status.code(), Some(2));
    assert!(String::from_utf8(out.stderr)
        .unwrap()
        .contains("must be called from a maintainer script"));
    // bad package name
    let out = bin()
        .args(["--root", r, "--by-package", "bad pkg", "--await", "t"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(2));
    assert!(String::from_utf8(out.stderr)
        .unwrap()
        .contains("illegal awaited package name"));
    // bad trigger name
    let out = bin()
        .args(["--root", r, "--by-package", "p", "--await", "has space"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(2));
    assert!(String::from_utf8(out.stderr)
        .unwrap()
        .contains("invalid trigger name"));
}

#[test]
fn check_supported_and_missing_unincorp() {
    let (_t, root) = sandbox();
    let r = root.to_str().unwrap();
    // Unincorp exists → rc 0
    let out = bin()
        .args(["--root", r, "--check-supported"])
        .output()
        .unwrap();
    assert!(out.status.success());
    // remove Unincorp → rc 1 + message
    std::fs::remove_file(root.join("var/lib/dpkg/triggers/Unincorp")).unwrap();
    let out = bin()
        .args(["--root", r, "--check-supported"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1));
    assert!(String::from_utf8(out.stderr)
        .unwrap()
        .contains("trigger records not yet in existence"));
    // activation with missing Unincorp → silent no-op rc 0
    let out = bin()
        .args(["--root", r, "--by-package", "p", "--await", "t"])
        .output()
        .unwrap();
    assert!(out.status.success());
    assert!(!root.join("var/lib/dpkg/triggers/Unincorp").exists());
}
