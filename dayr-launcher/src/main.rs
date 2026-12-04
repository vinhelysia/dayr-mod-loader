use std::fs;
use std::path::{Path, PathBuf};

use anyhow::Result;
use clap::{Parser, Subcommand};
use sha2::{Digest, Sha256};

use dayr_launcher::car::CarArchive;
use dayr_launcher::extract::read_car_from_source;
use dayr_launcher::patches::{verify_patch_targets, PatchConfig, PatchTarget};
use dayr_launcher::updater::{
    check_google_play_version, detect_version_from_source, find_newer_local_packages,
    find_pc_save_dir, prepare_pc_runtime, read_installed_version, RemoteVersionCheck,
};
use dayr_launcher::{android, installer, runtime};

#[derive(Parser)]
#[command(
    name = "dayr-cli",
    version,
    about = "Cross-platform PC & Android launcher CLI, save-safe updater, CAR patcher, and ModLoader v2 for Day R Survival"
)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Inspect an .xapk or .apk and verify Day R resource.car patch compatibility
    Inspect {
        /// Path to Day R .xapk or .apk
        source: PathBuf,
    },
    /// Extract game assets, patch resource.car, install ModLoader v2, and assemble DayR.exe
    Prepare {
        /// Path to Day R .xapk or .apk
        #[arg(long)]
        source: PathBuf,
        /// Target PC runtime directory
        #[arg(long, default_value = "pc-runtime")]
        out: PathBuf,
        /// Caps balance override (ignored if --no-caps is passed)
        #[arg(long, default_value_t = 2_147_483_647.0)]
        caps: f64,
        /// Disable Caps patch
        #[arg(long)]
        no_caps: bool,
        /// Disable Basic + Extra Premium unlock
        #[arg(long)]
        no_premium: bool,
        /// Disable offline shop / GPGS / Play licensing bypass
        #[arg(long)]
        no_shop_bypass: bool,
        /// Disable Caps-priced in-app purchases (real-money IAP becomes Caps)
        #[arg(long)]
        no_caps_iap: bool,
        /// Disable automatic one-time BelAZ grant
        #[arg(long)]
        no_belaz: bool,
        /// Disable unbreakable BelAZ patch
        #[arg(long)]
        no_unbreakable_belaz: bool,
        /// Disable WINDOWS=true + simulator auth + PC control patches
        #[arg(long)]
        no_desktop: bool,
        /// Lua bytecode size_t width (32 for Solar2D universal, 64 for standard 64-bit Lua 5.1)
        #[arg(long, default_value_t = 32)]
        word_size: u8,
        /// Skip re-extracting image/sound/map assets (fast re-patch of CAR and bootstrap scripts)
        #[arg(long)]
        skip_assets: bool,
        /// Optional path to portable Solar2D directory
        #[arg(long)]
        solar2d_dir: Option<PathBuf>,
    },
    /// Check installed Day R version against local packages and Google Play
    CheckUpdate {
        /// Prepared PC runtime directory
        #[arg(long, default_value = "pc-runtime")]
        dir: PathBuf,
        /// Optional directory to scan for newer .xapk/.apk packages
        #[arg(long)]
        packages_dir: Option<PathBuf>,
    },
    /// Update PC game runtime from a newer official .xapk/.apk without resetting saves or mods
    Update {
        /// Path to new official Day R .xapk or .apk
        #[arg(long)]
        source: PathBuf,
        /// Target PC runtime directory
        #[arg(long, default_value = "pc-runtime")]
        dir: PathBuf,
        /// Optional path to portable Solar2D directory
        #[arg(long)]
        solar2d_dir: Option<PathBuf>,
    },
    /// Build a standalone save-preserving signed Android APK with ModLoader v2 + enabled mods
    BuildAndroid {
        /// Path to official Day R .xapk or .apk
        #[arg(long)]
        source: PathBuf,
        /// Output signed Android APK path
        #[arg(long, default_value = "DayR_modloader_signed.apk")]
        out: PathBuf,
        /// Mods directory to bundle into APK assets/mods/
        #[arg(long)]
        mods_dir: Option<PathBuf>,
        /// Persistent PKCS#12 keystore (reused across updates so saves stay intact)
        #[arg(long, default_value = "mod_signing.p12")]
        keystore: PathBuf,
        /// Optional path to Solar2D runtime (used to locate luac.exe)
        #[arg(long)]
        solar2d_dir: Option<PathBuf>,
        /// Disable Caps patch
        #[arg(long)]
        no_caps: bool,
        /// Disable Premium unlock
        #[arg(long)]
        no_premium: bool,
        /// Disable shop/licensing bypass
        #[arg(long)]
        no_shop_bypass: bool,
        /// Disable Caps-priced in-app purchases (real-money IAP becomes Caps)
        #[arg(long)]
        no_caps_iap: bool,
        /// Disable BelAZ auto-grant
        #[arg(long)]
        no_belaz: bool,
        /// Disable unbreakable BelAZ patch
        #[arg(long)]
        no_unbreakable_belaz: bool,
        /// Skip injecting ModLoader v2 into Android resource.car
        #[arg(long)]
        no_modloader: bool,
        /// Allow Google Play Games auth (NOT recommended: triggers account ban warning when mods load)
        #[arg(long)]
        allow_gpgs: bool,
        /// Build a clean Offline No-GPGS ModLoader Base APK (no baked mods, relies on DayRModManager app)
        #[arg(long)]
        base_only: bool,
    },
    /// Download and unpack portable Solar2D desktop runtime into <out>
    InstallRuntime {
        /// Target directory for portable Solar2D runtime
        #[arg(long, default_value = "solar2d-runtime")]
        out: PathBuf,
    },
    /// Launch a prepared PC runtime directory (prefers native DayR.exe)
    Launch {
        /// Prepared PC runtime directory
        #[arg(long, default_value = "pc-runtime")]
        dir: PathBuf,
        /// Optional explicit path to Solar2D executable
        #[arg(long)]
        solar2d: Option<PathBuf>,
        /// Suppress Solar2D console window
        #[arg(long)]
        no_console: bool,
    },
    /// Check host OS, version, saves, Solar2D runtime, Android tools, and prepared runtime readiness
    Doctor {
        /// Prepared PC runtime directory to inspect
        #[arg(long, default_value = "pc-runtime")]
        dir: PathBuf,
        /// Optional explicit path to Solar2D executable
        #[arg(long)]
        solar2d: Option<PathBuf>,
    },
}

