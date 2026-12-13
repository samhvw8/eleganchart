use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use super::ir::SUPPORTED_LEAN;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlatformKey {
    DarwinAarch64,
    DarwinX86_64,
    LinuxX86_64,
    LinuxAarch64,
}

struct LeanAsset {
    filename: &'static str,
    sha256: &'static str,
}

fn supported_asset(version: &str, platform: PlatformKey) -> Option<LeanAsset> {
    if version != SUPPORTED_LEAN {
        return None;
    }
    Some(match platform {
        PlatformKey::DarwinAarch64 => LeanAsset {
            filename: "lean-4.34.1-darwin_aarch64.zip",
            sha256: "9019fcd34e93fddf0ecf9d40d28f05a86ba563ac3b701a9c5116ce1c96379360",
        },
        PlatformKey::DarwinX86_64 => LeanAsset {
            filename: "lean-4.34.1-darwin.zip",
            sha256: "60b45c76003a4561fb66d7ec2003569006d255d2860179445e56d3e2a029090e",
        },
        PlatformKey::LinuxX86_64 => LeanAsset {
            filename: "lean-4.34.1-linux.zip",
            sha256: "3013aba02bb8bf31b1cf8c9d956d60fb95bb1c10920dfe91abcaa59cb461ddac",
        },
        PlatformKey::LinuxAarch64 => LeanAsset {
            filename: "lean-4.34.1-linux_aarch64.zip",
            sha256: "b4bcf1d79f1b5859c04625058d3707701d87a65815f7f0686a1f14df821954c5",
        },
    })
}

pub fn parse_lean_toolchain(raw: &str) -> Result<String, String> {
    let line = raw
        .lines()
        .map(str::trim)
        .find(|entry| !entry.is_empty() && !entry.starts_with('#'))
        .ok_or_else(|| "lean-toolchain is empty.".to_string())?;
    let tag = match line.rfind(':') {
        Some(idx) => &line[idx + 1..],
        None => line,
    };
    if tag.is_empty() {
        return Err(format!(
            "Cannot read Lean version from lean-toolchain entry {line}."
        ));
    }
    if tag.starts_with('v') {
        Ok(tag.to_string())
    } else {
        Ok(format!("v{tag}"))
    }
}

pub fn assert_supported_lean(version: &str) -> Result<String, String> {
    if version != SUPPORTED_LEAN {
        return Err(format!(
            "Unsupported Lean toolchain {version}. statechart supports only {SUPPORTED_LEAN}."
        ));
    }
    Ok(version.to_string())
}

pub fn platform_key_of_current() -> Option<PlatformKey> {
    match (env::consts::OS, env::consts::ARCH) {
        ("macos", "aarch64") => Some(PlatformKey::DarwinAarch64),
        ("macos", "x86_64") => Some(PlatformKey::DarwinX86_64),
        ("linux", "x86_64") => Some(PlatformKey::LinuxX86_64),
        ("linux", "aarch64") => Some(PlatformKey::LinuxAarch64),
        _ => None,
    }
}

pub fn mise_lean_tool(version: &str, platform: PlatformKey) -> Option<String> {
    let asset = supported_asset(version, platform)?;
    let bare = version.strip_prefix('v').unwrap_or(version);
    let url = format!(
        "https://github.com/leanprover/lean4/releases/download/{version}/{}",
        asset.filename
    );
    Some(format!(
        "http:lean[url={url},checksum=sha256:{}]@{bare}",
        asset.sha256
    ))
}

#[derive(Debug, Clone)]
pub struct Toolchain {
    pub lean: PathBuf,
    pub lake: PathBuf,
    pub env_path: Option<String>,
}

fn bin_name(name: &str) -> String {
    if cfg!(windows) {
        format!("{name}.exe")
    } else {
        name.to_string()
    }
}

fn with_bin_dir(bin_dir: &Path) -> String {
    let sep = if cfg!(windows) { ";" } else { ":" };
    let prev = env::var("PATH").unwrap_or_default();
    if prev.is_empty() {
        bin_dir.display().to_string()
    } else {
        format!("{}{sep}{prev}", bin_dir.display())
    }
}

