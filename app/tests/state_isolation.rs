//! The shared `etch()` launcher must keep every test's state and backups out of
//! the operator's real data directory.
use std::fs;
use std::path::{Path, PathBuf};
use tempfile::tempdir;
use utils::etch;

mod utils;

/// Every file named `state.yaml` or below a `backups` directory under `root`.
fn state_files(root: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let Ok(entries) = fs::read_dir(root) else {
        return found;
    };
    for entry in entries {
        let path = entry.unwrap().path();
        if path.is_dir() {
            if path.ends_with("etch/backups") {
                found.push(path.clone());
            }
            found.extend(state_files(&path));
        } else if path.ends_with("state.yaml") {
            found.push(path);
        }
    }
    found
}

/// Write a manifest that replaces an existing file, so `apply` both records
/// state and stashes a backup of the old content.
fn write_replacing_manifest(dir: &Path) -> PathBuf {
    let dst = dir.join("dst.txt");
    fs::write(dir.join("src.txt"), "new").unwrap();
    fs::write(&dst, "old").unwrap();
    fs::write(
        dir.join("test.yaml"),
        format!(
            "actions:\n  - action: file.copy\n    from: {}\n    to: {}\n",
            dir.join("src.txt").display(),
            dst.display()
        ),
    )
    .unwrap();
    dst
}

#[test]
fn launcher_keeps_state_and_backups_out_of_home() {
    let dir = tempdir().unwrap();
    let home = tempdir().unwrap();
    let dst = write_replacing_manifest(dir.path());

    etch()
        .current_dir(dir.path())
        .env("HOME", home.path())
        .env_remove("XDG_DATA_HOME")
        .args(["--no-color", "-d", ".", "apply"])
        .assert()
        .success();

    assert_eq!(
        fs::read_to_string(&dst).unwrap(),
        "new",
        "apply did not run"
    );
    assert_eq!(state_files(home.path()), Vec::<PathBuf>::new());
}

/// Positive control: without the launcher's two overrides the same apply does
/// write both under HOME, so the test above can fail.
#[test]
fn apply_without_the_overrides_writes_state_and_backups_to_home() {
    let dir = tempdir().unwrap();
    let home = tempdir().unwrap();
    write_replacing_manifest(dir.path());

    etch()
        .current_dir(dir.path())
        .env("HOME", home.path())
        .env_remove("XDG_DATA_HOME")
        .env_remove("ETCH_STATE_DIR")
        .env_remove("ETCH_STASH_DIR")
        .args(["--no-color", "-d", ".", "apply"])
        .assert()
        .success();

    let found = state_files(home.path());
    assert!(
        found.iter().any(|p| p.ends_with("etch/state.yaml")),
        "{found:?}"
    );
    assert!(
        found.iter().any(|p| p.ends_with("etch/backups")),
        "{found:?}"
    );
}