fn sha256_hex(bytes: &[u8]) -> String {
    let mut h = Sha256::new();
    h.update(bytes);
    let digest = h.finalize();
    digest.iter().map(|b| format!("{b:02x}")).collect()
}

fn load_saved_patch_config(dir: &Path) -> PatchConfig {
    let manifest_path = dir.join("launcher_manifest.json");
    if let Ok(raw) = fs::read_to_string(manifest_path) {
        if let Ok(val) = serde_json::from_str::<serde_json::Value>(&raw) {
            if let Some(cfg_val) = val.get("patch_config") {
                if let Ok(cfg) = serde_json::from_value::<PatchConfig>(cfg_val.clone()) {
                    return cfg;
                }
            }
        }
    }
    PatchConfig::default()
}

fn print_prepare_summary(out: &Path, res: &dayr_launcher::updater::PreparePcReport) {
    println!("Prepared PC runtime at: {}", out.display());
    println!(
        "Game version: {}{}",
        res.version_info.version,
        res.version_info
            .version_code
            .map(|c| format!(" (code {c})"))
            .unwrap_or_default()
    );
    if let Some((bdir, bcount)) = &res.backup_info {
        println!("Save backup: {} ({bcount} files)", bdir.display());
    }
    if res.cache_cleared > 0 {
        println!("Cleared stale CachedFiles entries: {}", res.cache_cleared);
    }
    if let Some(exe) = &res.native_exe {
        println!("Native PC executable: {}", exe.display());
    }
    println!(
        "Patched modules: {}/{}",
        res.patch_report.modules_patched, res.patch_report.total_modules
    );
    for item in &res.patch_report.applied {
        println!("  + {item}");
    }
    for warn in &res.patch_report.warnings {
        println!("  ! WARNING: {warn}");
    }
    if res.files_written > 0 {
        println!(
            "Assets extracted: {} files ({} bytes)",
            res.files_written, res.bytes_written
        );
    }
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    match cli.command {
        Commands::Inspect { source } => {
            let raw_car = read_car_from_source(&source)?;
            let car = CarArchive::parse(&raw_car)?;
            let rt_ok = car.round_trip_matches(&raw_car)?;
            verify_patch_targets(&car)?;
            let ver = detect_version_from_source(&source)?;
            println!("Source: {}", source.display());
            println!(
                "Game version: {}{}",
                ver.version,
                ver.version_code
                    .map(|c| format!(" (code {c})"))
                    .unwrap_or_default()
            );
            println!("CAR entries: {}", car.entries.len());
            println!("CAR bytes: {}", raw_car.len());
            println!("CAR SHA-256: {}", sha256_hex(&raw_car));
            println!("CAR round-trip exact: {rt_ok}");
            println!("Patch target verification: OK (all target modules valid)");
        }
        Commands::Prepare {
            source,
            out,
            caps,
            no_caps,
            no_premium,
            no_shop_bypass,
            no_caps_iap,
            no_belaz,
            no_unbreakable_belaz,
            no_desktop,
            word_size,
            skip_assets,
            solar2d_dir,
        } => {
            let cfg = PatchConfig {
                desktop_mode: !no_desktop,
                caps: if no_caps { None } else { Some(caps) },
                premium: !no_premium,
                shop_bypass: !no_shop_bypass,
                caps_iap: !no_caps_iap,
                grant_belaz: !no_belaz,
                unbreakable_belaz: !no_unbreakable_belaz,
                disable_gpgs: false,
                word_size_bits: word_size,
                target: PatchTarget::PcDesktop,
            };
            let res = prepare_pc_runtime(
                &source,
                &out,
                solar2d_dir.as_deref(),
                cfg,
                skip_assets,
                true,
                |_pct, msg| println!("{msg}"),
            )?;
            print_prepare_summary(&out, &res);
        }
        Commands::CheckUpdate { dir, packages_dir } => {
            let installed = read_installed_version(&dir)
                .map(|v| v.version)
                .unwrap_or_else(|| "0.0.0".to_string());
            println!("Installed PC version: {installed}");

            let mut scan_dirs = Vec::new();
            if let Some(pd) = packages_dir {
                scan_dirs.push(pd);
            }
            if let Some(p) = dir.parent() {
                scan_dirs.push(p.to_path_buf());
            }
            if let Ok(cwd) = std::env::current_dir() {
                scan_dirs.push(cwd);
            }
            let local_updates = find_newer_local_packages(&scan_dirs, &installed);
            if local_updates.is_empty() {
                println!("Local packages: no newer .xapk/.apk found");
            } else {
                for cand in &local_updates {
                    println!(
                        "Local update AVAILABLE: v{} -> {}",
                        cand.info.version,
                        cand.path.display()
                    );
                }
            }

            match check_google_play_version(&installed) {
                RemoteVersionCheck::UpToDate { remote } => {
                    println!("Google Play status: up to date (published: {remote})");
                }
                RemoteVersionCheck::UpdateAvailable { remote } => {
                    println!("Google Play update AVAILABLE: {remote} (installed: {installed})");
                }
                RemoteVersionCheck::Unavailable(reason) => {
                    println!("Google Play check: {reason}");
                }
            }
        }
        Commands::Update {
            source,
            dir,
            solar2d_dir,
        } => {
            let cfg = load_saved_patch_config(&dir);
            let res = prepare_pc_runtime(
                &source,
                &dir,
                solar2d_dir.as_deref(),
                cfg,
                false,
                true,
                |_pct, msg| println!("{msg}"),
            )?;
            print_prepare_summary(&dir, &res);
        }
        Commands::BuildAndroid {
            source,
            out,
            mods_dir,
            keystore,
            solar2d_dir,
            no_caps,
            no_premium,
            no_shop_bypass,
            no_caps_iap,
            no_belaz,
            no_unbreakable_belaz,
            no_modloader,
            allow_gpgs,
            base_only,
        } => {
            let effective_mods_dir = if base_only { None } else { mods_dir.as_deref() };
            let cfg = PatchConfig {
                desktop_mode: false,
                caps: if no_caps { None } else { Some(2_147_483_647.0) },
                premium: !no_premium,
                shop_bypass: !no_shop_bypass,
                caps_iap: !no_caps_iap,
                grant_belaz: !no_belaz,
                unbreakable_belaz: !no_unbreakable_belaz,
                disable_gpgs: !allow_gpgs,
                word_size_bits: 32,
                target: PatchTarget::Android,
            };
            let report = android::build_android_apk(
                &source,
                &out,
                effective_mods_dir,
                &keystore,
                solar2d_dir.as_deref(),
                cfg,
                !no_modloader,
                |_pct, msg| println!("{msg}"),
            )?;
            println!(
                "Built Android APK: {} ({} bytes)",
                report.output_apk.display(),
                report.apk_bytes
            );
            println!("Game version: {}", report.version_info.version);
            println!(
                "CAR modules patched: {}/{} (ModLoader v2: {})",
                report.modules_patched,
                report.total_modules,
                if report.modloader_injected { "YES" } else { "NO" }
            );
            println!("Bundled mod files: {}", report.bundled_mods);
            for w in &report.warnings {
                println!("  ! WARNING: {w}");
            }
        }
        Commands::InstallRuntime { out } => {
            let exe = installer::install_portable_solar2d(&out, |_pct, msg| {
                println!("{msg}");
            })?;
            println!("Solar2D installed at: {}", exe.display());
        }
        Commands::Launch {
            dir,
            solar2d,
            no_console,
        } => {
            if solar2d.is_none() {
                if let Some(native_exe) = runtime::find_native_game_exe(&dir) {
                    println!("Launching native PC game: {}", native_exe.display());
                    let mut child = runtime::spawn_native_game(&native_exe, &dir)?;
                    let status = child.wait()?;
                    if !status.success() {
                        anyhow::bail!("DayR.exe exited with status {status}");
                    }
                    return Ok(());
                }
            }
            if let Some(bin) = runtime::find_solar2d(solar2d.as_deref(), Some(&dir)) {
                println!("Launching {} -> {}", bin.display(), dir.display());
                runtime::launch_solar2d(&bin, &dir, no_console)?;
            } else {
                eprintln!("Solar2D runtime executable was not found on this machine.\n");
                eprintln!("{}", runtime::install_instructions());
                std::process::exit(2);
            }
        }
        Commands::Doctor { dir, solar2d } => {
            println!("Host OS: {} ({})", std::env::consts::OS, std::env::consts::ARCH);
            match read_installed_version(&dir) {
                Some(v) => println!(
                    "Installed game version: {}{}",
                    v.version,
                    v.version_code
                        .map(|c| format!(" (code {c})"))
                        .unwrap_or_default()
                ),
                None => println!("Installed game version: unknown"),
            }
            match find_pc_save_dir() {
                Some(sd) => println!("PC save directory: FOUND ({})", sd.display()),
                None => println!("PC save directory: none yet (created on first launch)"),
            }
            match runtime::find_native_game_exe(&dir) {
                Some(exe) => println!("Native PC executable: FOUND ({})", exe.display()),
                None => println!("Native PC executable: NOT ASSEMBLED"),
            }
            match runtime::find_solar2d(solar2d.as_deref(), Some(&dir)) {
                Some(bin) => println!("Solar2D runtime: FOUND ({})", bin.display()),
                None => {
                    println!("Solar2D runtime: NOT FOUND");
                    println!("\n{}", runtime::install_instructions());
                }
            }
            match android::find_luac(solar2d.as_deref()) {
                Some(lc) => println!("Lua 5.1 compiler (Android ModLoader): FOUND ({})", lc.display()),
                None => println!("Lua 5.1 compiler: NOT FOUND (install Solar2D runtime for Android ModLoader builds)"),
            }
            let res_dir = runtime::resource_dir_for(&dir);
            let ready = res_dir.join("main.lua").is_file()
                && res_dir.join("config.lua").is_file()
                && res_dir.join("build.settings").is_file()
                && res_dir.join("plugin_openssl_compat.lua").is_file()
                && res_dir.join("modloader.lua").is_file()
                && res_dir.join("dayr_patched.car").is_file();
            println!(
                "Prepared directory ({}): {}",
                dir.display(),
                if ready { "READY" } else { "NOT PREPARED" }
            );
        }
    }
    Ok(())
}
