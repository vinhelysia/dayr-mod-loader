use std::collections::{HashMap, HashSet};
use std::fs;
use std::io::{Read, Write};
use std::path::{Component, Path, PathBuf};

use anyhow::{bail, Context, Result};

pub const SOLAR2D_VERSION: &str = "2026.3739";
pub const SOLAR2D_WIN_MSI_URL: &str =
    "https://github.com/coronalabs/corona/releases/download/3739/Solar2D-Windows-2026.3739.msi";
pub const SOLAR2D_MAC_DMG_URL: &str =
    "https://github.com/coronalabs/corona/releases/download/3739/Solar2D-macOS-2026.3739.dmg";

#[cfg(target_os = "windows")]
const WIN32_PLUGINS: &[(&str, &str)] = &[
    (
        "plugin_utf8.dll",
        "https://github.com/coronalabs/com.coronalabs-plugin.utf8/releases/download/v6/2020.3627-win32-sim.tgz",
    ),
    (
        "plugin_bit.dll",
        "https://github.com/coronalabs/com.coronalabs-plugin.bit/releases/download/v5/2020.3627-win32-sim.tgz",
    ),
    (
        "plugin_memoryBitmap.dll",
        "https://github.com/coronalabs/com.coronalabs-plugin.memoryBitmap/releases/download/v7/2020.3627-win32-sim.tgz",
    ),
];

fn download_file<F>(url: &str, dest: &Path, mut progress: F) -> Result<()>
where
    F: FnMut(f32, &str),
{
    progress(0.02, &format!("Connecting to {url}..."));
    let resp = ureq::get(url)
        .set("User-Agent", "dayr-launcher/0.1")
        .call()
        .with_context(|| format!("HTTP download failed for {url}"))?;

    let total: Option<u64> = resp
        .header("Content-Length")
        .and_then(|v| v.parse::<u64>().ok());

    let mut reader = resp.into_reader();
    let mut out = fs::File::create(dest)
        .with_context(|| format!("failed to create temp file {}", dest.display()))?;

    let mut buf = vec![0u8; 64 * 1024];
    let mut downloaded = 0u64;
    let mut last_pct = 0u32;

    loop {
        let n = reader.read(&mut buf)?;
        if n == 0 {
            break;
        }
        out.write_all(&buf[..n])?;
        downloaded += n as u64;

        if let Some(tot) = total.filter(|&t| t > 0) {
            let ratio = (downloaded as f32 / tot as f32).clamp(0.0, 1.0);
            let pct = (ratio * 100.0) as u32;
            if pct >= last_pct + 2 || downloaded == tot {
                last_pct = pct;
                progress(
                    0.05 + ratio * 0.70,
                    &format!(
                        "Downloading Solar2D {SOLAR2D_VERSION}: {:.1} / {:.1} MB ({pct}%)",
                        downloaded as f64 / (1024.0 * 1024.0),
                        tot as f64 / (1024.0 * 1024.0)
                    ),
                );
            }
        }
    }
    out.flush()?;
    Ok(())
}

#[cfg(target_os = "windows")]
fn msi_long_name(raw: &str) -> &str {
    // Format: [target_short|target_long][:source_short|source_long]
    let target_part = raw.split(':').next().unwrap_or(raw);
    match target_part.split('|').nth(1) {
        Some(long) if !long.is_empty() => long,
        _ => target_part,
    }
}

