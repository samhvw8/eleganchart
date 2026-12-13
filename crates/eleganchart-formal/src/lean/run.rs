use std::env;
use std::fs;
use std::path::{Component, Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

use super::frontends::parse_facts;
use super::ir::{short_name, Facts};
use super::toolchain::{assert_supported_lean, parse_lean_toolchain, resolve_toolchain};

static EXTRACT_LEAN_SRC: &str = include_str!("Extract.lean");
static TMP_COUNTER: AtomicU64 = AtomicU64::new(0);

#[derive(Debug, Clone)]
pub struct PackageRoot {
    pub dir: PathBuf,
    pub has_lakefile: bool,
    pub toolchain_file: Option<PathBuf>,
}

struct TempDirGuard {
    path: PathBuf,
}

impl TempDirGuard {
    fn create(prefix: &str) -> Result<Self, String> {
        let base = env::temp_dir();
        let pid = std::process::id();
        for _ in 0..64 {
            let seq = TMP_COUNTER.fetch_add(1, Ordering::Relaxed);
            let dir = base.join(format!("{prefix}{pid}-{seq}"));
            match fs::create_dir(&dir) {
                Ok(()) => return Ok(Self { path: dir }),
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(e) => {
                    return Err(format!(
                        "Cannot create temporary directory {}: {e}",
                        dir.display()
                    ))
                }
            }
        }
        Err("Failed to allocate a unique temporary directory.".to_string())
    }
}

impl Drop for TempDirGuard {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

fn absolutize(p: &Path) -> Result<PathBuf, String> {
    let joined = if p.is_absolute() {
        p.to_path_buf()
    } else {
        env::current_dir()
            .map_err(|e| format!("Cannot read current directory: {e}"))?
            .join(p)
    };
    let mut out = PathBuf::new();
    for comp in joined.components() {
        match comp {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            other => out.push(other.as_os_str()),
        }
    }
    Ok(out)
}

fn relative_path(from_dir: &Path, to_file: &Path) -> PathBuf {
    let from_comps: Vec<Component<'_>> = from_dir.components().collect();
    let to_comps: Vec<Component<'_>> = to_file.components().collect();
    let mut common = 0usize;
    while common < from_comps.len()
        && common < to_comps.len()
        && from_comps[common] == to_comps[common]
    {
        common += 1;
    }
    let mut rel = PathBuf::new();
    for comp in &from_comps[common..] {
        if matches!(comp, Component::Normal(_)) {
            rel.push("..");
        }
    }
    for comp in &to_comps[common..] {
        rel.push(comp.as_os_str());
    }
    if rel.as_os_str().is_empty() {
        PathBuf::from(".")
    } else {
        rel
    }
}

pub fn find_package_root(lean_file: &Path) -> Result<PackageRoot, String> {
    let abs = absolutize(lean_file)?;
    let start = abs
        .parent()
        .map(Path::to_path_buf)
        .unwrap_or_else(|| PathBuf::from("/"));
    let mut cur = start.clone();
    let mut toolchain_file: Option<PathBuf> = None;

    loop {
        let tc = cur.join("lean-toolchain");
        if toolchain_file.is_none() && tc.exists() {
            toolchain_file = Some(tc);
        }
        if cur.join("lakefile.lean").exists() || cur.join("lakefile.toml").exists() {
            return Ok(PackageRoot {
                dir: cur,
                has_lakefile: true,
                toolchain_file,
            });
        }
        match cur.parent() {
            Some(parent) if parent != cur => {
                cur = parent.to_path_buf();
            }
            _ => {
                return Ok(PackageRoot {
                    dir: start,
                    has_lakefile: false,
                    toolchain_file,
                });
            }
        }
    }
}

fn bare_setup(file_path: &Path) -> String {
    let stem = file_path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("Main");
    serde_json::json!({
        "name": stem,
        "isModule": false,
        "importArts": {},
        "dynlibs": [],
        "plugins": [],
        "options": {}
    })
    .to_string()
}

pub fn extract_facts_batch(file: &str, theorems: &[&str]) -> Result<Vec<Facts>, String> {
    if theorems.is_empty() {
        return Ok(Vec::new());
    }
    let abs_file = absolutize(Path::new(file))?;
    if !abs_file.exists() {
        return Err(format!("Cannot find Lean file {file}."));
    }

    let pkg = find_package_root(&abs_file)?;
    let pinned_version = match &pkg.toolchain_file {
        Some(tc_path) => {
            let raw = fs::read_to_string(tc_path)
                .map_err(|e| format!("Cannot read {}: {e}", tc_path.display()))?;
            let ver = parse_lean_toolchain(&raw)?;
            assert_supported_lean(&ver)?;
            Some(ver)
        }
        None => None,
    };

    let toolchain = resolve_toolchain(&pkg.dir, pinned_version.as_deref())?;

    let setup_json = if pkg.has_lakefile {
        let rel = relative_path(&pkg.dir, &abs_file);
        let mut cmd = Command::new(&toolchain.lake);
        cmd.arg("setup-file").arg(&rel).current_dir(&pkg.dir);
        if let Some(ref env_path) = toolchain.env_path {
            cmd.env("PATH", env_path);
        }
        let setup_res = cmd
            .output()
            .map_err(|e| format!("lake setup-file failed for {}: {e}", rel.display()))?;
        if !setup_res.status.success() {
            let stderr = String::from_utf8_lossy(&setup_res.stderr).trim().to_string();
            let stdout = String::from_utf8_lossy(&setup_res.stdout).trim().to_string();
            let detail = if !stderr.is_empty() {
                stderr
            } else if !stdout.is_empty() {
                stdout
            } else {
                format!("exit {}", setup_res.status.code().unwrap_or(-1))
            };
            return Err(format!(
                "lake setup-file failed for {} (exit {:?}):\n{detail}",
                rel.display(),
                setup_res.status.code()
            ));
        }
        String::from_utf8_lossy(&setup_res.stdout).trim().to_string()
    } else {
        bare_setup(&abs_file)
    };

    let tmp_guard = TempDirGuard::create("statechart-lean-")?;
    let setup_path = tmp_guard.path.join("setup.json");
    let out_path = tmp_guard.path.join("facts.ndjson");
    let extractor_path = tmp_guard.path.join("Extract.lean");

    fs::write(&setup_path, setup_json)
        .map_err(|e| format!("Cannot write {}: {e}", setup_path.display()))?;
    fs::write(&extractor_path, EXTRACT_LEAN_SRC)
        .map_err(|e| format!("Cannot write {}: {e}", extractor_path.display()))?;

    let rel_file = {
        let rel = relative_path(&pkg.dir, &abs_file);
        if rel == Path::new(".") || rel.as_os_str().is_empty() {
            abs_file
                .file_name()
                .map(PathBuf::from)
                .unwrap_or_else(|| abs_file.clone())
        } else {
            rel
        }
    };

    let mut cmd = Command::new(&toolchain.lean);
    cmd.arg("--run")
        .arg(&extractor_path)
        .arg(&setup_path)
        .arg(&out_path)
        .arg(&rel_file)
        .args(theorems)
        .current_dir(&pkg.dir);
    if let Some(ref env_path) = toolchain.env_path {
        cmd.env("PATH", env_path);
    }

    let res = cmd
        .output()
        .map_err(|e| format!("Extract.lean failed to start: {e}"))?;
    if !res.status.success() {
        let stderr = String::from_utf8_lossy(&res.stderr).trim().to_string();
        let stdout = String::from_utf8_lossy(&res.stdout).trim().to_string();
        let detail = if !stderr.is_empty() {
            stderr
        } else if !stdout.is_empty() {
            stdout
        } else {
            format!(
                "Extract.lean failed with exit {}.",
                res.status.code().unwrap_or(-1)
            )
        };
        return Err(detail);
    }

    let raw_out = if out_path.exists() {
        fs::read_to_string(&out_path)
            .map_err(|e| format!("Cannot read {}: {e}", out_path.display()))?
    } else {
        String::new()
    };

    let lines: Vec<&str> = raw_out
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .collect();
    if lines.len() != theorems.len() {
        return Err(format!(
            "Extract.lean returned {} results for {} theorems in {}.",
            lines.len(),
            theorems.len(),
            rel_file.display()
        ));
    }

    lines.into_iter().map(parse_facts).collect()
}

pub fn extract_facts(file: &str, theorem: &str) -> Result<Facts, String> {
    if let Ok(replay) = env::var("STATECHART_LEAN_REPLAY") {
        if !replay.trim().is_empty() {
            let replay_path = Path::new(&replay);
            let replay_file = if replay_path.is_dir() {
                replay_path.join("facts.json")
            } else {
                replay_path.to_path_buf()
            };
            let raw = fs::read_to_string(&replay_file)
                .map_err(|e| format!("Cannot read {}: {e}", replay_file.display()))?;
            let facts = parse_facts(&raw)?;
            let target_matches = facts.target == theorem
                || facts.target.ends_with(&format!(".{theorem}"))
                || short_name(&facts.target) == short_name(theorem);
            let req_base = Path::new(file).file_name().and_then(|s| s.to_str());
            let got_base = Path::new(&facts.file).file_name().and_then(|s| s.to_str());
            let file_matches = req_base.is_some() && req_base == got_base;
            if !target_matches || !file_matches {
                return Err(format!(
                    "STATECHART_LEAN_REPLAY facts ({} {}) do not match requested {} {theorem}.",
                    facts.file,
                    facts.target,
                    req_base.unwrap_or(file)
                ));
            }
            return Ok(facts);
        }
    }

    let abs_file = absolutize(Path::new(file))?;
    if !abs_file.exists() {
        return Err(format!("Cannot find Lean file {file}."));
    }

    let pkg = find_package_root(&abs_file)?;
    if let Some(ref tc_path) = pkg.toolchain_file {
        let raw = fs::read_to_string(tc_path)
            .map_err(|e| format!("Cannot read {}: {e}", tc_path.display()))?;
        let ver = parse_lean_toolchain(&raw)?;
        assert_supported_lean(&ver)?;
    }

    if let Ok(custom_cmd) = env::var("STATECHART_LEAN_EXTRACT_CMD") {
        if !custom_cmd.trim().is_empty() {
            let out = Command::new(&custom_cmd)
                .arg(&abs_file)
                .arg(theorem)
                .current_dir(&pkg.dir)
                .output()
                .map_err(|e| format!("Extractor failed to start: {e}"))?;
            if !out.status.success() {
                let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
                let detail = if stderr.is_empty() {
                    format!("Extractor exited {}.", out.status.code().unwrap_or(-1))
                } else {
                    stderr
                };
                return Err(detail);
            }
            return parse_facts(&String::from_utf8_lossy(&out.stdout));
        }
    }

    let mut batch = extract_facts_batch(file, &[theorem])?;
    batch
        .pop()
        .ok_or_else(|| "Extract.lean returned no facts.".to_string())
}
