use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use zip::ZipArchive;

use crate::bootstrap;
use crate::car::CarArchive;
use crate::extract::{extract_assets_from_source, read_car_from_source};
use crate::installer;
use crate::lua51::{op_bx, opcode, LuaChunk, Op};
use crate::patches::{apply_patches, PatchConfig, PatchReport, PatchTarget};
use crate::runtime;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct GameVersionInfo {
    pub version: String,
    pub version_code: Option<u64>,
}

#[derive(Debug, Clone)]
pub struct LocalPackageCandidate {
    pub path: PathBuf,
    pub info: GameVersionInfo,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RemoteVersionCheck {
    UpToDate { remote: String },
    UpdateAvailable { remote: String },
    Unavailable(String),
}

pub fn parse_version_tuple(v: &str) -> Vec<u64> {
    v.trim()
        .split('.')
        .filter_map(|part| {
            let digits: String = part.chars().take_while(|c| c.is_ascii_digit()).collect();
            if digits.is_empty() {
                None
            } else {
                digits.parse::<u64>().ok()
            }
        })
        .collect()
}

pub fn is_version_newer(candidate: &str, current: &str) -> bool {
    let mut a = parse_version_tuple(candidate);
    let mut b = parse_version_tuple(current);
    if a.is_empty() || b.is_empty() {
        return false;
    }
    let max_len = a.len().max(b.len());
    a.resize(max_len, 0);
    b.resize(max_len, 0);
    a > b
}

pub fn detect_version_from_car(car: &CarArchive) -> Result<GameVersionInfo> {
    let raw = car
        .get("main.lu")
        .context("main.lu missing from resource.car")?;
    let chunk = LuaChunk::parse(raw).context("failed to parse main.lu")?;
    let code = &chunk.proto.code;
    let consts = &chunk.proto.consts;

    let mut version: Option<String> = None;
    let mut version_code: Option<u64> = None;

    for i in 1..code.len() {
        let cur = code[i];
        if opcode(cur) == Op::SetGlobal as u32 {
            let gname = consts.get(op_bx(cur) as usize).and_then(|c| c.as_str());
            let prev = code[i - 1];
            if opcode(prev) == Op::LoadK as u32 {
                let kc = consts.get(op_bx(prev) as usize);
                match gname {
                    Some("CURRENT_VERSION") => {
                        if let Some(s) = kc.and_then(|c| c.as_str()) {
                            version = Some(s.to_string());
                        }
                    }
                    Some("VERSION_CODE") => {
                        if let Some(n) = kc.and_then(|c| c.as_num()) {
                            if n.is_finite() && n >= 0.0 {
                                version_code = Some(n as u64);
                            }
                        }
                    }
                    _ => {}
                }
            }
        }
    }

    let version = version.context("CURRENT_VERSION not found in main.lu")?;
    Ok(GameVersionInfo {
        version,
        version_code,
    })
}

pub fn detect_version_from_source(source: &Path) -> Result<GameVersionInfo> {
    if let Ok(f) = fs::File::open(source) {
        if let Ok(mut zip) = ZipArchive::new(f) {
            if let Ok(mut mf) = zip.by_name("manifest.json") {
                let mut raw = String::new();
                if mf.read_to_string(&mut raw).is_ok() {
                    if let Ok(val) = serde_json::from_str::<serde_json::Value>(&raw) {
                        if let Some(ver) = val.get("version_name").and_then(|v| v.as_str()) {
                            let vc = val
                                .get("version_code")
                                .and_then(|v| v.as_str().and_then(|s| s.parse::<u64>().ok()).or_else(|| v.as_u64()));
                            return Ok(GameVersionInfo {
                                version: ver.to_string(),
                                version_code: vc,
                            });
                        }
                    }
                }
            }
        }
    }

    let raw_car = read_car_from_source(source)?;
    let car = CarArchive::parse(&raw_car)?;
    detect_version_from_car(&car)
}

pub fn read_installed_version(runtime_dir: &Path) -> Option<GameVersionInfo> {
    let manifest_path = runtime_dir.join("launcher_manifest.json");
    if let Ok(raw) = fs::read_to_string(&manifest_path) {
        if let Ok(val) = serde_json::from_str::<serde_json::Value>(&raw) {
            if let Some(ver) = val.get("game_version").and_then(|v| v.as_str()) {
                let vc = val.get("version_code").and_then(|v| v.as_u64());
                return Some(GameVersionInfo {
                    version: ver.to_string(),
                    version_code: vc,
                });
            }
        }
    }
    let res_dir = runtime::resource_dir_for(runtime_dir);
    let car_path = res_dir.join("dayr_patched.car");
    if let Ok(raw_car) = fs::read(car_path) {
        if let Ok(car) = CarArchive::parse(&raw_car) {
            if let Ok(info) = detect_version_from_car(&car) {
                return Some(info);
            }
        }
    }
    None
}

pub fn find_newer_local_packages(
    dirs: &[PathBuf],
    installed_version: &str,
) -> Vec<LocalPackageCandidate> {
    let mut found = Vec::new();
    let mut seen_paths = std::collections::HashSet::new();

    for dir in dirs {
        let Ok(rd) = fs::read_dir(dir) else {
            continue;
        };
        for entry in rd.flatten() {
            let p = entry.path();
            if !p.is_file() {
                continue;
            }
            if !seen_paths.insert(p.clone()) {
                continue;
            }
            let lower = p
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("")
                .to_ascii_lowercase();
            let is_pkg = (lower.ends_with(".xapk") || lower.ends_with(".apk"))
                && !lower.contains("offline_mod_signed")
                && !lower.contains("modloader_signed")
                && (lower.contains("day") || lower.contains("shaber"));
            if !is_pkg {
                continue;
            }
            if let Ok(info) = detect_version_from_source(&p) {
                if is_version_newer(&info.version, installed_version) {
                    found.push(LocalPackageCandidate { path: p, info });
                }
            }
        }
    }

    found.sort_by(|a, b| {
        parse_version_tuple(&b.info.version).cmp(&parse_version_tuple(&a.info.version))
    });
    found
}

fn extract_highest_play_version(html: &str) -> Option<String> {
    let bytes = html.as_bytes();
    let mut best: Option<(Vec<u64>, String)> = None;

    for i in 0..bytes.len() {
        if bytes[i] != b'1' || bytes.get(i + 1) != Some(&b'.') {
            continue;
        }
        if i > 0 && (bytes[i - 1].is_ascii_alphanumeric() || bytes[i - 1] == b'.') {
            continue;
        }
        let mut end = i + 2;
        while end < bytes.len() && (bytes[end].is_ascii_digit() || bytes[end] == b'.') {
            end += 1;
        }
        let slice = &html[i..end];
        let trimmed = slice.trim_end_matches('.');
        let tuple = parse_version_tuple(trimmed);
        // Day R Play versions are 1.8xx..1.9xx+ with at least 3 numeric segments (e.g. 1.920.1.2)
        if tuple.len() >= 3 && tuple.len() <= 4 && tuple[0] == 1 && tuple[1] >= 800 && tuple[1] <= 2999 {
            let replace = match &best {
                None => true,
                Some((cur_t, _)) => &tuple > cur_t,
            };
            if replace {
                best = Some((tuple, trimmed.to_string()));
            }
        }
    }

    best.map(|(_, s)| s)
}

pub fn check_google_play_version(installed_version: &str) -> RemoteVersionCheck {
    let url = "https://play.google.com/store/apps/details?id=com.gm_shaber.dayr&hl=en&gl=US";
    let agent = ureq::AgentBuilder::new()
        .timeout(std::time::Duration::from_secs(10))
        .build();
    let resp = match agent
        .get(url)
        .set(
            "User-Agent",
            "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36",
        )
        .call()
    {
        Ok(r) => r,
        Err(e) => return RemoteVersionCheck::Unavailable(format!("Play Store unreachable: {e}")),
    };
    let html = match resp.into_string() {
        Ok(s) => s,
        Err(e) => {
            return RemoteVersionCheck::Unavailable(format!("Play Store read failed: {e}"))
        }
    };
    let Some(remote) = extract_highest_play_version(&html) else {
        return RemoteVersionCheck::Unavailable(
            "Could not parse version string from Play Store page".to_string(),
        );
    };
    if is_version_newer(&remote, installed_version) {
        RemoteVersionCheck::UpdateAvailable { remote }
    } else {
        RemoteVersionCheck::UpToDate { remote }
    }
}

pub fn find_pc_save_dir() -> Option<PathBuf> {
    #[cfg(target_os = "windows")]
    {
        if let Ok(appdata) = std::env::var("APPDATA") {
            let p = PathBuf::from(appdata).join("DayR").join("Documents");
            if p.is_dir() {
                return Some(p);
            }
        }
    }
    #[cfg(target_os = "macos")]
    {
        if let Ok(home) = std::env::var("HOME") {
            let p = PathBuf::from(home).join("Library/Application Support/DayR/Documents");
            if p.is_dir() {
                return Some(p);
            }
        }
    }
    #[cfg(all(not(target_os = "windows"), not(target_os = "macos")))]
    {
        if let Ok(home) = std::env::var("HOME") {
            let p = PathBuf::from(home).join(".local/share/DayR/Documents");
            if p.is_dir() {
                return Some(p);
            }
        }
    }
    None
}

fn copy_dir_recursive(src: &Path, dst: &Path) -> Result<usize> {
    fs::create_dir_all(dst)?;
    let mut count = 0usize;
    for entry in fs::read_dir(src)? {
        let entry = entry?;
        let sp = entry.path();
        let dp = dst.join(entry.file_name());
        if sp.is_dir() {
            count += copy_dir_recursive(&sp, &dp)?;
        } else if sp.is_file() {
            fs::copy(&sp, &dp)?;
            count += 1;
        }
    }
    Ok(count)
}

pub fn backup_pc_saves(backup_root: &Path, version_tag: &str) -> Result<Option<(PathBuf, usize)>> {
    let Some(save_dir) = find_pc_save_dir() else {
        return Ok(None);
    };
    let entries: Vec<_> = fs::read_dir(&save_dir)?.flatten().collect();
    if entries.is_empty() {
        return Ok(None);
    }

    let safe_tag: String = version_tag
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '.' || c == '-' { c } else { '_' })
        .collect();
    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let dest = backup_root.join(format!("backup_{safe_tag}_{ts}"));
    let files = copy_dir_recursive(&save_dir, &dest)?;
    if files == 0 {
        let _ = fs::remove_dir_all(&dest);
        return Ok(None);
    }
    Ok(Some((dest, files)))
}