#[cfg(target_os = "windows")]
fn resolve_dir_rel_path(
    dir_key: &str,
    dir_map: &HashMap<String, (Option<String>, String)>,
) -> PathBuf {
    let mut parts = Vec::new();
    let mut cur = Some(dir_key.to_string());
    let mut visited = HashSet::new();

    while let Some(key) = cur {
        if !visited.insert(key.clone()) {
            break;
        }
        let Some((parent_opt, default_dir)) = dir_map.get(&key) else {
            break;
        };
        let seg = msi_long_name(default_dir);
        let skip = seg.is_empty()
            || seg == "."
            || seg == "SourceDir"
            || key == "TARGETDIR"
            || key == "SourceDir"
            || key == "ProgramFilesFolder"
            || key == "ProgramFiles64Folder";
        if !skip {
            parts.push(seg.to_string());
        }
        cur = parent_opt.clone().filter(|p| !p.is_empty() && p != &key);
    }

    parts.reverse();
    let mut rel = PathBuf::new();
    for seg in parts {
        for comp in Path::new(&seg).components() {
            if let Component::Normal(s) = comp {
                rel.push(s);
            }
        }
    }
    rel
}

#[cfg(target_os = "windows")]
fn extract_msi_portable<F>(msi_path: &Path, target_dir: &Path, progress: &mut F) -> Result<()>
where
    F: FnMut(f32, &str),
{
    progress(0.76, "Reading MSI directory and file tables...");
    let mut pkg = msi::open(msi_path)
        .with_context(|| format!("failed to open MSI {}", msi_path.display()))?;

    let mut dir_map: HashMap<String, (Option<String>, String)> = HashMap::new();
    for row in pkg.select_rows(msi::Select::table("Directory"))? {
        let dir = row["Directory"].as_str().unwrap_or("").to_string();
        let parent = row["Directory_Parent"].as_str().map(|s| s.to_string());
        let def_dir = row["DefaultDir"].as_str().unwrap_or("").to_string();
        if !dir.is_empty() {
            dir_map.insert(dir, (parent, def_dir));
        }
    }

    let mut comp_to_dir: HashMap<String, String> = HashMap::new();
    for row in pkg.select_rows(msi::Select::table("Component"))? {
        let comp = row["Component"].as_str().unwrap_or("").to_string();
        let dir = row["Directory_"].as_str().unwrap_or("").to_string();
        if !comp.is_empty() && !dir.is_empty() {
            comp_to_dir.insert(comp, dir);
        }
    }

    let mut file_to_rel: HashMap<String, PathBuf> = HashMap::new();
    for row in pkg.select_rows(msi::Select::table("File"))? {
        let file_key = row["File"].as_str().unwrap_or("").to_string();
        let comp = row["Component_"].as_str().unwrap_or("");
        let fname_raw = row["FileName"].as_str().unwrap_or("");
        let fname = msi_long_name(fname_raw);
        if file_key.is_empty() || fname.is_empty() {
            continue;
        }
        let mut rel = comp_to_dir
            .get(comp)
            .map(|d| resolve_dir_rel_path(d, &dir_map))
            .unwrap_or_default();
        for comp_seg in Path::new(fname).components() {
            if let Component::Normal(s) = comp_seg {
                rel.push(s);
            }
        }
        file_to_rel.insert(file_key, rel);
    }

    let mut cab_streams = Vec::new();
    for row in pkg.select_rows(msi::Select::table("Media"))? {
        if let Some(cab_name) = row["Cabinet"].as_str() {
            if let Some(stream_name) = cab_name.strip_prefix('#') {
                if !stream_name.is_empty() && !cab_streams.iter().any(|s| s == stream_name) {
                    cab_streams.push(stream_name.to_string());
                }
            }
        }
    }
    if cab_streams.is_empty() {
        bail!("no embedded CAB streams found in MSI Media table");
    }

    let mut total_extracted = 0usize;
    let total_expected = file_to_rel.len().max(1);
    let stream_count = cab_streams.len();

    for (s_idx, stream_name) in cab_streams.into_iter().enumerate() {
        progress(
            0.78 + (s_idx as f32 / stream_count as f32) * 0.04,
            &format!("Reading embedded cabinet stream `{stream_name}`..."),
        );
        let mut cab_bytes = Vec::new();
        {
            let mut stream = pkg
                .read_stream(&stream_name)
                .with_context(|| format!("failed to read MSI stream `{stream_name}`"))?;
            stream.read_to_end(&mut cab_bytes)?;
        }

        let mut cabinet = cab::Cabinet::new(std::io::Cursor::new(&cab_bytes))
            .with_context(|| format!("failed to parse CAB stream `{stream_name}`"))?;

        let mut cab_files = Vec::new();
        for folder in cabinet.folder_entries() {
            for f in folder.file_entries() {
                cab_files.push(f.name().to_string());
            }
        }

        for key in cab_files {
            let Some(rel) = file_to_rel.get(&key) else {
                continue;
            };
            let dest = target_dir.join(rel);
            if let Some(parent) = dest.parent() {
                fs::create_dir_all(parent)?;
            }
            let mut reader = cabinet
                .read_file(&key)
                .with_context(|| format!("failed to read `{key}` from CAB `{stream_name}`"))?;
            let mut out = fs::File::create(&dest)
                .with_context(|| format!("failed to write {}", dest.display()))?;
            std::io::copy(&mut reader, &mut out)?;
            total_extracted += 1;

            if total_extracted % 150 == 0 || total_extracted == total_expected {
                let frac = (total_extracted as f32 / total_expected as f32).clamp(0.0, 1.0);
                progress(
                    0.80 + frac * 0.17,
                    &format!("Extracting Solar2D files ({total_extracted}/{total_expected})..."),
                );
            }
        }
    }

    Ok(())
}