pub fn parse_lean_version_output(text: &str) -> Option<String> {
    let pos = text.find("version")?;
    let rest = text[pos + "version".len()..].trim_start();
    let ver: String = rest
        .chars()
        .take_while(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'))
        .collect();
    if ver.is_empty() {
        return None;
    }
    let mut dots = ver.split('.');
    let major = dots.next()?;
    let minor = dots.next()?;
    let patch_and_pre = dots.next()?;
    let patch = patch_and_pre.split('-').next()?;
    if major.chars().all(|c| c.is_ascii_digit())
        && !major.is_empty()
        && minor.chars().all(|c| c.is_ascii_digit())
        && !minor.is_empty()
        && patch.chars().all(|c| c.is_ascii_digit())
        && !patch.is_empty()
    {
        Some(format!("v{ver}"))
    } else {
        None
    }
}

fn verify_lean_version(
    lean: &Path,
    env_path: Option<&str>,
    cwd: &Path,
    wanted: &str,
    source: &str,
) -> Result<(), String> {
    let mut cmd = Command::new(lean);
    cmd.arg("--version").current_dir(cwd);
    if let Some(p) = env_path {
        cmd.env("PATH", p);
    }
    let out = cmd
        .output()
        .map_err(|e| format!("{source} failed `lean --version`: {e}"))?;
    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
        let detail = if stderr.is_empty() {
            format!("exit {}", out.status.code().unwrap_or(-1))
        } else {
            stderr
        };
        return Err(format!("{source} failed `lean --version`: {detail}"));
    }
    let stdout = String::from_utf8_lossy(&out.stdout);
    let found = parse_lean_version_output(&stdout);
    if found.as_deref() != Some(wanted) {
        return Err(format!(
            "{source} is Lean {}, but statechart requires {wanted}.",
            found.as_deref().unwrap_or("unknown")
        ));
    }
    Ok(())
}

fn check_bin_dir(
    bin_dir: &Path,
    cwd: &Path,
    wanted: &str,
    source: &str,
) -> Result<Option<Toolchain>, String> {
    let lean = bin_dir.join(bin_name("lean"));
    let lake = bin_dir.join(bin_name("lake"));
    if !lean.exists() || !lake.exists() {
        return Ok(None);
    }
    let env_path = with_bin_dir(bin_dir);
    verify_lean_version(&lean, Some(&env_path), cwd, wanted, source)?;
    let lake_ok = Command::new(&lake)
        .arg("--version")
        .current_dir(cwd)
        .env("PATH", &env_path)
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false);
    if !lake_ok {
        return Ok(None);
    }
    Ok(Some(Toolchain {
        lean,
        lake,
        env_path: Some(env_path),
    }))
}

fn home_dir() -> Option<PathBuf> {
    env::var_os("HOME")
        .or_else(|| env::var_os("USERPROFILE"))
        .map(PathBuf::from)
}

fn find_mise_bin() -> Option<PathBuf> {
    if let Ok(out) = Command::new("mise").arg("--version").output() {
        if out.status.success() {
            return Some(PathBuf::from("mise"));
        }
    }
    if let Some(home) = home_dir() {
        for rel in [".local/bin/mise", ".local/share/mise/shims/mise"] {
            let p = home.join(rel);
            if p.exists() {
                return Some(p);
            }
        }
    }
    None
}