pub fn clear_pc_asset_cache() -> Result<usize> {
    #[cfg(target_os = "windows")]
    {
        let Ok(local) = std::env::var("LOCALAPPDATA") else {
            return Ok(0);
        };
        // Safety guard: strictly target CachedFiles under LOCALAPPDATA\DayR; never touch APPDATA\DayR\Documents.
        let cache_dir = PathBuf::from(local).join("DayR").join("CachedFiles");
        if !cache_dir.is_dir() {
            return Ok(0);
        }
        let mut removed = 0usize;
        for entry in fs::read_dir(&cache_dir)? {
            let entry = entry?;
            let p = entry.path();
            if p.is_dir() {
                fs::remove_dir_all(&p)?;
            } else if p.is_file() {
                fs::remove_file(&p)?;
            }
            removed += 1;
        }
        return Ok(removed);
    }
    #[cfg(not(target_os = "windows"))]
    {
        Ok(0)
    }
}

pub fn validate_save_backup_readable(backup_dir: &Path) -> Result<usize> {
    if !backup_dir.is_dir() {
        bail!("backup dir {} does not exist", backup_dir.display());
    }
    let mut files = 0usize;
    for e in fs::read_dir(backup_dir)? {
        if e?.path().is_file() {
            files += 1;
        }
    }
    Ok(files)
}