#[cfg(target_os = "windows")]
pub fn install_portable_solar2d<F>(target_dir: &Path, mut progress: F) -> Result<PathBuf>
where
    F: FnMut(f32, &str),
{
    if let Some(existing) = crate::runtime::find_binary_recursive(target_dir, 5) {
        progress(1.0, &format!("Solar2D already present at {}", existing.display()));
        return Ok(existing);
    }

    fs::create_dir_all(target_dir)
        .with_context(|| format!("failed to create {}", target_dir.display()))?;

    let tmp_msi = std::env::temp_dir().join(format!("Solar2D-Windows-{SOLAR2D_VERSION}.msi"));
    let reuse_cached = if let Ok(meta) = fs::metadata(&tmp_msi) {
        if meta.len() >= 200 * 1024 * 1024 {
            let mut hdr = [0u8; 8];
            fs::File::open(&tmp_msi)
                .and_then(|mut f| f.read_exact(&mut hdr))
                .map(|_| hdr == [0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1])
                .unwrap_or(false)
        } else {
            false
        }
    } else {
        false
    };

    if reuse_cached {
        progress(0.75, "Using cached Solar2D MSI installer...");
    } else {
        let dl_res = download_file(SOLAR2D_WIN_MSI_URL, &tmp_msi, &mut progress);
        if let Err(e) = dl_res {
            let _ = fs::remove_file(&tmp_msi);
            return Err(e);
        }
    }

    let ext_res = extract_msi_portable(&tmp_msi, target_dir, &mut progress);
    if let Err(e) = ext_res {
        return Err(e);
    }
    let _ = fs::remove_file(&tmp_msi);

    progress(0.98, "Locating unpacked Solar2D executable...");
    let exe = crate::runtime::find_binary_recursive(target_dir, 5).with_context(|| {
        format!(
            "MSI extracted, but no Solar2D.exe or Corona Simulator.exe was found inside {}",
            target_dir.display()
        )
    })?;

    progress(1.0, &format!("Portable Solar2D ready: {}", exe.display()));
    Ok(exe)
}

#[cfg(target_os = "macos")]
pub fn install_portable_solar2d<F>(target_dir: &Path, mut progress: F) -> Result<PathBuf>
where
    F: FnMut(f32, &str),
{
    fs::create_dir_all(target_dir)?;
    let dmg_path = target_dir.join(format!("Solar2D-macOS-{SOLAR2D_VERSION}.dmg"));
    if !dmg_path.exists() {
        download_file(SOLAR2D_MAC_DMG_URL, &dmg_path, &mut progress)?;
    }
    bail!(
        "Downloaded {} — open the DMG and drag Solar2D into /Applications/Solar2D/ (or inside {}).",
        dmg_path.display(),
        target_dir.display()
    );
}

