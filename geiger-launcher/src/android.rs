use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

use anyhow::{bail, Context, Result};

use crate::bootstrap::{render_android_main_lua, write_mod_index, MODLOADER_LUA};
use crate::car::CarArchive;
use crate::extract::read_car_from_source;
use crate::lua51::LUA51_HEADER_SIZE_T_4;
use crate::patches::{apply_patches, PatchConfig, PatchTarget};
use crate::updater::{detect_version_from_car, GameVersionInfo};

const PACKAGE_ANDROID_APK_PY: &str = include_str!("../scripts/package_android_apk.py");
const ANDROID_NATIVE_ARM64_SO: &[u8] =
    include_bytes!("../assets/android_native/arm64-v8a/libplugin.geiger_native.so");
const ANDROID_NATIVE_ARMV7_SO: &[u8] =
    include_bytes!("../assets/android_native/armeabi-v7a/libplugin.geiger_native.so");

pub struct AndroidBuildReport {
    pub output_apk: PathBuf,
    pub apk_bytes: u64,
    pub version_info: GameVersionInfo,
    pub modules_patched: usize,
    pub total_modules: usize,
    pub modloader_injected: bool,
    pub bundled_mods: usize,
    pub warnings: Vec<String>,
}

pub fn find_luac(solar2d_dir: Option<&Path>) -> Option<PathBuf> {
    let luac_name = if cfg!(target_os = "windows") {
        "luac.exe"
    } else {
        "luac"
    };

    let mut search_roots = Vec::new();
    if let Some(sd) = solar2d_dir {
        search_roots.push(if sd.is_file() {
            sd.parent()?.to_path_buf()
        } else {
            sd.to_path_buf()
        });
    }
    if let Ok(exe) = env::current_exe() {
        if let Some(p) = exe.parent() {
            search_roots.push(p.join("solar2d-runtime"));
        }
    }
    if let Ok(cwd) = env::current_dir() {
        search_roots.push(cwd.join("solar2d-runtime"));
    }

    for root in search_roots {
        if let Some(found) = find_file_recursive(&root, luac_name, 6) {
            return Some(found);
        }
    }
    None
}

fn find_file_recursive(dir: &Path, filename: &str, depth: usize) -> Option<PathBuf> {
    if !dir.is_dir() {
        return None;
    }
    let direct = dir.join(filename);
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
        if let Some(found) = find_file_recursive(&sub, filename, depth - 1) {
            return Some(found);
        }
    }
    None
}

static NEXT_LUAC_TMP_ID: AtomicUsize = AtomicUsize::new(1);

pub fn compile_lua51(luac: &Path, source: &str, tag: &str) -> Result<Vec<u8>> {
    let stamp = std::process::id();
    let seq = NEXT_LUAC_TMP_ID.fetch_add(1, Ordering::Relaxed);
    let tmp_in = env::temp_dir().join(format!("dayr_{tag}_{stamp}_{seq}.lua"));
    let tmp_out = env::temp_dir().join(format!("dayr_{tag}_{stamp}_{seq}.lu"));

    fs::write(&tmp_in, source.as_bytes())
        .with_context(|| format!("failed to write temp Lua file {}", tmp_in.display()))?;

    let status = Command::new(luac)
        .arg("-s")
        .arg("-o")
        .arg(&tmp_out)
        .arg(&tmp_in)
        .output()
        .with_context(|| format!("failed to invoke {}", luac.display()))?;

    let _ = fs::remove_file(&tmp_in);
    if !status.status.success() {
        let _ = fs::remove_file(&tmp_out);
        bail!(
            "luac compilation failed ({}): {}",
            tag,
            String::from_utf8_lossy(&status.stderr)
        );
    }

    let bytes = fs::read(&tmp_out)?;
    let _ = fs::remove_file(&tmp_out);

    if !bytes.starts_with(&LUA51_HEADER_SIZE_T_4) {
        bail!(
            "luac output for `{tag}` does not match 32-bit Lua 5.1 header (got {:?})",
            bytes.get(0..12)
        );
    }
    Ok(bytes)
}

pub fn inject_android_modloader(
    car: &mut CarArchive,
    luac: &Path,
    disable_gpgs: bool,
) -> Result<()> {
    let orig_main = car
        .get("main.lu")
        .context("main.lu missing from Android resource.car")?
        .to_vec();

    let modloader_lu = compile_lua51(luac, MODLOADER_LUA, "modloader")?;
    let wrapper_src = render_android_main_lua(disable_gpgs);
    let wrapper_main_lu = compile_lua51(luac, &wrapper_src, "android_main")?;

    upsert_car_entry(car, "dayr_orig_main.lu", orig_main);
    upsert_car_entry(car, "dayr_modloader.lu", modloader_lu);
    upsert_car_entry(car, "main.lu", wrapper_main_lu);
    Ok(())
}

fn upsert_car_entry(car: &mut CarArchive, name: &str, data: Vec<u8>) {
    if !car.set(name, data.clone()) {
        car.entries.push((name.to_string(), data));
    }
}

