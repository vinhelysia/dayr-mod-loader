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
        .trim_start_matches(['v', 'V'])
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

fn backup_dir_to_root(
    save_dir: &Path,
    backup_root: &Path,
    version_tag: &str,
) -> Result<Option<(PathBuf, usize)>> {
    if !save_dir.is_dir() {
        return Ok(None);
    }
    let entries: Vec<_> = fs::read_dir(save_dir)?.flatten().collect();
    if entries.is_empty() {
        return Ok(None);
    }

    let safe_tag: String = version_tag
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '.' || c == '-' {
                c
            } else {
                '_'
            }
        })
        .collect();
    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let mut dest = backup_root.join(format!("backup_{safe_tag}_{ts}"));
    let mut n = 1u32;
    while dest.exists() {
        dest = backup_root.join(format!("backup_{safe_tag}_{ts}_{n}"));
        n += 1;
    }
    let files = copy_dir_recursive(save_dir, &dest)?;
    if files == 0 {
        let _ = fs::remove_dir_all(&dest);
        return Ok(None);
    }
    Ok(Some((dest, files)))
}

pub fn backup_pc_saves(backup_root: &Path, version_tag: &str) -> Result<Option<(PathBuf, usize)>> {
    let Some(save_dir) = find_pc_save_dir() else {
        return Ok(None);
    };
    backup_dir_to_root(&save_dir, backup_root, version_tag)
}

pub fn is_allowed_save_file(name: &str) -> bool {
    if name.is_empty() || name.contains('/') || name.contains('\\') || name.contains("..") {
        return false;
    }
    if matches!(
        name,
        "profile.txt" | "profile_backup.txt" | "setting.lua" | "config.cfg" | "settings.json"
    ) {
        return true;
    }
    if let Some(rest) = name.strip_prefix("data_") {
        if let Some(digits) = rest.strip_suffix("_backup.txt") {
            return !digits.is_empty() && digits.chars().all(|c| c.is_ascii_digit());
        }
        if let Some(digits) = rest.strip_suffix(".txt") {
            return !digits.is_empty() && digits.chars().all(|c| c.is_ascii_digit());
        }
    }
    if let Some(rest) = name.strip_prefix("moddata_") {
        if let Some(id) = rest.strip_suffix(".json") {
            return !id.is_empty()
                && id.len() <= 64
                && id
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-');
        }
    }
    false
}

/// Export all Day R save files in `save_dir` into a portable `.zip` compatible with Android `DayRModManager`.
pub const SAVE_META_FILE: &str = "dayr_save_meta.json";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SavedModRef {
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub version: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct SaveMetaFile {
    schema: u32,
    mods: Vec<SavedModRef>,
}

pub fn export_pc_saves_zip(save_dir: &Path, out_zip: &Path) -> Result<usize> {
    export_pc_saves_zip_with_mods(save_dir, out_zip, None)
}

pub fn export_pc_saves_zip_with_mods(
    save_dir: &Path,
    out_zip: &Path,
    active_mods: Option<&[SavedModRef]>,
) -> Result<usize> {
    if !save_dir.is_dir() {
        bail!("PC save directory not found: {}", save_dir.display());
    }
    let mut entries: Vec<(String, PathBuf)> = Vec::new();
    for entry in fs::read_dir(save_dir)? {
        let entry = entry?;
        let p = entry.path();
        if !p.is_file() {
            continue;
        }
        let Some(name) = p.file_name().and_then(|s| s.to_str()) else {
            continue;
        };
        if is_allowed_save_file(name) {
            entries.push((name.to_string(), p));
        }
    }
    entries.sort_by(|a, b| a.0.cmp(&b.0));
    if entries.is_empty() {
        bail!("No save files found in {}", save_dir.display());
    }

    if let Some(parent) = out_zip.parent() {
        fs::create_dir_all(parent)?;
    }
    let tmp_zip = out_zip.with_extension("zip.tmp");
    let file = fs::File::create(&tmp_zip)?;
    let mut zw = zip::ZipWriter::new(file);
    let opts = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated);

    for (name, path) in &entries {
        zw.start_file(name, opts)?;
        let bytes = fs::read(path)?;
        std::io::Write::write_all(&mut zw, &bytes)?;
    }
    if let Some(mods) = active_mods {
        let meta = SaveMetaFile {
            schema: 1,
            mods: mods.to_vec(),
        };
        let meta_bytes = serde_json::to_vec_pretty(&meta)?;
        zw.start_file(SAVE_META_FILE, opts)?;
        std::io::Write::write_all(&mut zw, &meta_bytes)?;
    }
    zw.finish()?;
    if out_zip.exists() {
        fs::remove_file(out_zip)?;
    }
    fs::rename(&tmp_zip, out_zip)?;
    Ok(entries.len())
}