#[cfg(all(not(target_os = "windows"), not(target_os = "macos")))]
pub fn install_portable_solar2d<F>(target_dir: &Path, mut progress: F) -> Result<PathBuf>
where
    F: FnMut(f32, &str),
{
    progress(0.0, "Linux requires a local Solar2D desktop binary.");
    bail!(
        "Prebuilt Linux binaries are not bundled in GitHub release {SOLAR2D_VERSION}. Build Solar2D for Linux from https://github.com/coronalabs/corona and place `Solar2D` in {} or PATH.",
        target_dir.display()
    );
}

pub fn find_win32_template_zip(root: &Path) -> Option<PathBuf> {
    let search_root = if root.is_file() {
        root.parent()?
    } else {
        root
    };
    if !search_root.is_dir() {
        return None;
    }
    let direct = search_root
        .join("Resources")
        .join("AppTemplates")
        .join("Win32")
        .join("Template.zip");
    if direct.is_file() {
        return Some(direct);
    }
    find_template_recursive(search_root, 5)
}

fn find_template_recursive(dir: &Path, depth: usize) -> Option<PathBuf> {
    let direct = dir
        .join("Resources")
        .join("AppTemplates")
        .join("Win32")
        .join("Template.zip");
    if direct.is_file() {
        return Some(direct);
    }
    if depth == 0 {
        return None;
    }
    let rd = fs::read_dir(dir).ok()?;
    let mut subdirs: Vec<PathBuf> = rd
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_dir())
        .collect();
    subdirs.sort();
    for sub in subdirs {
        if let Some(found) = find_template_recursive(&sub, depth - 1) {
            return Some(found);
        }
    }
    None
}

#[cfg(target_os = "windows")]
pub fn locate_win32_template(runtime_dir: &Path, solar2d_dir: Option<&Path>) -> Option<PathBuf> {
    let mut candidates = Vec::new();
    if let Some(sd) = solar2d_dir {
        candidates.push(sd.to_path_buf());
    }
    if let Some(rt_parent) = runtime_dir.parent() {
        candidates.push(rt_parent.join("solar2d-runtime"));
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(parent) = exe.parent() {
            candidates.push(parent.join("solar2d-runtime"));
        }
    }
    if let Ok(cwd) = std::env::current_dir() {
        candidates.push(cwd.join("solar2d-runtime"));
    }
    if let Ok(env_bin) = std::env::var("SOLAR2D_BIN") {
        candidates.push(PathBuf::from(env_bin));
    }
    if let Some(detected) = crate::runtime::find_solar2d(solar2d_dir, Some(runtime_dir)) {
        candidates.push(detected);
    }
    for cand in candidates {
        if let Some(found) = find_win32_template_zip(&cand) {
            return Some(found);
        }
    }
    None
}

#[cfg(target_os = "windows")]
fn download_plugin_tgz_dlls(url: &str, dest_dir: &Path) -> Result<()> {
    let resp = ureq::get(url)
        .set("User-Agent", "dayr-launcher/0.1")
        .call()
        .with_context(|| format!("failed to download plugin from {url}"))?;
    let mut reader = resp.into_reader();
    let gz = flate2::read::GzDecoder::new(&mut reader);
    let mut archive = tar::Archive::new(gz);
    for entry in archive.entries()? {
        let mut entry = entry?;
        if !entry.header().entry_type().is_file() {
            continue;
        }
        let entry_path = entry.path()?;
        let Some(fname) = entry_path.file_name().and_then(|s| s.to_str()) else {
            continue;
        };
        if !fname.to_ascii_lowercase().ends_with(".dll") {
            continue;
        }
        let dest = dest_dir.join(fname);
        let mut out = fs::File::create(&dest)
            .with_context(|| format!("failed to write {}", dest.display()))?;
        std::io::copy(&mut entry, &mut out)?;
    }
    Ok(())
}