pub struct PreparePcReport {
    pub version_info: GameVersionInfo,
    pub previous_version: Option<GameVersionInfo>,
    pub patch_report: PatchReport,
    pub backup_info: Option<(PathBuf, usize)>,
    pub cache_cleared: usize,
    pub files_written: usize,
    pub bytes_written: u64,
    pub native_exe: Option<PathBuf>,
}

fn sha256_hex(bytes: &[u8]) -> String {
    let mut h = Sha256::new();
    h.update(bytes);
    h.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

/// Shared prepare & save-safe update pipeline used by both `dayr-cli` and `DayR-Launcher`.
pub fn prepare_pc_runtime<F>(
    source: &Path,
    out_dir: &Path,
    solar2d_dir: Option<&Path>,
    mut patch_cfg: PatchConfig,
    skip_assets: bool,
    backup_saves: bool,
    mut progress: F,
) -> Result<PreparePcReport>
where
    F: FnMut(f32, &str),
{
    progress(0.06, "Checking installed version & reading package...");
    let prev_ver = read_installed_version(out_dir);
    let raw_car = read_car_from_source(source)?;
    let src_hash = sha256_hex(&raw_car);
    let mut car = CarArchive::parse(&raw_car)?;
    if !car.round_trip_matches(&raw_car)? {
        bail!("unmodified resource.car round-trip check failed");
    }
    let version_info = detect_version_from_car(&car)?;

    let backup_info = if backup_saves {
        progress(0.12, "Backing up PC saves before applying update...");
        let backup_root = out_dir.parent().unwrap_or(out_dir).join("save-backups");
        let tag = prev_ver
            .as_ref()
            .map(|v| v.version.as_str())
            .unwrap_or(&version_info.version);
        backup_pc_saves(&backup_root, tag)?
    } else {
        None
    };

    let version_changed = prev_ver
        .as_ref()
        .map(|p| p.version != version_info.version)
        .unwrap_or(false);
    let cache_cleared = if version_changed {
        progress(0.18, "Clearing stale CachedFiles for new game version...");
        clear_pc_asset_cache().unwrap_or(0)
    } else {
        0
    };

    progress(0.25, "Applying Lua bytecode patches (signature scan)...");
    patch_cfg.target = PatchTarget::PcDesktop;
    let patch_report = apply_patches(&mut car, &patch_cfg)?;
    let patched_car = car.serialize()?;
    let patched_hash = sha256_hex(&patched_car);

    fs::create_dir_all(out_dir)?;
    let res_dir = out_dir.join("Resources");
    bootstrap::write_bootstrap_files(&res_dir, &version_info)?;
    fs::write(res_dir.join("dayr_patched.car"), &patched_car)?;

    let (files_written, bytes_written) = if skip_assets {
        (0usize, 0u64)
    } else {
        progress(0.42, "Extracting game assets while preserving Resources/mods...");
        let stats = extract_assets_from_source(source, &res_dir)?;
        (stats.files_written, stats.bytes_written)
    };

    #[cfg(target_os = "windows")]
    let native_exe = Some(installer::assemble_native_win32_app(
        out_dir,
        solar2d_dir,
        |pct, msg| progress(pct, msg),
    )?);
    #[cfg(not(target_os = "windows"))]
    let native_exe: Option<PathBuf> = {
        let _ = solar2d_dir;
        None
    };

    let manifest = serde_json::json!({
        "game_version": version_info.version,
        "version_code": version_info.version_code,
        "source_file": source.display().to_string(),
        "source_car_sha256": src_hash,
        "patched_car_sha256": patched_hash,
        "patch_config": patch_cfg,
        "applied_patches": patch_report.applied,
        "patch_warnings": patch_report.warnings,
        "modules_patched": patch_report.modules_patched,
        "total_modules": patch_report.total_modules,
        "assets_extracted_files": files_written,
        "assets_extracted_bytes": bytes_written,
    });
    fs::write(
        out_dir.join("launcher_manifest.json"),
        serde_json::to_vec_pretty(&manifest)?,
    )?;

    progress(1.0, "Deployment ready.");
    Ok(PreparePcReport {
        version_info,
        previous_version: prev_ver,
        patch_report,
        backup_info,
        cache_cleared,
        files_written,
        bytes_written,
        native_exe,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn semver_comparison_handles_multi_segment_dayr_versions() {
        assert!(is_version_newer("1.921.0", "1.920.1.2"));
        assert!(is_version_newer("1.920.1.10", "1.920.1.2"));
        assert!(is_version_newer("1.920.2.0", "1.920.1.2"));
        assert!(!is_version_newer("1.920.1.2", "1.920.1.2"));
        assert!(!is_version_newer("1.914.1.2", "1.920.1.2"));
    }

    #[test]
    fn play_store_version_extractor_picks_valid_highest_version() {
        let html = r#"stuff "1.914.1.2" old "1.2.3" noise "1.925.0.1" end"#;
        assert_eq!(
            extract_highest_play_version(html).as_deref(),
            Some("1.925.0.1")
        );
    }
}
