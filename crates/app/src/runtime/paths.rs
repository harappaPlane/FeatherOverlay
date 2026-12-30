use std::fs;
use std::path::{Path, PathBuf};

/// Removes Windows verbatim path prefixes (`\\?\` and `\\?\UNC\`) that OpenVR APIs
/// (`AddApplicationManifest`, `SetActionManifestPath`) may reject.
#[must_use]
pub fn strip_verbatim_prefix(path: PathBuf) -> PathBuf {
    let Some(raw) = path.to_str() else {
        return path;
    };
    let Some(rest) = raw.strip_prefix(r"\\?\") else {
        return path;
    };
    if rest.is_empty() {
        return path;
    }
    if rest.len() > 4 && rest.as_bytes()[..4].eq_ignore_ascii_case(br"UNC\") {
        return PathBuf::from(format!(r"\\{}", &rest[4..]));
    }
    PathBuf::from(rest)
}

/// Resolves `raw` into a normalized absolute path using explicit `exe_dir` and `cwd` bases.
///
/// - Absolute paths are canonicalized when possible and stripped of `\\?\`.
/// - Relative paths check `exe_dir.join(raw)` first, then `cwd.join(raw)`.
/// - When neither candidate exists yet:
///   - `for_read == false` (e.g. first-run `config.toml`) anchors to `exe_dir` (falling back to
///     `cwd`) so SteamVR auto-launch never attempts to write into `System32`.
///   - `for_read == true` (e.g. `manifest.vrmanifest`, `actions.json`) falls back to `cwd`
///     (or `exe_dir` when `cwd` is unavailable).
#[must_use]
pub fn resolve_path_with_bases(
    raw: &Path,
    exe_dir: Option<&Path>,
    cwd: Option<&Path>,
    for_read: bool,
) -> PathBuf {
    if raw.is_absolute() {
        return normalize_path(raw.to_path_buf());
    }

    if let Some(dir) = exe_dir {
        let candidate = dir.join(raw);
        if candidate.exists() {
            return normalize_path(candidate);
        }
    }

    if let Some(dir) = cwd {
        let candidate = dir.join(raw);
        if candidate.exists() {
            return normalize_path(candidate);
        }
    }

    let fallback_base = if for_read {
        cwd.or(exe_dir)
    } else {
        exe_dir.or(cwd)
    };
    match fallback_base {
        Some(base) => strip_verbatim_prefix(normalize_path(base.to_path_buf()).join(raw)),
        None => strip_verbatim_prefix(raw.to_path_buf()),
    }
}

/// Resolves `raw` against the current executable's directory and process working directory.
#[must_use]
pub fn resolve_runtime_path(raw: &Path, for_read: bool) -> PathBuf {
    let exe_dir = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(Path::to_path_buf));
    let cwd = std::env::current_dir().ok();
    resolve_path_with_bases(raw, exe_dir.as_deref(), cwd.as_deref(), for_read)
}

fn normalize_path(path: PathBuf) -> PathBuf {
    match fs::canonicalize(&path) {
        Ok(canonical) => strip_verbatim_prefix(canonical),
        // The path may not exist yet; fall back to the lexical path.
        Err(_) => strip_verbatim_prefix(path),
    }
}