fn find_python() -> Option<String> {
    for cand in ["python", "python3", "py"] {
        if Command::new(cand)
            .arg("--version")
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false)
        {
            return Some(cand.to_string());
        }
    }
    None
}

pub fn build_android_apk<F>(
    source: &Path,
    output_apk: &Path,
    mods_dir: Option<&Path>,
    keystore: &Path,
    solar2d_dir: Option<&Path>,
    mut cfg: PatchConfig,
    inject_modloader: bool,
    mut progress: F,
) -> Result<AndroidBuildReport>
where
    F: FnMut(f32, &str),
{
    progress(0.05, "Reading resource.car from source package...");
    let raw_car = read_car_from_source(source)?;
    let mut car = CarArchive::parse(&raw_car)?;
    if !car.round_trip_matches(&raw_car)? {
        bail!("unmodified resource.car round-trip check failed");
    }
    let version_info = detect_version_from_car(&car)?;

    progress(0.20, "Applying Android bytecode patches...");
    cfg.target = PatchTarget::Android;
    cfg.desktop_mode = false;
    cfg.word_size_bits = 32;
    let report = apply_patches(&mut car, &cfg)?;

    let mut modloader_injected = false;
    if inject_modloader {
        let luac = find_luac(solar2d_dir).context(
            "Solar2D luac.exe not found — install portable Solar2D first to compile Android ModLoader v2",
        )?;
        progress(0.35, "Compiling and injecting ModLoader v2 into resource.car...");
        inject_android_modloader(&mut car, &luac, cfg.disable_gpgs)?;
        modloader_injected = true;
    }

    let mut bundled_mods = 0usize;
    let stamp = std::process::id();
    let mut empty_mods_stage: Option<PathBuf> = None;
    let effective_mods_dir = if let Some(mdir) = mods_dir.filter(|p| p.is_dir()) {
        bundled_mods = write_mod_index(mdir)?;
        Some(mdir.to_path_buf())
    } else {
        // Base-only APK: bundle an empty schema-2 mod_index.json so Documents/mods sync works cleanly.
        let stage = env::temp_dir().join(format!("dayr_empty_mods_{stamp}"));
        let _ = fs::remove_dir_all(&stage);
        let _ = write_mod_index(&stage)?;
        empty_mods_stage = Some(stage.clone());
        Some(stage)
    };

    let patched_car = car.serialize()?;
    let tmp_car = env::temp_dir().join(format!("dayr_android_car_{stamp}.car"));
    let tmp_py = env::temp_dir().join(format!("dayr_pkg_android_{stamp}.py"));
    let tmp_native_dir = env::temp_dir().join(format!("dayr_android_native_{stamp}"));

    fs::write(&tmp_car, &patched_car)?;
    fs::write(&tmp_py, PACKAGE_ANDROID_APK_PY.as_bytes())?;
    let _ = fs::remove_dir_all(&tmp_native_dir);
    for (abi, so_bytes) in [
        ("arm64-v8a", ANDROID_NATIVE_ARM64_SO),
        ("armeabi-v7a", ANDROID_NATIVE_ARMV7_SO),
    ] {
        let abi_dir = tmp_native_dir.join(abi);
        fs::create_dir_all(&abi_dir)?;
        fs::write(abi_dir.join("libplugin.geiger_native.so"), so_bytes)?;
    }

    let py = find_python().context(
        "Python interpreter not found on PATH (required for Android APK merge/align/v2-sign)",
    )?;

    progress(0.55, "Merging, aligning, and signing Android APK (v1 + v2)...");
    let mut cmd = Command::new(&py);
    cmd.arg(&tmp_py)
        .arg("--source")
        .arg(source)
        .arg("--car")
        .arg(&tmp_car)
        .arg("--native-libs-dir")
        .arg(&tmp_native_dir)
        .arg("--keystore")
        .arg(keystore)
        .arg("--out")
        .arg(output_apk);
    if let Some(mdir) = effective_mods_dir.as_ref().filter(|p| p.is_dir()) {
        cmd.arg("--mods-dir").arg(mdir);
    }

    let out = cmd.output();
    let _ = fs::remove_file(&tmp_car);
    let _ = fs::remove_file(&tmp_py);
    let _ = fs::remove_dir_all(&tmp_native_dir);
    if let Some(stage) = empty_mods_stage {
        let _ = fs::remove_dir_all(&stage);
    }

    let out = out.context("failed to invoke package_android_apk.py")?;
    if !out.status.success() {
        bail!(
            "Android APK packager failed:\n{}\n{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
    }

    let apk_bytes = fs::metadata(output_apk)
        .with_context(|| format!("output APK missing at {}", output_apk.display()))?
        .len();
    progress(1.0, &format!("Android APK ready: {}", output_apk.display()));

    Ok(AndroidBuildReport {
        output_apk: output_apk.to_path_buf(),
        apk_bytes,
        version_info,
        modules_patched: report.modules_patched,
        total_modules: report.total_modules,
        modloader_injected,
        bundled_mods,
        warnings: report.warnings,
    })
}