pub fn resolve_toolchain(pkg_dir: &Path, pinned_version: Option<&str>) -> Result<Toolchain, String> {
    let wanted = match pinned_version {
        Some(v) => assert_supported_lean(v)?,
        None => SUPPORTED_LEAN.to_string(),
    };

    if let Ok(sysroot) = env::var("LEAN_SYSROOT") {
        if !sysroot.trim().is_empty() {
            let bin_dir = PathBuf::from(&sysroot).join("bin");
            let lean = bin_dir.join(bin_name("lean"));
            let lake = bin_dir.join(bin_name("lake"));
            if !lean.exists() || !lake.exists() {
                return Err(format!(
                    "LEAN_SYSROOT={sysroot} is missing bin/lean or bin/lake."
                ));
            }
            let env_path = with_bin_dir(&bin_dir);
            verify_lean_version(
                &lean,
                Some(&env_path),
                pkg_dir,
                &wanted,
                &format!("LEAN_SYSROOT={sysroot}"),
            )?;
            return Ok(Toolchain {
                lean,
                lake,
                env_path: Some(env_path),
            });
        }
    }

    if let Ok(probe) = Command::new("lean")
        .arg("--version")
        .current_dir(pkg_dir)
        .output()
    {
        if probe.status.success() {
            let stdout = String::from_utf8_lossy(&probe.stdout);
            let found = parse_lean_version_output(&stdout);
            if found.as_deref() != Some(&wanted) {
                return Err(format!(
                    "Lean on PATH is {}, but statechart requires {wanted}. Set LEAN_SYSROOT to a {wanted} toolchain.",
                    found.as_deref().unwrap_or("unknown")
                ));
            }
            let lake_ok = Command::new("lake")
                .arg("--version")
                .current_dir(pkg_dir)
                .output()
                .map(|o| o.status.success())
                .unwrap_or(false);
            if lake_ok {
                return Ok(Toolchain {
                    lean: PathBuf::from("lean"),
                    lake: PathBuf::from("lake"),
                    env_path: None,
                });
            }
        }
    }

    let bare = wanted.strip_prefix('v').unwrap_or(&wanted);
    let mut mismatch_err: Option<String> = None;

    if let Some(home) = home_dir() {
        let fallback_dirs = [
            (home.join(".elan/bin"), "~/.elan/bin".to_string()),
            (
                home.join(".local/share/mise/installs/http-lean")
                    .join(bare)
                    .join("bin"),
                format!("~/.local/share/mise/installs/http-lean/{bare}/bin"),
            ),
            (
                home.join(".local/share/mise/shims"),
                "~/.local/share/mise/shims".to_string(),
            ),
        ];
        for (dir, label) in fallback_dirs {
            match check_bin_dir(&dir, pkg_dir, &wanted, &label) {
                Ok(Some(tc)) => return Ok(tc),
                Ok(None) => {}
                Err(err) => {
                    if mismatch_err.is_none() && err.contains("but statechart requires") {
                        mismatch_err = Some(err);
                    }
                }
            }
        }
    }

    if let (Some(platform), Some(mise_bin)) = (platform_key_of_current(), find_mise_bin()) {
        if let Some(tool_spec) = mise_lean_tool(&wanted, platform) {
            let mut where_out = Command::new(&mise_bin)
                .args(["where", &tool_spec])
                .current_dir(pkg_dir)
                .env("MISE_CEILING_PATHS", pkg_dir)
                .output();
            let needs_install = match &where_out {
                Ok(o) => !o.status.success(),
                Err(_) => false,
            };
            if needs_install {
                if let Ok(inst) = Command::new(&mise_bin)
                    .args(["install", &tool_spec])
                    .current_dir(pkg_dir)
                    .env("MISE_CEILING_PATHS", pkg_dir)
                    .output()
                {
                    if inst.status.success() {
                        where_out = Command::new(&mise_bin)
                            .args(["where", &tool_spec])
                            .current_dir(pkg_dir)
                            .env("MISE_CEILING_PATHS", pkg_dir)
                            .output();
                    }
                }
            }
            if let Ok(o) = where_out {
                if o.status.success() {
                    let root = PathBuf::from(String::from_utf8_lossy(&o.stdout).trim());
                    let mut candidates = vec![root.join("bin")];
                    if let Ok(rd) = fs::read_dir(&root) {
                        for entry in rd.flatten() {
                            if entry.path().is_dir() {
                                candidates.push(entry.path().join("bin"));
                            }
                        }
                    }
                    for bin_dir in candidates {
                        if let Some(tc) = check_bin_dir(
                            &bin_dir,
                            pkg_dir,
                            &wanted,
                            &format!("mise toolchain {tool_spec}"),
                        )? {
                            return Ok(tc);
                        }
                    }
                }
            }
        }
    }

    if let Some(err) = mismatch_err {
        return Err(err);
    }

    Err(format!(
        "Cannot find Lean {wanted}.\nInstall elan (https://github.com/leanprover/elan) or set LEAN_SYSROOT."
    ))
}