pub fn read_save_zip_meta(in_zip: &Path) -> Result<Option<Vec<SavedModRef>>> {
    let f = fs::File::open(in_zip)
        .with_context(|| format!("failed to open save zip {}", in_zip.display()))?;
    let mut archive = ZipArchive::new(f)
        .with_context(|| format!("invalid save zip {}", in_zip.display()))?;

    for i in 0..archive.len() {
        let mut entry = archive.by_index(i)?;
        if entry.is_dir() {
            continue;
        }
        let raw_name = entry.name().replace('\\', "/");
        if raw_name.contains("..") || raw_name.starts_with('/') {
            continue;
        }
        let leaf = if let Some((_top, rest)) = raw_name.split_once('/') {
            if rest.contains('/') {
                continue;
            }
            rest
        } else {
            raw_name.as_str()
        };
        if leaf == SAVE_META_FILE {
            let mut buf = Vec::new();
            entry.read_to_end(&mut buf)?;
            if let Ok(meta) = serde_json::from_slice::<SaveMetaFile>(&buf) {
                return Ok(Some(meta.mods));
            }
            return Ok(Some(Vec::new()));
        }
    }
    Ok(None)
}

/// Import a portable `.zip` save (from Android Save Vault or PC backup) into `save_dir` after backing up existing saves.
pub fn import_pc_saves_zip(
    in_zip: &Path,
    save_dir: &Path,
    backup_root: &Path,
) -> Result<(usize, Option<PathBuf>)> {
    let f = fs::File::open(in_zip)
        .with_context(|| format!("failed to open save zip {}", in_zip.display()))?;
    let mut archive = ZipArchive::new(f)
        .with_context(|| format!("invalid save zip {}", in_zip.display()))?;

    let mut parsed: Vec<(String, Vec<u8>)> = Vec::new();
    let mut total_bytes = 0usize;
    for i in 0..archive.len() {
        let mut entry = archive.by_index(i)?;
        if entry.is_dir() {
            continue;
        }
        let raw_name = entry.name().replace('\\', "/");
        if raw_name.contains("..") || raw_name.starts_with('/') {
            bail!("blocked unsafe path `{}` in save zip", entry.name());
        }
        // Accept root files (`data_1.txt`) or one-level folder (`Documents/data_1.txt`)
        let leaf = if let Some((_top, rest)) = raw_name.split_once('/') {
            if rest.contains('/') {
                continue;
            }
            rest
        } else {
            raw_name.as_str()
        };
        if !is_allowed_save_file(leaf) {
            continue;
        }
        let mut buf = Vec::new();
        entry.read_to_end(&mut buf)?;
        total_bytes = total_bytes.saturating_add(buf.len());
        if total_bytes > 32 * 1024 * 1024 {
            bail!("save zip exceeds 32 MB limit");
        }
        parsed.push((leaf.to_string(), buf));
    }

    if parsed.is_empty() {
        bail!("no valid save files found in `{}`", in_zip.display());
    }

    fs::create_dir_all(save_dir)?;
    let backup_dir = backup_dir_to_root(save_dir, backup_root, "pre_import")?
        .map(|(p, _)| p);

    let mut staged: Vec<(PathBuf, PathBuf)> = Vec::new();
    let stage_res: Result<()> = (|| {
        for (name, bytes) in &parsed {
            let tmp = save_dir.join(format!("{name}.dayrtmp"));
            let dst = save_dir.join(name);
            fs::write(&tmp, bytes)?;
            staged.push((tmp, dst));
        }
        Ok(())
    })();

    if let Err(e) = stage_res {
        for (tmp, _) in staged {
            let _ = fs::remove_file(tmp);
        }
        return Err(e);
    }

    for (tmp, dst) in staged {
        if dst.exists() {
            fs::remove_file(&dst)?;
        }
        fs::rename(&tmp, &dst)?;
    }

    Ok((parsed.len(), backup_dir))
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

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PcSaveBackupEntry {
    pub path: PathBuf,
    pub display_name: String,
    pub is_zip: bool,
    pub file_count: usize,
    pub total_bytes: u64,
    pub modified_secs: u64,
    pub saved_mods: Option<Vec<SavedModRef>>,
}

fn modified_unix_secs(meta: &fs::Metadata) -> u64 {
    meta.modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// Lists PC save snapshots (both `.zip` archives and auto-backup directories) under `backup_root`,
/// newest first.
pub fn list_pc_save_backups(backup_root: &Path) -> Vec<PcSaveBackupEntry> {
    let mut entries = Vec::new();
    let Ok(rd) = fs::read_dir(backup_root) else {
        return entries;
    };

    for item in rd.flatten() {
        let path = item.path();
        let Ok(meta) = item.metadata() else {
            continue;
        };
        let display_name = item.file_name().to_string_lossy().to_string();
        let modified_secs = modified_unix_secs(&meta);

        if meta.is_file()
            && path
                .extension()
                .and_then(|s| s.to_str())
                .map(|s| s.eq_ignore_ascii_case("zip"))
                .unwrap_or(false)
        {
            let saved_mods = read_save_zip_meta(&path).ok().flatten();
            let file_count = fs::File::open(&path)
                .ok()
                .and_then(|f| zip::ZipArchive::new(f).ok())
                .map(|mut arc| {
                    let mut count = 0usize;
                    for i in 0..arc.len() {
                        if let Ok(zf) = arc.by_index(i) {
                            if !zf.is_dir() {
                                if let Some(leaf) = zf.name().rsplit(['/', '\\']).next() {
                                    if is_allowed_save_file(leaf) {
                                        count += 1;
                                    }
                                }
                            }
                        }
                    }
                    count
                })
                .unwrap_or(0);
            entries.push(PcSaveBackupEntry {
                path,
                display_name,
                is_zip: true,
                file_count,
                total_bytes: meta.len(),
                modified_secs,
                saved_mods,
            });
        } else if meta.is_dir() {
            let mut file_count = 0usize;
            let mut total_bytes = 0u64;
            if let Ok(sub_rd) = fs::read_dir(&path) {
                for sub in sub_rd.flatten() {
                    let sp = sub.path();
                    if let Ok(sm) = sub.metadata() {
                        if sm.is_file() {
                            if let Some(name) = sp.file_name().and_then(|s| s.to_str()) {
                                if is_allowed_save_file(name) {
                                    file_count += 1;
                                    total_bytes = total_bytes.saturating_add(sm.len());
                                }
                            }
                        }
                    }
                }
            }
            if file_count > 0 {
                entries.push(PcSaveBackupEntry {
                    path,
                    display_name,
                    is_zip: false,
                    file_count,
                    total_bytes,
                    modified_secs,
                    saved_mods: None,
                });
            }
        }
    }

    entries.sort_by(|a, b| {
        b.modified_secs
            .cmp(&a.modified_secs)
            .then_with(|| b.display_name.cmp(&a.display_name))
    });
    entries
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

pub const APP_VERSION: &str = "1.7.0";
pub const GITHUB_LATEST_RELEASE_API: &str =
    "https://api.github.com/repos/vinhelysia/geiger-mod-loader/releases/latest";
pub const GITHUB_RELEASES_URL: &str = "https://github.com/vinhelysia/geiger-mod-loader/releases";
pub const WINDOWS_RELEASE_ASSET: &str = "Geiger-Launcher.exe";
const MIN_LAUNCHER_DOWNLOAD_BYTES: u64 = 65_536;
const MAX_LAUNCHER_DOWNLOAD_BYTES: u64 = 256 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppReleaseInfo {
    pub tag: String,
    pub version: String,
    pub name: String,
    pub html_url: String,
    pub notes: String,
    pub asset_name: Option<String>,
    pub download_url: Option<String>,
    pub asset_size: Option<u64>,
    pub expected_sha256: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AppUpdateCheck {
    UpToDate {
        current: String,
        latest: String,
    },
    UpdateAvailable {
        current: String,
        release: AppReleaseInfo,
    },
    Unavailable(String),
}

pub fn normalize_release_tag(tag: &str) -> String {
    tag.trim().trim_start_matches(['v', 'V']).to_string()
}

fn parse_sha256_digest(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    let hex_part = trimmed
        .strip_prefix("sha256:")
        .or_else(|| trimmed.strip_prefix("SHA256:"))
        .unwrap_or(trimmed);
    if hex_part.len() == 64 && hex_part.bytes().all(|b| b.is_ascii_hexdigit()) {
        Some(hex_part.to_ascii_lowercase())
    } else {
        None
    }
}

pub fn parse_github_release_json(raw_json: &str, expected_asset_name: &str) -> Result<AppReleaseInfo> {
    let val: serde_json::Value =
        serde_json::from_str(raw_json).context("invalid GitHub release JSON")?;
    let tag = val
        .get("tag_name")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .context("release JSON missing tag_name")?
        .to_string();
    let version = normalize_release_tag(&tag);
    if parse_version_tuple(&version).is_empty() {
        bail!("release tag '{tag}' does not contain a valid version number");
    }

    let name = val
        .get("name")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(&tag)
        .to_string();

    let html_url = val
        .get("html_url")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| s.starts_with("https://"))
        .unwrap_or(GITHUB_RELEASES_URL)
        .to_string();

    let notes = val
        .get("body")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim()
        .to_string();

    let mut asset_name: Option<String> = None;
    let mut download_url: Option<String> = None;
    let mut asset_size: Option<u64> = None;
    let mut expected_sha256: Option<String> = None;

    if let Some(assets) = val.get("assets").and_then(|v| v.as_array()) {
        let exact = assets.iter().find(|a| {
            a.get("name")
                .and_then(|v| v.as_str())
                .map(|n| n.eq_ignore_ascii_case(expected_asset_name))
                .unwrap_or(false)
        });
        let matched = exact.or_else(|| {
            if expected_asset_name.to_ascii_lowercase().ends_with(".exe") {
                assets.iter().find(|a| {
                    a.get("name")
                        .and_then(|v| v.as_str())
                        .map(|n| {
                            let lower = n.to_ascii_lowercase();
                            lower.ends_with(".exe") && lower.contains("launcher")
                        })
                        .unwrap_or(false)
                })
            } else {
                None
            }
        });

        if let Some(asset) = matched {
            let a_name = asset
                .get("name")
                .and_then(|v| v.as_str())
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_string);
            let a_url = asset
                .get("browser_download_url")
                .and_then(|v| v.as_str())
                .map(str::trim)
                .filter(|s| s.starts_with("https://"))
                .map(str::to_string);
            if a_url.is_some() {
                asset_name = a_name;
                download_url = a_url;
                asset_size = asset.get("size").and_then(|v| v.as_u64());
                expected_sha256 = asset
                    .get("digest")
                    .and_then(|v| v.as_str())
                    .and_then(parse_sha256_digest);
            }
        }
    }

    Ok(AppReleaseInfo {
        tag,
        version,
        name,
        html_url,
        notes,
        asset_name,
        download_url,
        asset_size,
        expected_sha256,
    })
}

pub fn evaluate_app_update(current_version: &str, release: AppReleaseInfo) -> AppUpdateCheck {
    let current = normalize_release_tag(current_version);
    if is_version_newer(&release.version, &current) {
        AppUpdateCheck::UpdateAvailable { current, release }
    } else {
        AppUpdateCheck::UpToDate {
            current,
            latest: release.version,
        }
    }
}

pub fn check_github_app_update(current_version: &str) -> AppUpdateCheck {
    let agent = ureq::AgentBuilder::new()
        .timeout(std::time::Duration::from_secs(12))
        .build();
    let ua = format!("Geiger-Launcher/{}", normalize_release_tag(current_version));
    let resp = match agent
        .get(GITHUB_LATEST_RELEASE_API)
        .set("User-Agent", &ua)
        .set("Accept", "application/vnd.github+json")
        .set("X-GitHub-Api-Version", "2022-11-28")
        .call()
    {
        Ok(r) => r,
        Err(ureq::Error::Status(404, _)) => {
            return AppUpdateCheck::Unavailable("No GitHub releases published yet".to_string());
        }
        Err(ureq::Error::Status(403 | 429, _)) => {
            return AppUpdateCheck::Unavailable("GitHub API rate limit reached".to_string());
        }
        Err(e) => {
            return AppUpdateCheck::Unavailable(format!("GitHub unreachable: {e}"));
        }
    };

    let body = match resp.into_string() {
        Ok(s) => s,
        Err(e) => {
            return AppUpdateCheck::Unavailable(format!("GitHub response read failed: {e}"));
        }
    };

    match parse_github_release_json(&body, WINDOWS_RELEASE_ASSET) {
        Ok(release) => evaluate_app_update(current_version, release),
        Err(e) => AppUpdateCheck::Unavailable(format!("Invalid release metadata: {e}")),
    }
}

fn updater_sibling_path(base: &Path, suffix: &str) -> PathBuf {
    let mut os = base.as_os_str().to_os_string();
    os.push(suffix);
    PathBuf::from(os)
}

pub fn cleanup_stale_updater_files(current_exe: &Path) {
    for suffix in [".old", ".new", ".download.tmp"] {
        let p = updater_sibling_path(current_exe, suffix);
        if p.is_file() {
            let _ = fs::remove_file(p);
        }
    }
}

pub fn download_launcher_update<F>(
    release: &AppReleaseInfo,
    current_exe: &Path,
    mut on_progress: F,
) -> Result<PathBuf>
where
    F: FnMut(f32, String),
{
    use std::io::Write;

    let url = release
        .download_url
        .as_deref()
        .context("GitHub release has no Geiger-Launcher.exe asset")?;
    if !url.starts_with("https://") {
        bail!("refusing non-HTTPS update URL");
    }

    on_progress(0.05, format!("Connecting to GitHub for v{}...", release.version));
    let agent = ureq::AgentBuilder::new()
        .timeout(std::time::Duration::from_secs(60))
        .build();
    let resp = agent
        .get(url)
        .set("User-Agent", &format!("Geiger-Launcher/{APP_VERSION}"))
        .call()
        .with_context(|| format!("failed to download update from {url}"))?;

    let content_len = resp
        .header("Content-Length")
        .and_then(|s| s.parse::<u64>().ok())
        .or(release.asset_size);

    if let Some(expected_len) = content_len {
        if expected_len > MAX_LAUNCHER_DOWNLOAD_BYTES {
            bail!("update binary exceeds 256 MB limit ({expected_len} bytes)");
        }
    }

    let tmp_path = updater_sibling_path(current_exe, ".download.tmp");
    let staged_path = updater_sibling_path(current_exe, ".new");
    let _ = fs::remove_file(&tmp_path);

    let download_res: Result<()> = (|| {
        let mut reader = resp.into_reader();
        let mut out = fs::File::create(&tmp_path)
            .with_context(|| format!("failed to create {}", tmp_path.display()))?;
        let mut hasher = Sha256::new();
        let mut buf = [0u8; 65_536];
        let mut total: u64 = 0;
        let mut magic = [0u8; 2];
        let mut magic_len = 0usize;

        loop {
            let n = reader.read(&mut buf)?;
            if n == 0 {
                break;
            }
            if magic_len < 2 {
                let take = (2 - magic_len).min(n);
                magic[magic_len..magic_len + take].copy_from_slice(&buf[..take]);
                magic_len += take;
            }
            total += n as u64;
            if total > MAX_LAUNCHER_DOWNLOAD_BYTES {
                bail!("downloaded update exceeds 256 MB limit");
            }
            out.write_all(&buf[..n])?;
            hasher.update(&buf[..n]);

            if let Some(len) = content_len.filter(|&l| l > 0) {
                let frac = (total as f32 / len as f32).clamp(0.0, 1.0);
                let mb_done = total as f32 / (1024.0 * 1024.0);
                let mb_total = len as f32 / (1024.0 * 1024.0);
                on_progress(
                    0.1 + frac * 0.85,
                    format!("Downloading v{} ({mb_done:.1} / {mb_total:.1} MB)...", release.version),
                );
            } else {
                let mb_done = total as f32 / (1024.0 * 1024.0);
                on_progress(
                    0.5,
                    format!("Downloading v{} ({mb_done:.1} MB)...", release.version),
                );
            }
        }
        out.flush()?;

        if total < MIN_LAUNCHER_DOWNLOAD_BYTES {
            bail!("downloaded file too small ({total} bytes)");
        }
        #[cfg(target_os = "windows")]
        if magic_len < 2 || &magic != b"MZ" {
            bail!("downloaded file is not a valid Windows executable (missing MZ header)");
        }

        if let Some(expected) = release.expected_sha256.as_deref() {
            let actual = format!("{:x}", hasher.finalize());
            if !actual.eq_ignore_ascii_case(expected) {
                bail!("SHA-256 mismatch: expected {expected}, got {actual}");
            }
        }
        Ok(())
    })();

    if let Err(e) = download_res {
        let _ = fs::remove_file(&tmp_path);
        return Err(e);
    }

    if staged_path.exists() {
        let _ = fs::remove_file(&staged_path);
    }
    fs::rename(&tmp_path, &staged_path)
        .with_context(|| format!("failed to stage update at {}", staged_path.display()))?;
    on_progress(0.98, format!("Verified v{}, preparing restart...", release.version));
    Ok(staged_path)
}

fn validate_cmd_path(path: &Path) -> Result<String> {
    let s = path
        .to_str()
        .context("executable path is not valid UTF-8")?;
    if s.is_empty() || s.contains('\r') || s.contains('\n') || s.contains('"') {
        bail!("unsafe path characters for self-updater: {s}");
    }
    Ok(s.to_string())
}

pub fn build_windows_self_replace_script(
    pid: u32,
    current_exe: &Path,
    staged_exe: &Path,
) -> Result<String> {
    let target = validate_cmd_path(current_exe)?;
    let staged = validate_cmd_path(staged_exe)?;
    let backup = format!("{target}.old");
    Ok(format!(
        "@echo off\r\n\
setlocal\r\n\
set \"TARGET={target}\"\r\n\
set \"STAGED={staged}\"\r\n\
set \"BACKUP={backup}\"\r\n\
set /a COUNT=0\r\n\
:wait_loop\r\n\
tasklist /FI \"PID eq {pid}\" /FO CSV /NH 2>NUL | find \"\\\"{pid}\\\"\" >NUL\r\n\
if %errorlevel%==0 (\r\n\
  set /a COUNT+=1\r\n\
  if %COUNT% GEQ 60 goto do_replace\r\n\
  ping -n 2 127.0.0.1 >NUL\r\n\
  goto wait_loop\r\n\
)\r\n\
:do_replace\r\n\
if exist \"%BACKUP%\" del /F /Q \"%BACKUP%\" >NUL 2>&1\r\n\
if exist \"%TARGET%\" move /Y \"%TARGET%\" \"%BACKUP%\" >NUL 2>&1\r\n\
move /Y \"%STAGED%\" \"%TARGET%\" >NUL 2>&1\r\n\
if errorlevel 1 (\r\n\
  if exist \"%BACKUP%\" move /Y \"%BACKUP%\" \"%TARGET%\" >NUL 2>&1\r\n\
  goto cleanup\r\n\
)\r\n\
start \"\" \"%TARGET%\"\r\n\
if exist \"%BACKUP%\" del /F /Q \"%BACKUP%\" >NUL 2>&1\r\n\
:cleanup\r\n\
(goto) 2>NUL & del \"%~f0\"\r\n"
    ))
}

#[cfg(target_os = "windows")]
pub fn launch_windows_self_replace(current_exe: &Path, staged_exe: &Path) -> Result<()> {
    use std::os::windows::process::CommandExt;

    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let pid = std::process::id();
    let script = build_windows_self_replace_script(pid, current_exe, staged_exe)?;
    let script_path = std::env::temp_dir().join(format!("geiger_launcher_update_{pid}.cmd"));
    fs::write(&script_path, script)
        .with_context(|| format!("failed to write updater script {}", script_path.display()))?;

    std::process::Command::new("cmd.exe")
        .args(["/C", &script_path.to_string_lossy()])
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .context("failed to launch detached updater script")?;
    Ok(())
}

#[cfg(not(target_os = "windows"))]
pub fn launch_windows_self_replace(_current_exe: &Path, staged_exe: &Path) -> Result<()> {
    bail!(
        "Automatic binary replacement is only supported on Windows. Staged file saved at {} (or download from {GITHUB_RELEASES_URL}).",
        staged_exe.display()
    )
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

    #[test]
    fn save_zip_export_import_round_trip_and_auto_backup() {
        let base = std::env::temp_dir().join(format!("dayr_save_zip_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        let save_a = base.join("save_a");
        let save_b = base.join("save_b");
        let backups = base.join("backups");
        fs::create_dir_all(&save_a).unwrap();
        fs::create_dir_all(&save_b).unwrap();

        fs::write(save_a.join("data_1.txt"), b"SAVE_PAYLOAD_1").unwrap();
        fs::write(save_a.join("profile.txt"), b"PROFILE_1").unwrap();
        fs::write(save_a.join("moddata_relics.json"), b"{\"found\":3}").unwrap();
        fs::write(save_a.join("moddata_.json"), b"BAD").unwrap();
        fs::write(save_a.join("moddata_bad space.json"), b"BAD").unwrap();
        fs::write(save_a.join("ignored.log"), b"IGNORE").unwrap();

        let zip_path = base.join("exported_save.zip");
        let exported = export_pc_saves_zip(&save_a, &zip_path).unwrap();
        assert_eq!(exported, 3);

        fs::write(save_b.join("data_1.txt"), b"OLD_SAVE_B").unwrap();
        let (imported, backup_dir) = import_pc_saves_zip(&zip_path, &save_b, &backups).unwrap();
        assert_eq!(imported, 3);
        let bdir = backup_dir.expect("expected pre_import backup dir");
        assert_eq!(fs::read(bdir.join("data_1.txt")).unwrap(), b"OLD_SAVE_B");
        assert_eq!(fs::read(save_b.join("data_1.txt")).unwrap(), b"SAVE_PAYLOAD_1");
        assert_eq!(fs::read(save_b.join("profile.txt")).unwrap(), b"PROFILE_1");
        assert_eq!(fs::read(save_b.join("moddata_relics.json")).unwrap(), b"{\"found\":3}");
        assert!(!save_b.join("moddata_.json").exists());
        assert!(!save_b.join("moddata_bad space.json").exists());
        assert!(!save_b.join("ignored.log").exists());

        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn save_zip_meta_round_trip_and_import_ignores_meta_file() {
        let base = std::env::temp_dir().join(format!("dayr_save_meta_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        let save_a = base.join("save_a");
        let save_b = base.join("save_b");
        let backups = base.join("backups");
        fs::create_dir_all(&save_a).unwrap();
        fs::create_dir_all(&save_b).unwrap();

        fs::write(save_a.join("data_1.txt"), b"SAVE_META_1").unwrap();
        let mods = vec![SavedModRef {
            id: "arsenal_9x39".to_string(),
            name: "Arsenal 9x39".to_string(),
            version: "1.2.0".to_string(),
        }];
        let zip_path = base.join("exported_with_meta.zip");
        let exported = export_pc_saves_zip_with_mods(&save_a, &zip_path, Some(&mods)).unwrap();
        assert_eq!(exported, 1);

        let parsed_meta = read_save_zip_meta(&zip_path)
            .unwrap()
            .expect("expected dayr_save_meta.json");
        assert_eq!(parsed_meta, mods);

        let (imported, _) = import_pc_saves_zip(&zip_path, &save_b, &backups).unwrap();
        assert_eq!(imported, 1);
        assert!(save_b.join("data_1.txt").is_file());
        assert!(!save_b.join(SAVE_META_FILE).exists());

        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn list_pc_save_backups_finds_zips_with_meta_and_folder_snapshots() {
        let base = std::env::temp_dir().join(format!("dayr_list_backups_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        let save_a = base.join("save_a");
        let backups = base.join("backups");
        let dir_snap = backups.join("backup_1.920_1000");
        fs::create_dir_all(&save_a).unwrap();
        fs::create_dir_all(&dir_snap).unwrap();

        fs::write(save_a.join("data_1.txt"), b"ZIP_SAVE").unwrap();
        fs::write(dir_snap.join("profile.txt"), b"DIR_SAVE").unwrap();

        let mods = vec![SavedModRef {
            id: "test_mod".to_string(),
            name: "Test Mod".to_string(),
            version: "1.0.0".to_string(),
        }];
        let zip_path = backups.join("slot1.zip");
        export_pc_saves_zip_with_mods(&save_a, &zip_path, Some(&mods)).unwrap();

        let listed = list_pc_save_backups(&backups);
        assert_eq!(listed.len(), 2);

        let zip_entry = listed.iter().find(|e| e.is_zip).expect("expected zip entry");
        assert_eq!(zip_entry.display_name, "slot1.zip");
        assert_eq!(zip_entry.file_count, 1);
        assert_eq!(zip_entry.saved_mods.as_ref(), Some(&mods));

        let dir_entry = listed.iter().find(|e| !e.is_zip).expect("expected folder entry");
        assert_eq!(dir_entry.display_name, "backup_1.920_1000");
        assert_eq!(dir_entry.file_count, 1);
        assert!(dir_entry.saved_mods.is_none());

        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn app_version_comparison_handles_v_prefix_tags() {
        assert_eq!(parse_version_tuple("v1.3.1"), vec![1, 3, 1]);
        assert!(is_version_newer("v1.3.1", "1.3.0"));
        assert!(is_version_newer("1.4.0", "v1.3.0"));
        assert!(!is_version_newer("v1.3.0", "1.3.0"));
        assert!(!is_version_newer("v1.2.9", "1.3.0"));
    }

    #[test]
    fn four_part_patch_version_compares_correctly() {
        assert_eq!(parse_version_tuple("1.5.7.1"), vec![1, 5, 7, 1]);
        assert!(is_version_newer("1.5.7.1", "1.5.7"));
        assert!(is_version_newer("v1.5.7.1", "1.5.7"));
        assert!(is_version_newer(APP_VERSION, "1.5.7.1"));
        assert!(!is_version_newer(APP_VERSION, APP_VERSION));
        assert!(!is_version_newer("1.5.7.1", APP_VERSION));
        assert!(is_version_newer("1.7.1", APP_VERSION));
    }

    #[test]
    fn github_release_parser_extracts_windows_asset_and_sha256() {
        let json = r#"{
            "tag_name": "v1.7.0",
            "name": "v1.7.0: Self-Updater Hotfix",
            "html_url": "https://github.com/vinhelysia/geiger-mod-loader/releases/tag/v1.7.0",
            "body": "Fixes and improvements.",
            "assets": [
                {
                    "name": "GeigerModManager.apk",
                    "size": 123456,
                    "browser_download_url": "https://github.com/vinhelysia/geiger-mod-loader/releases/download/v1.7.0/GeigerModManager.apk"
                },
                {
                    "name": "Geiger-Launcher.exe",
                    "size": 9876543,
                    "digest": "sha256:0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef",
                    "browser_download_url": "https://github.com/vinhelysia/geiger-mod-loader/releases/download/v1.7.0/Geiger-Launcher.exe"
                }
            ]
        }"#;

        let info = parse_github_release_json(json, WINDOWS_RELEASE_ASSET).unwrap();
        assert_eq!(info.tag, "v1.7.0");
        assert_eq!(info.version, "1.7.0");
        assert_eq!(info.asset_name.as_deref(), Some("Geiger-Launcher.exe"));
        assert_eq!(info.asset_size, Some(9_876_543));
        assert_eq!(
            info.expected_sha256.as_deref(),
            Some("0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef")
        );

        match evaluate_app_update("1.6.1", info.clone()) {
            AppUpdateCheck::UpdateAvailable { current, release } => {
                assert_eq!(current, "1.6.1");
                assert_eq!(release.version, "1.7.0");
            }
            other => panic!("expected UpdateAvailable, got {other:?}"),
        }

        assert!(matches!(
            evaluate_app_update("1.7.0", info),
            AppUpdateCheck::UpToDate { .. }
        ));
    }

    #[test]
    fn github_release_parser_rejects_non_https_and_handles_missing_asset() {
        let json = r#"{
            "tag_name": "v1.4.0",
            "html_url": "http://insecure.example.com/release",
            "assets": [
                {
                    "name": "Geiger-Launcher.exe",
                    "browser_download_url": "http://insecure.example.com/Geiger-Launcher.exe"
                }
            ]
        }"#;
        let info = parse_github_release_json(json, WINDOWS_RELEASE_ASSET).unwrap();
        assert_eq!(info.html_url, GITHUB_RELEASES_URL);
        assert!(info.download_url.is_none());
        assert!(info.asset_name.is_none());
    }

    #[test]
    fn windows_self_replace_script_contains_rollback_and_rejects_bad_chars() {
        let script = build_windows_self_replace_script(
            4242,
            Path::new(r"C:\Games\Geiger\Geiger-Launcher.exe"),
            Path::new(r"C:\Games\Geiger\Geiger-Launcher.exe.new"),
        )
        .unwrap();
        assert!(script.contains("tasklist /FI \"PID eq 4242\""));
        assert!(script.contains("move /Y \"%TARGET%\" \"%BACKUP%\""));
        assert!(script.contains("move /Y \"%STAGED%\" \"%TARGET%\""));
        assert!(script.contains("if errorlevel 1"));
        assert!(script.contains("move /Y \"%BACKUP%\" \"%TARGET%\""));
        assert!(script.contains("start \"\" \"%TARGET%\""));
        assert!(script.contains("del \"%~f0\""));

        assert!(build_windows_self_replace_script(
            1,
            Path::new("C:\\Bad\"Quote\\Game.exe"),
            Path::new("C:\\Bad\\Game.exe.new"),
        )
        .is_err());
    }
}