#[cfg(target_os = "windows")]
pub fn assemble_native_win32_app<F>(
    runtime_dir: &Path,
    solar2d_dir: Option<&Path>,
    mut progress: F,
) -> Result<PathBuf>
where
    F: FnMut(f32, &str),
{
    let template_zip = locate_win32_template(runtime_dir, solar2d_dir).context(
        "Solar2D Win32 Template.zip not found — run `install-runtime` (or click GET PORTABLE SOLAR2D) first",
    )?;

    fs::create_dir_all(runtime_dir)?;
    fs::create_dir_all(runtime_dir.join("Resources"))?;

    progress(0.84, "Unpacking Solar2D native Win32 desktop shell...");
    let zfile = fs::File::open(&template_zip)
        .with_context(|| format!("failed to open {}", template_zip.display()))?;
    let mut zip = zip::ZipArchive::new(zfile)?;

    for i in 0..zip.len() {
        let mut entry = zip.by_index(i)?;
        let name = entry.name().replace('\\', "/");
        if name.ends_with('/') {
            continue;
        }
        let dest = if name.eq_ignore_ascii_case("Corona.App.exe") {
            runtime_dir.join("DayR.exe")
        } else {
            let mut safe = runtime_dir.to_path_buf();
            for comp in Path::new(&name).components() {
                match comp {
                    Component::Normal(seg) => safe.push(seg),
                    _ => bail!("unsafe template archive entry `{name}`"),
                }
            }
            safe
        };
        if dest.is_file() && dest.metadata().map(|m| m.len()).ok() == Some(entry.size()) {
            continue;
        }
        if let Some(parent) = dest.parent() {
            fs::create_dir_all(parent)?;
        }
        let mut out = fs::File::create(&dest)
            .with_context(|| format!("failed to write {}", dest.display()))?;
        std::io::copy(&mut entry, &mut out)?;
    }

    // Copy 32-bit VC14 CRT DLLs bundled in Solar2D alongside DayR.exe
    let mut search_anc = template_zip.parent();
    for _ in 0..5 {
        let Some(dir) = search_anc else { break };
        if dir.join("vcruntime140.dll").is_file() {
            for crt in ["vcruntime140.dll", "msvcp140.dll"] {
                let src = dir.join(crt);
                let dst = runtime_dir.join(crt);
                if src.is_file() {
                    let same = dst.is_file()
                        && src.metadata().ok().map(|m| m.len())
                            == dst.metadata().ok().map(|m| m.len());
                    if !same {
                        fs::copy(&src, &dst)?;
                    }
                }
            }
            break;
        }
        search_anc = dir.parent();
    }

    let missing_plugins: Vec<(&str, &str)> = WIN32_PLUGINS
        .iter()
        .copied()
        .filter(|(dll, _)| !runtime_dir.join(dll).is_file())
        .collect();

    if !missing_plugins.is_empty() {
        let total = missing_plugins.len() as f32;
        for (idx, (dll, url)) in missing_plugins.into_iter().enumerate() {
            progress(
                0.88 + (idx as f32 / total) * 0.10,
                &format!("Downloading native Win32 plugin `{dll}`..."),
            );
            download_plugin_tgz_dlls(url, runtime_dir)?;
            if !runtime_dir.join(dll).is_file() {
                bail!("downloaded archive from {url} did not contain `{dll}`");
            }
        }
    }

    Ok(runtime_dir.join("DayR.exe"))
}

#[cfg(not(target_os = "windows"))]
pub fn assemble_native_win32_app<F>(
    runtime_dir: &Path,
    _solar2d_dir: Option<&Path>,
    _progress: F,
) -> Result<PathBuf>
where
    F: FnMut(f32, &str),
{
    Ok(crate::runtime::resource_dir_for(runtime_dir))
}
