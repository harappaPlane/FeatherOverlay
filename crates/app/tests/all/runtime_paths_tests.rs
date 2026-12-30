use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use app::{resolve_path_with_bases, resolve_runtime_path, strip_verbatim_prefix};

struct TempDirGuard {
    path: PathBuf,
}

impl TempDirGuard {
    fn new(tag: &str) -> Self {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let pid = std::process::id();
        let path = std::env::temp_dir().join(format!("vr_overlay_paths_{tag}_{pid}_{nanos}"));
        fs::create_dir_all(&path).expect("create temp dir");
        Self { path }
    }

    fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for TempDirGuard {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

#[test]
fn strip_verbatim_prefix_handles_drive_unc_and_regular_paths() {
    assert_eq!(
        strip_verbatim_prefix(PathBuf::from(r"\\?\C:\foo\bar.json")),
        PathBuf::from(r"C:\foo\bar.json")
    );
    assert_eq!(
        strip_verbatim_prefix(PathBuf::from(r"\\?\UNC\srv\share\a")),
        PathBuf::from(r"\\srv\share\a")
    );
    assert_eq!(
        strip_verbatim_prefix(PathBuf::from(r"\\?\unc\srv\share\b.toml")),
        PathBuf::from(r"\\srv\share\b.toml")
    );
    assert_eq!(
        strip_verbatim_prefix(PathBuf::from(r"C:\normal\path\file.txt")),
        PathBuf::from(r"C:\normal\path\file.txt")
    );
    assert_eq!(
        strip_verbatim_prefix(PathBuf::from(r"relative\actions.json")),
        PathBuf::from(r"relative\actions.json")
    );
    assert_eq!(
        strip_verbatim_prefix(PathBuf::from(r"\\?\")),
        PathBuf::from(r"\\?\")
    );
}

#[test]
fn resolve_path_with_bases_normalizes_absolute_paths() {
    let tmp = TempDirGuard::new("abs");
    let exe_dir = tmp.path().join("exe");
    let cwd_dir = tmp.path().join("cwd");
    let existing = tmp.path().join("direct.json");
    fs::create_dir_all(&exe_dir).expect("create exe dir");
    fs::create_dir_all(&cwd_dir).expect("create cwd dir");
    fs::write(&existing, "{}").expect("write direct file");

    let resolved_existing =
        resolve_path_with_bases(&existing, Some(&exe_dir), Some(&cwd_dir), true);
    assert!(resolved_existing.is_absolute());
    assert!(
        !resolved_existing.to_string_lossy().starts_with(r"\\?\"),
        "resolved path must not keep verbatim prefix: {}",
        resolved_existing.display()
    );
    assert_eq!(
        resolved_existing,
        strip_verbatim_prefix(fs::canonicalize(&existing).expect("canonicalize"))
    );

    // Non-existent verbatim absolute path still gets stripped and kept as absolute.
    let verbatim_missing = PathBuf::from(r"\\?\C:\nonexistent_vr_overlay_dir\actions.json");
    let resolved_missing =
        resolve_path_with_bases(&verbatim_missing, Some(&exe_dir), Some(&cwd_dir), true);
    assert_eq!(
        resolved_missing,
        PathBuf::from(r"C:\nonexistent_vr_overlay_dir\actions.json")
    );
}

#[test]
fn resolve_path_with_bases_prefers_exe_dir_then_falls_back_to_cwd_for_read() {
    let tmp = TempDirGuard::new("read_prio");
    let exe_dir = tmp.path().join("exe");
    let cwd_dir = tmp.path().join("cwd");
    fs::create_dir_all(exe_dir.join("assets")).expect("create exe/assets");
    fs::create_dir_all(cwd_dir.join("assets")).expect("create cwd/assets");

    let rel = Path::new("assets/actions.json");
    let cwd_file = cwd_dir.join(rel);
    fs::write(&cwd_file, "cwd").expect("write cwd file");

    // Only cwd has the file -> falls back to cwd.
    let from_cwd = resolve_path_with_bases(rel, Some(&exe_dir), Some(&cwd_dir), true);
    assert_eq!(
        from_cwd,
        strip_verbatim_prefix(fs::canonicalize(&cwd_file).expect("canonicalize cwd"))
    );
    assert!(!from_cwd.to_string_lossy().starts_with(r"\\?\"));

    // Once exe_dir also has the file -> exe_dir takes priority.
    let exe_file = exe_dir.join(rel);
    fs::write(&exe_file, "exe").expect("write exe file");
    let from_exe = resolve_path_with_bases(rel, Some(&exe_dir), Some(&cwd_dir), true);
    assert_eq!(
        from_exe,
        strip_verbatim_prefix(fs::canonicalize(&exe_file).expect("canonicalize exe"))
    );
    assert!(!from_exe.to_string_lossy().starts_with(r"\\?\"));
}

#[test]
fn resolve_path_with_bases_anchors_missing_write_target_to_exe_dir_or_cwd() {
    let tmp = TempDirGuard::new("write_anchor");
    let exe_dir = tmp.path().join("exe");
    let cwd_dir = tmp.path().join("cwd");
    fs::create_dir_all(&exe_dir).expect("create exe dir");
    fs::create_dir_all(&cwd_dir).expect("create cwd dir");

    let rel = Path::new("config.toml");
    let expected_exe =
        strip_verbatim_prefix(fs::canonicalize(&exe_dir).expect("canon exe")).join(rel);
    let expected_cwd =
        strip_verbatim_prefix(fs::canonicalize(&cwd_dir).expect("canon cwd")).join(rel);

    // Neither exists, for_read=false -> anchored to exe_dir.
    let anchored_exe = resolve_path_with_bases(rel, Some(&exe_dir), Some(&cwd_dir), false);
    assert!(anchored_exe.is_absolute());
    assert_eq!(anchored_exe, expected_exe);
    assert!(!anchored_exe.to_string_lossy().starts_with(r"\\?\"));

    // exe_dir is None, for_read=false -> falls back to cwd.
    let anchored_cwd = resolve_path_with_bases(rel, None, Some(&cwd_dir), false);
    assert!(anchored_cwd.is_absolute());
    assert_eq!(anchored_cwd, expected_cwd);

    // Neither exists, for_read=true -> falls back to cwd, or exe_dir when cwd is None.
    assert_eq!(
        resolve_path_with_bases(rel, Some(&exe_dir), Some(&cwd_dir), true),
        expected_cwd
    );
    assert_eq!(
        resolve_path_with_bases(rel, Some(&exe_dir), None, true),
        expected_exe
    );
}

#[test]
fn resolve_runtime_path_returns_absolute_path_without_verbatim_prefix() {
    let resolved = resolve_runtime_path(Path::new("config.toml"), false);
    assert!(resolved.is_absolute());
    assert!(
        !resolved.to_string_lossy().starts_with(r"\\?\"),
        "runtime path must not contain verbatim prefix: {}",
        resolved.display()
    );
}
