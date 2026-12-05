#![cfg_attr(all(not(debug_assertions), target_os = "windows"), windows_subsystem = "windows")]

use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Child, Command};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use eframe::egui::{
    self, Align, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, Id, LayerId,
    Layout, Mesh, Order, Pos2, Rect, ResizeDirection, RichText, Sense, Stroke, TextureHandle,
    Vec2, ViewportCommand,
};
use serde::{Deserialize, Serialize};

use geiger_launcher::bootstrap::{
    delete_mod_entry, discover_mods, import_mod_archive_or_json, precompile_mods_bytecode,
    refresh_runtime_scripts, write_mod_index, write_mod_index_with_opts, DiscoveredMod, ModKind,
};
use geiger_launcher::i18n::{ui_text, Lang};
use geiger_launcher::mod_repo::{
    fetch_and_decode_thumbnail, fetch_github_mod_catalog_cached, install_dev_mod_folder,
    install_remote_mod_with_options, load_cached_catalog, resolve_bulk_update_order,
    resolve_install_order, thumbnail_cache_key, DecodedThumb, RemoteCatalogResult, RemoteModEntry,
};
use geiger_launcher::patches::{PatchConfig, PatchTarget};
use geiger_launcher::updater::{
    backup_pc_saves, check_github_app_update, check_google_play_version,
    cleanup_stale_updater_files, detect_version_from_source, download_launcher_update,
    export_pc_saves_zip_with_mods, find_newer_local_packages, find_pc_save_dir,
    import_pc_saves_zip, is_allowed_save_file, is_version_newer, launch_windows_self_replace,
    list_pc_save_backups, prepare_pc_runtime, read_installed_version, read_save_zip_meta,
    AppReleaseInfo, AppUpdateCheck, PcSaveBackupEntry, RemoteVersionCheck, SavedModRef,
    APP_VERSION, GITHUB_RELEASES_URL,
};
use geiger_launcher::{android, installer, runtime};

const BG_OBSIDIAN: Color32 = Color32::from_rgb(10, 11, 13);
const BG_BAR: Color32 = Color32::from_rgba_premultiplied(9, 10, 12, 242);
const BG_DOCK: Color32 = Color32::from_rgba_premultiplied(10, 11, 14, 244);
const BG_CARD_GLASS: Color32 = Color32::from_rgba_premultiplied(12, 14, 18, 212);
const BG_PANEL_GLASS: Color32 = Color32::from_rgba_premultiplied(12, 14, 18, 232);
const BG_SURFACE: Color32 = Color32::from_rgb(20, 23, 28);
const BORDER_STEEL: Color32 = Color32::from_rgb(42, 46, 53);
const BORDER_SUBTLE: Color32 = Color32::from_rgb(33, 36, 42);

const TEXT_BONE: Color32 = Color32::from_rgb(232, 226, 210);
const TEXT_MUTED: Color32 = Color32::from_rgb(144, 138, 124);
const TEXT_DIM: Color32 = Color32::from_rgb(98, 94, 86);

const SAND_BASE: Color32 = Color32::from_rgb(154, 136, 102);
const SAND_HOVER: Color32 = Color32::from_rgb(184, 162, 122);
const SAND_BRIGHT: Color32 = Color32::from_rgb(212, 190, 148);
const SAND_DARK: Color32 = Color32::from_rgb(122, 105, 76);

const OLIVE_READY: Color32 = Color32::from_rgb(107, 147, 85);
const RUST_WARN: Color32 = Color32::from_rgb(184, 74, 57);

#[derive(Clone, Copy, PartialEq, Eq)]
enum NavTab {
    Game,
    Mods,
    Saves,
    Patches,
    Android,
    Settings,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ModDetailTab {
    Overview,
    Source,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ModsSubTab {
    Installed,
    BrowseGitHub,
    DevMods,
}

#[derive(Serialize, Deserialize)]
struct LauncherConfig {
    source_path: String,
    runtime_dir: String,
    solar2d_dir: String,
    solar2d_override: String,
    #[serde(default)]
    android_out_apk: String,
    #[serde(default)]
    android_keystore: String,
    #[serde(default = "default_true")]
    android_modloader: bool,
    #[serde(default = "default_true")]
    android_no_gpgs: bool,
    #[serde(default)]
    android_bake_mods: bool,
    #[serde(default)]
    language: Lang,
    no_console: bool,
    desktop_mode: bool,
    enable_caps: bool,
    caps_value: String,
    premium: bool,
    shop_bypass: bool,
    grant_belaz: bool,
    unbreakable_belaz: bool,
    #[serde(default = "default_true")]
    high_ram_mode: bool,
}

fn default_true() -> bool {
    true
}

#[derive(Clone)]
struct UpdateStatusSummary {
    local_newer_pkg: Option<(PathBuf, String)>,
    remote_check: Option<RemoteVersionCheck>,
    summary_line: String,
}

enum WorkerEvent {
    Progress(f32, String),
    Done(Result<String, String>),
}

struct LauncherApp {
    base_dir: PathBuf,
    config_path: PathBuf,
    cfg: LauncherConfig,
    active_tab: NavTab,

    hero_tex: Option<TextureHandle>,
    map_thumb_tex: Option<TextureHandle>,
    wordmark_tex: Option<TextureHandle>,
    icon_tex: Option<TextureHandle>,
    textures_loaded: bool,

    mods: Vec<DiscoveredMod>,
    selected_mod_idx: Option<usize>,
    mod_detail_tab: ModDetailTab,
    mods_sub_tab: ModsSubTab,
    mod_thumbs: HashMap<String, Option<TextureHandle>>,
    remote_mods: Vec<RemoteModEntry>,
    remote_mods_status: Option<String>,
    remote_mods_error: Option<String>,
    remote_mods_loading: bool,
    remote_mods_loaded_once: bool,
    remote_mods_rx: Option<Receiver<Result<RemoteCatalogResult, String>>>,
    remote_thumb_job_tx: Sender<RemoteThumbJob>,
    remote_thumb_rx: Receiver<(String, Option<DecodedThumb>)>,
    remote_thumbs_in_flight: HashSet<String>,
    selected_remote_mod_idx: Option<usize>,
    remote_search_query: String,
    confirm_delete_entry: Option<String>,
    dev_mods: Vec<DiscoveredMod>,
    selected_dev_mod_idx: Option<usize>,
    save_backups: Vec<PcSaveBackupEntry>,
    applied_patch_cfg: Option<PatchConfig>,
    show_logs: bool,

    installed_version: String,
    source_version: Option<String>,
    save_dir_present: bool,
    modloader_ready: bool,
    luac_detected: Option<PathBuf>,
    update_status: Option<UpdateStatusSummary>,
    update_rx: Option<Receiver<UpdateStatusSummary>>,
    checking_updates: bool,
    app_update: Option<AppUpdateCheck>,
    app_update_rx: Option<Receiver<(bool, AppUpdateCheck)>>,
    checking_app_update: bool,
    app_update_dismissed: bool,

    worker_rx: Option<Receiver<WorkerEvent>>,
    busy: bool,
    auto_launch_after_worker: bool,
    close_after_worker: bool,
    progress: f32,
    status_line: String,
    logs: Vec<String>,
    detected_solar2d: Option<PathBuf>,
    native_exe: Option<PathBuf>,
    game_ready: bool,
    running_child: Option<Child>,
    running_pid: Option<u32>,
}

fn find_default_source(base_dir: &Path) -> Option<PathBuf> {
    let rd = fs::read_dir(base_dir).ok()?;
    let mut cands: Vec<PathBuf> = rd
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            if !p.is_file() {
                return false;
            }
            let name = p
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("")
                .to_lowercase();
            (name.contains("day") && (name.ends_with(".xapk") || name.ends_with(".apk")))
                && !name.contains("offline_mod_signed")
                && !name.contains("modloader_signed")
        })
        .collect();
    cands.sort();
    cands.into_iter().next()
}

fn default_base_dir() -> PathBuf {
    if let Ok(exe) = std::env::current_exe() {
        if let Some(parent) = exe.parent() {
            let is_target_dir = parent
                .file_name()
                .and_then(|s| s.to_str())
                .map(|s| s == "release" || s == "debug")
                .unwrap_or(false)
                && parent
                    .parent()
                    .and_then(|p| p.file_name())
                    .and_then(|s| s.to_str())
                    == Some("target");
            if is_target_dir {
                if let Some(ws) = parent
                    .parent()
                    .and_then(|p| p.parent())
                    .and_then(|p| p.parent())
                {
                    if ws.join("pc-runtime").is_dir() || find_default_source(ws).is_some() {
                        return ws.to_path_buf();
                    }
                }
            }
            return parent.to_path_buf();
        }
    }
    std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."))
}

fn load_or_default_config(base_dir: &Path, config_path: &Path) -> LauncherConfig {
    if let Ok(raw) = fs::read_to_string(config_path) {
        if let Ok(mut parsed) = serde_json::from_str::<LauncherConfig>(&raw) {
            if parsed.android_out_apk.trim().is_empty() {
                parsed.android_out_apk = base_dir
                    .join("Geiger_modloader_signed.apk")
                    .display()
                    .to_string();
            }
            if parsed.android_keystore.trim().is_empty() {
                parsed.android_keystore = base_dir.join("mod_signing.p12").display().to_string();
            }
            return parsed;
        }
    }
    let source_path = find_default_source(base_dir)
        .map(|p| p.display().to_string())
        .unwrap_or_default();
    LauncherConfig {
        source_path,
        runtime_dir: base_dir.join("pc-runtime").display().to_string(),
        solar2d_dir: base_dir.join("solar2d-runtime").display().to_string(),
        solar2d_override: String::new(),
        android_out_apk: base_dir
            .join("Geiger_offline_base_signed.apk")
            .display()
            .to_string(),
        android_keystore: base_dir.join("mod_signing.p12").display().to_string(),
        android_modloader: true,
        android_no_gpgs: true,
        android_bake_mods: false,
        language: Lang::En,
        no_console: true,
        desktop_mode: true,
        enable_caps: true,
        caps_value: "2147483647".to_string(),
        premium: true,
        shop_bypass: true,
        grant_belaz: true,
        unbreakable_belaz: true,
        high_ram_mode: true,
    }
}

fn open_folder(path: &Path) {
    let _ = fs::create_dir_all(path);
    #[cfg(target_os = "windows")]
    {
        let _ = Command::new("explorer").arg(path).spawn();
    }
    #[cfg(target_os = "macos")]
    {
        let _ = Command::new("open").arg(path).spawn();
    }
    #[cfg(all(not(target_os = "windows"), not(target_os = "macos")))]
    {
        let _ = Command::new("xdg-open").arg(path).spawn();
    }
}

fn open_file_in_os(path: &Path) {
    #[cfg(target_os = "windows")]
    {
        let _ = Command::new("cmd")
            .args(["/C", "start", ""])
            .arg(path)
            .spawn();
    }
    #[cfg(target_os = "macos")]
    {
        let _ = Command::new("open").arg(path).spawn();
    }
    #[cfg(all(not(target_os = "windows"), not(target_os = "macos")))]
    {
        let _ = Command::new("xdg-open").arg(path).spawn();
    }
}

fn open_url_in_browser(url: &str) {
    #[cfg(target_os = "windows")]
    {
        let _ = Command::new("cmd").args(["/C", "start", "", url]).spawn();
    }
    #[cfg(target_os = "macos")]
    {
        let _ = Command::new("open").arg(url).spawn();
    }
    #[cfg(all(not(target_os = "windows"), not(target_os = "macos")))]
    {
        let _ = Command::new("xdg-open").arg(url).spawn();
    }
}

struct RemoteThumbJob {
    cache_key: String,
    url: String,
    cache_dir: PathBuf,
}

fn texture_from_decoded_thumb(
    ctx: &egui::Context,
    tex_key: &str,
    decoded: &DecodedThumb,
) -> TextureHandle {
    let color_img = egui::ColorImage::from_rgba_unmultiplied(
        [decoded.width, decoded.height],
        &decoded.rgba,
    );
    ctx.load_texture(tex_key, color_img, egui::TextureOptions::LINEAR)
}

fn decode_thumbnail_texture(
    ctx: &egui::Context,
    tex_key: &str,
    bytes: &[u8],
) -> Option<TextureHandle> {
    let img = image::load_from_memory(bytes).ok()?;
    let w = img.width();
    let h = img.height();
    let scaled = if w > 128 || h > 128 {
        img.resize(128, 128, image::imageops::FilterType::Triangle)
    } else {
        img
    };
    let rgba = scaled.to_rgba8();
    let size = [rgba.width() as usize, rgba.height() as usize];
    let color_img = egui::ColorImage::from_rgba_unmultiplied(size, rgba.as_raw());
    Some(ctx.load_texture(tex_key, color_img, egui::TextureOptions::LINEAR))
}

fn paint_mod_thumb_at(
    painter: &egui::Painter,
    rect: Rect,
    tex: Option<&TextureHandle>,
    active: bool,
) {
    let border = if active { SAND_BASE } else { BORDER_STEEL };
    painter.rect_filled(rect, CornerRadius::same(4), BG_SURFACE);
    painter.rect_stroke(
        rect,
        CornerRadius::same(4),
        Stroke::new(1.0, border),
        egui::StrokeKind::Inside,
    );

    if let Some(t) = tex {
        let tex_sz = t.size_vec2();
        let inner = rect.shrink(3.5);
        if tex_sz.x > 0.0 && tex_sz.y > 0.0 && inner.width() > 0.0 && inner.height() > 0.0 {
            let scale = (inner.width() / tex_sz.x).min(inner.height() / tex_sz.y);
            let draw_sz = tex_sz * scale;
            let img_rect = Rect::from_center_size(rect.center(), draw_sz);
            painter.image(
                t.id(),
                img_rect,
                Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                Color32::WHITE,
            );
            return;
        }
    }

    let icon_rect = Rect::from_center_size(rect.center(), Vec2::splat((rect.width() * 0.48).max(16.0)));
    paint_icon(
        painter,
        icon_rect,
        UiIcon::Pkg,
        if active { OLIVE_READY } else { TEXT_DIM },
    );
}

fn draw_mod_thumb(ui: &mut egui::Ui, tex: Option<&TextureHandle>, size: f32, active: bool) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    paint_mod_thumb_at(ui.painter(), rect, tex, active);
}

fn paint_loading_spinner(
    painter: &egui::Painter,
    center: Pos2,
    radius: f32,
    time: f64,
    color: Color32,
) {
    let track = Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 38);
    let sw = (radius * 0.24).clamp(1.8, 3.2);
    painter.circle_stroke(center, radius, Stroke::new(sw, track));

    let base_angle = (time * 4.5) as f32;
    let segments = 14usize;
    let arc_span = std::f32::consts::TAU * 0.66;
    for i in 0..segments {
        let f0 = i as f32 / segments as f32;
        let f1 = (i + 1) as f32 / segments as f32;
        let a0 = base_angle + f0 * arc_span;
        let a1 = base_angle + f1 * arc_span;
        let alpha = (50.0 + 205.0 * f1) as u8;
        let seg_col = Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), alpha);
        let p0 = Pos2::new(center.x + radius * a0.cos(), center.y + radius * a0.sin());
        let p1 = Pos2::new(center.x + radius * a1.cos(), center.y + radius * a1.sin());
        painter.line_segment([p0, p1], Stroke::new(sw, seg_col));
    }

    let inner_r = (radius * 0.45).max(2.0);
    let inner_angle = (-time * 3.0) as f32;
    let dot_pos = Pos2::new(
        center.x + inner_r * inner_angle.cos(),
        center.y + inner_r * inner_angle.sin(),
    );
    painter.circle_filled(
        dot_pos,
        (sw * 0.6).max(1.4),
        Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 190),
    );
}

fn draw_loading_spinner(ui: &mut egui::Ui, size: f32, color: Color32) {
    ui.ctx().request_repaint();
    let time = ui.ctx().input(|i| i.time);
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    let radius = (size * 0.38).max(4.0);
    paint_loading_spinner(ui.painter(), rect.center(), radius, time, color);
}

fn paint_shimmer_bar(
    painter: &egui::Painter,
    rect: Rect,
    rounding: u8,
    time: f64,
    base: Color32,
    highlight: Color32,
) {
    if rect.width() <= 1.0 || rect.height() <= 1.0 {
        return;
    }
    painter.rect_filled(rect, CornerRadius::same(rounding), base);
    let band_w = (rect.width() * 0.34).clamp(24.0, rect.width());
    let phase = ((time * 0.85) % 1.0) as f32;
    let travel = rect.width() + band_w;
    let left = (rect.left() - band_w + phase * travel).max(rect.left());
    let right = (rect.left() - band_w + phase * travel + band_w).min(rect.right());
    if right > left + 1.0 {
        let hi_rect = Rect::from_min_max(Pos2::new(left, rect.top()), Pos2::new(right, rect.bottom()));
        let alpha = (((phase * std::f32::consts::PI).sin().max(0.15)) * 180.0) as u8;
        let sweep = Color32::from_rgba_unmultiplied(
            highlight.r(),
            highlight.g(),
            highlight.b(),
            alpha,
        );
        painter.rect_filled(hi_rect, CornerRadius::same(rounding), sweep);
    }
}

fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn lerp_u8(a: u8, b: u8, t: f32) -> u8 {
    let f = (a as f32) + ((b as f32) - (a as f32)) * t.clamp(0.0, 1.0);
    f.round().clamp(0.0, 255.0) as u8
}

fn blend_rgba(dst: &mut [u8], r: u8, g: u8, b: u8, alpha: f32) {
    let a = alpha.clamp(0.0, 1.0);
    dst[0] = lerp_u8(dst[0], r, a);
    dst[1] = lerp_u8(dst[1], g, a);
    dst[2] = lerp_u8(dst[2], b, a);
}

fn geiger_trefoil_alpha(nx: f32, ny: f32) -> f32 {
    let d = (nx * nx + ny * ny).sqrt();
    let core = 1.0 - smoothstep(0.115, 0.145, d);
    let radial = smoothstep(0.20, 0.23, d) * (1.0 - smoothstep(0.66, 0.70, d));
    let mut blade = 0.0f32;
    if radial > 0.0 {
        let ang = ny.atan2(nx);
        let half_span = std::f32::consts::FRAC_PI_6;
        for base in [
            -std::f32::consts::FRAC_PI_2,
            std::f32::consts::FRAC_PI_6,
            5.0 * std::f32::consts::FRAC_PI_6,
        ] {
            let mut diff = (ang - base).abs();
            if diff > std::f32::consts::PI {
                diff = std::f32::consts::TAU - diff;
            }
            let ang_mask = 1.0 - smoothstep(half_span - 0.05, half_span + 0.04, diff);
            blade = blade.max(ang_mask * radial);
        }
    }
    core.max(blade)
}

fn generate_geiger_emblem_rgba(size: u32) -> Vec<u8> {
    let s = size.max(16) as usize;
    let mut out = vec![0u8; s * s * 4];
    let center = (s as f32) * 0.5;
    let radius = (s as f32) * 0.47;

    for y in 0..s {
        for x in 0..s {
            let nx = ((x as f32) + 0.5 - center) / radius;
            let ny = ((y as f32) + 0.5 - center) / radius;
            let d = (nx * nx + ny * ny).sqrt();
            let circle_mask = 1.0 - smoothstep(0.98, 1.03, d);
            let idx = (y * s + x) * 4;
            if circle_mask <= 0.0 {
                continue;
            }

            let bg_t = (1.0 - d * 0.55).clamp(0.0, 1.0);
            let mut px = [
                lerp_u8(14, 30, bg_t),
                lerp_u8(16, 33, bg_t),
                lerp_u8(20, 36, bg_t),
                (circle_mask * 255.0).round() as u8,
            ];

            let outer_ring =
                smoothstep(0.84, 0.875, d) * (1.0 - smoothstep(0.945, 0.985, d));
            blend_rgba(&mut px, 198, 168, 108, outer_ring * 0.92);

            let inner_ring =
                smoothstep(0.75, 0.77, d) * (1.0 - smoothstep(0.79, 0.81, d));
            blend_rgba(&mut px, 134, 152, 92, inner_ring * 0.55);

            let trefoil = geiger_trefoil_alpha(nx, ny);
            if trefoil > 0.0 {
                let shade = 1.0 - (d * 0.25).clamp(0.0, 0.25);
                blend_rgba(
                    &mut px,
                    (226.0 * shade) as u8,
                    (194.0 * shade) as u8,
                    (126.0 * shade) as u8,
                    trefoil,
                );
            }

            out[idx..idx + 4].copy_from_slice(&px);
        }
    }
    out
}

fn generate_geiger_hero_backdrop_rgba(w: usize, h: usize) -> Vec<u8> {
    let mut out = vec![0u8; w * h * 4];
    let fw = w.max(1) as f32;
    let fh = h.max(1) as f32;
    let aspect = fw / fh;
    let rcx = 0.72f32;
    let rcy = 0.45f32;
    let sweep_ang = -0.62f32;

    for y in 0..h {
        let v = (y as f32 + 0.5) / fh;
        let scan = if y % 3 == 0 { 0.94f32 } else { 1.0f32 };
        for x in 0..w {
            let u = (x as f32 + 0.5) / fw;
            let dx = (u - rcx) * aspect;
            let dy = v - rcy;
            let dist = (dx * dx + dy * dy).sqrt();
            let rad_glow = (-dist * 2.1).exp();
            let horiz_fade = smoothstep(0.12, 0.92, u);

            let mut px = [
                ((10.0 + 26.0 * rad_glow * horiz_fade) * scan) as u8,
                ((12.0 + 30.0 * rad_glow * horiz_fade) * scan) as u8,
                ((16.0 + 22.0 * rad_glow * horiz_fade) * scan) as u8,
                255,
            ];

            // Topographic contour field
            let field = (u * 5.2 + v * 2.1).sin()
                + 0.55 * (v * 6.4 - u * 3.1).cos()
                + 0.30 * (u * 10.5 + v * 7.2).sin();
            let frac = (field * 2.4).fract().abs();
            let contour_d = frac.min(1.0 - frac);
            let contour = (1.0 - smoothstep(0.012, 0.055, contour_d)) * horiz_fade;
            if contour > 0.0 {
                blend_rgba(&mut px, 118, 134, 88, contour * 0.24);
            }

            // Radar sweep sector + concentric rings
            if dist < 0.72 {
                let ang = dy.atan2(dx);
                let mut diff = sweep_ang - ang;
                if diff < 0.0 {
                    diff += std::f32::consts::TAU;
                }
                if diff < 1.15 {
                    let wedge = (1.0 - diff / 1.15).powf(2.2) * (1.0 - smoothstep(0.55, 0.72, dist));
                    blend_rgba(&mut px, 162, 186, 114, wedge * 0.22);
                }

                for ring_r in [0.16f32, 0.30, 0.45, 0.60] {
                    let rd = (dist - ring_r).abs();
                    let ring = 1.0 - smoothstep(0.0015, 0.0055, rd);
                    if ring > 0.0 {
                        blend_rgba(&mut px, 192, 166, 112, ring * 0.28);
                    }
                }

                // 45-degree azimuth lines & crosshair
                let spoke_min = dx
                    .abs()
                    .min(dy.abs())
                    .min(((dx - dy).abs()) * 0.707)
                    .min(((dx + dy).abs()) * 0.707);
                let spoke = (1.0 - smoothstep(0.001, 0.004, spoke_min))
                    * (1.0 - smoothstep(0.52, 0.66, dist));
                blend_rgba(&mut px, 150, 140, 112, spoke * 0.14);

                // Faint Geiger trefoil watermark in radar center
                let tref = geiger_trefoil_alpha(dx / 0.24, dy / 0.24);
                if tref > 0.0 {
                    blend_rgba(&mut px, 206, 178, 116, tref * 0.13);
                }
            }

            let idx = (y * w + x) * 4;
            out[idx..idx + 4].copy_from_slice(&px);
        }
    }
    out
}

fn generate_geiger_radar_thumb_rgba(w: usize, h: usize) -> Vec<u8> {
    let mut out = vec![0u8; w * h * 4];
    let fw = w.max(1) as f32;
    let fh = h.max(1) as f32;
    let aspect = fw / fh;

    for y in 0..h {
        let v = (y as f32 + 0.5) / fh;
        for x in 0..w {
            let u = (x as f32 + 0.5) / fw;
            let mut px = [16u8, 20, 25, 255];

            // Subtle oscilloscope grid
            let gx = ((u * 8.0).fract() - 0.5).abs();
            let gy = ((v * 5.0).fract() - 0.5).abs();
            let grid = (1.0 - smoothstep(0.0, 0.04, gx.min(gy))) * 0.12;
            blend_rgba(&mut px, 108, 130, 88, grid);

            // Right-side miniature radiation emblem
            let edx = (u - 0.76) * aspect / 0.34;
            let edy = (v - 0.50) / 0.34;
            let tref = geiger_trefoil_alpha(edx, edy);
            if tref > 0.0 {
                blend_rgba(&mut px, 212, 186, 128, tref * 0.86);
            }

            // Left-side Geiger pulse trace
            if u < 0.62 {
                let pulse = (u * 26.0).sin() * (-((u - 0.34) * 7.5).powi(2)).exp();
                let trace_y = 0.52 - 0.26 * pulse;
                let line = 1.0 - smoothstep(0.012, 0.032, (v - trace_y).abs());
                blend_rgba(&mut px, 148, 214, 118, line * 0.90);
            }

            let idx = (y * w + x) * 4;
            out[idx..idx + 4].copy_from_slice(&px);
        }
    }
    out
}

fn load_window_icon(_base_dir: &Path) -> Option<egui::IconData> {
    let size = 64u32;
    Some(egui::IconData {
        rgba: generate_geiger_emblem_rgba(size),
        width: size,
        height: size,
    })
}

fn install_industrial_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    let candidates: &[&str] = &[
        r"C:\Windows\Fonts\bahnschrift.ttf",
        r"/System/Library/Fonts/Supplemental/DIN Condensed Bold.ttf",
        r"/usr/share/fonts/truetype/dejavu/DejaVuSansCondensed.ttf",
    ];
    for p in candidates {
        let path = Path::new(p);
        if let Ok(bytes) = fs::read(path) {
            fonts.font_data.insert(
                "condensed_ui".to_owned(),
                Arc::new(FontData::from_owned(bytes)),
            );
            fonts
                .families
                .entry(FontFamily::Proportional)
                .or_default()
                .insert(0, "condensed_ui".to_owned());
            break;
        }
    }

    // Fallback font with full Vietnamese diacritics support (e.g. ă, â, đ, ê, ô, ơ, ư)
    let vn_fallbacks: &[&str] = &[
        r"C:\Windows\Fonts\segoeui.ttf",
        r"C:\Windows\Fonts\arial.ttf",
        r"C:\Windows\Fonts\tahoma.ttf",
        r"/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
    ];
    for p in vn_fallbacks {
        let path = Path::new(p);
        if let Ok(bytes) = fs::read(path) {
            fonts.font_data.insert(
                "vietnamese_fallback".to_owned(),
                Arc::new(FontData::from_owned(bytes)),
            );
            let prop = fonts.families.entry(FontFamily::Proportional).or_default();
            let pos = if prop.first().map(|s| s == "condensed_ui").unwrap_or(false) {
                1
            } else {
                0
            };
            prop.insert(pos, "vietnamese_fallback".to_owned());
            fonts
                .families
                .entry(FontFamily::Monospace)
                .or_default()
                .push("vietnamese_fallback".to_owned());
            break;
        }
    }
    ctx.set_fonts(fonts);
}

fn apply_tactical_visuals(ctx: &egui::Context) {
    let mut visuals = egui::Visuals::dark();
    visuals.panel_fill = BG_OBSIDIAN;
    visuals.window_fill = Color32::from_rgb(15, 17, 21);
    visuals.extreme_bg_color = Color32::from_rgb(8, 9, 11);
    visuals.faint_bg_color = BG_SURFACE;

    let crisp = CornerRadius::same(4);
    let win_round = CornerRadius::same(3);
    visuals.window_corner_radius = win_round;
    visuals.menu_corner_radius = win_round;

    visuals.widgets.noninteractive.bg_fill = BG_SURFACE;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, BORDER_STEEL);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0, TEXT_BONE);
    visuals.widgets.noninteractive.corner_radius = crisp;

    visuals.widgets.inactive.bg_fill = Color32::from_rgb(24, 27, 33);
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, BORDER_STEEL);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0, TEXT_BONE);
    visuals.widgets.inactive.corner_radius = crisp;

    visuals.widgets.hovered.bg_fill = Color32::from_rgb(35, 39, 46);
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, SAND_BASE);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0, TEXT_BONE);
    visuals.widgets.hovered.corner_radius = crisp;

    visuals.widgets.active.bg_fill = Color32::from_rgb(44, 48, 56);
    visuals.widgets.active.bg_stroke = Stroke::new(1.0, SAND_BRIGHT);
    visuals.widgets.active.fg_stroke = Stroke::new(1.0, TEXT_BONE);
    visuals.widgets.active.corner_radius = crisp;

    visuals.selection.bg_fill = Color32::from_rgba_unmultiplied(184, 162, 122, 72);
    visuals.selection.stroke = Stroke::new(1.0, SAND_HOVER);

    ctx.set_visuals(visuals);
    ctx.style_mut(|style| {
        style
            .text_styles
            .insert(egui::TextStyle::Small, egui::FontId::proportional(12.0));
        style
            .text_styles
            .insert(egui::TextStyle::Body, egui::FontId::proportional(14.0));
        style
            .text_styles
            .insert(egui::TextStyle::Button, egui::FontId::proportional(13.5));
        style
            .text_styles
            .insert(egui::TextStyle::Monospace, egui::FontId::monospace(12.5));
        style
            .text_styles
            .insert(egui::TextStyle::Heading, egui::FontId::proportional(18.5));
        style.spacing.button_padding = Vec2::new(12.0, 7.0);
        style.spacing.item_spacing = Vec2::new(8.0, 7.0);
        style.spacing.interact_size = Vec2::new(44.0, 32.0);
    });
}

/// Computes normalized UV bounds that aspect-fill `rect` without distortion.
pub fn aspect_fill_uv(rect: Rect, tex_size: Vec2) -> Rect {
    let w = rect.width().max(1.0);
    let h = rect.height().max(1.0);
    if tex_size.x <= 0.0 || tex_size.y <= 0.0 {
        return Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
    }
    let view_aspect = w / h;
    let tex_aspect = tex_size.x / tex_size.y;
    if view_aspect > tex_aspect {
        let uv_h = (tex_aspect / view_aspect).clamp(0.0, 1.0);
        let y0 = ((1.0 - uv_h) * 0.38).clamp(0.0, 1.0 - uv_h);
        Rect::from_min_max(Pos2::new(0.0, y0), Pos2::new(1.0, y0 + uv_h))
    } else {
        let uv_w = (view_aspect / tex_aspect).clamp(0.0, 1.0);
        let x0 = ((1.0 - uv_w) * 0.5).clamp(0.0, 1.0 - uv_w);
        Rect::from_min_max(Pos2::new(x0, 0.0), Pos2::new(x0 + uv_w, 1.0))
    }
}

fn add_quad_gradient(
    painter: &egui::Painter,
    rect: Rect,
    tl: Color32,
    tr: Color32,
    bl: Color32,
    br: Color32,
) {
    let mut mesh = Mesh::default();
    let uv = egui::epaint::WHITE_UV;
    mesh.vertices.push(egui::epaint::Vertex {
        pos: rect.left_top(),
        uv,
        color: tl,
    });
    mesh.vertices.push(egui::epaint::Vertex {
        pos: rect.right_top(),
        uv,
        color: tr,
    });
    mesh.vertices.push(egui::epaint::Vertex {
        pos: rect.left_bottom(),
        uv,
        color: bl,
    });
    mesh.vertices.push(egui::epaint::Vertex {
        pos: rect.right_bottom(),
        uv,
        color: br,
    });
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(1, 3, 2);
    painter.add(egui::Shape::mesh(mesh));
}

fn handle_frameless_resize(ctx: &egui::Context) {
    let is_max = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
    if is_max {
        return;
    }
    let Some(pos) = ctx.input(|i| i.pointer.hover_pos()) else {
        return;
    };
    let screen = ctx.screen_rect();
    let m = 6.0;
    let left = pos.x <= screen.left() + m;
    let right = pos.x >= screen.right() - m;
    let top = pos.y <= screen.top() + m;
    let bottom = pos.y >= screen.bottom() - m;

    let dir = match (left, right, top, bottom) {
        (true, false, true, false) => Some(ResizeDirection::NorthWest),
        (false, true, true, false) => Some(ResizeDirection::NorthEast),
        (true, false, false, true) => Some(ResizeDirection::SouthWest),
        (false, true, false, true) => Some(ResizeDirection::SouthEast),
        (true, false, false, false) => Some(ResizeDirection::West),
        (false, true, false, false) => Some(ResizeDirection::East),
        (false, false, true, false) => Some(ResizeDirection::North),
        (false, false, false, true) => Some(ResizeDirection::South),
        _ => None,
    };

    if let Some(d) = dir {
        let icon = match d {
            ResizeDirection::North | ResizeDirection::South => egui::CursorIcon::ResizeVertical,
            ResizeDirection::East | ResizeDirection::West => egui::CursorIcon::ResizeHorizontal,
            ResizeDirection::NorthWest | ResizeDirection::SouthEast => egui::CursorIcon::ResizeNwSe,
            ResizeDirection::NorthEast | ResizeDirection::SouthWest => egui::CursorIcon::ResizeNeSw,
        };
        ctx.set_cursor_icon(icon);
        if ctx.input(|i| i.pointer.primary_pressed()) {
            ctx.send_viewport_cmd(ViewportCommand::BeginResize(d));
        }
    }
}

impl LauncherApp {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let base_dir = default_base_dir();
        let config_path = base_dir.join("launcher_config.json");
        let cfg = load_or_default_config(&base_dir, &config_path);

        install_industrial_fonts(&cc.egui_ctx);
        apply_tactical_visuals(&cc.egui_ctx);

        let (remote_thumb_tx, remote_thumb_rx) = mpsc::channel::<(String, Option<DecodedThumb>)>();
        let (remote_thumb_job_tx, remote_thumb_job_rx) = mpsc::channel::<RemoteThumbJob>();
        let shared_job_rx = Arc::new(Mutex::new(remote_thumb_job_rx));
        for _ in 0..4 {
            let job_rx = Arc::clone(&shared_job_rx);
            let res_tx = remote_thumb_tx.clone();
            let egui_ctx = cc.egui_ctx.clone();
            thread::spawn(move || loop {
                let job = {
                    let Ok(guard) = job_rx.lock() else {
                        break;
                    };
                    match guard.recv() {
                        Ok(j) => j,
                        Err(_) => break,
                    }
                };
                let decoded =
                    fetch_and_decode_thumbnail(&job.url, &job.cache_dir, &job.cache_key, 128).ok();
                if res_tx.send((job.cache_key, decoded)).is_err() {
                    break;
                }
                egui_ctx.request_repaint();
            });
        }

        let mut app = Self {
            base_dir,
            config_path,
            cfg,
            active_tab: NavTab::Game,
            hero_tex: None,
            map_thumb_tex: None,
            wordmark_tex: None,
            icon_tex: None,
            textures_loaded: false,
            mods: Vec::new(),
            selected_mod_idx: None,
            mod_detail_tab: ModDetailTab::Overview,
            mods_sub_tab: ModsSubTab::Installed,
            mod_thumbs: HashMap::new(),
            remote_mods: Vec::new(),
            remote_mods_status: None,
            remote_mods_error: None,
            remote_mods_loading: false,
            remote_mods_loaded_once: false,
            remote_mods_rx: None,
            remote_thumb_job_tx,
            remote_thumb_rx,
            remote_thumbs_in_flight: HashSet::new(),
            selected_remote_mod_idx: None,
            remote_search_query: String::new(),
            confirm_delete_entry: None,
            dev_mods: Vec::new(),
            selected_dev_mod_idx: None,
            save_backups: Vec::new(),
            applied_patch_cfg: None,
            show_logs: false,
            installed_version: "unknown".to_string(),
            source_version: None,
            save_dir_present: false,
            modloader_ready: false,
            luac_detected: None,
            update_status: None,
            update_rx: None,
            checking_updates: false,
            app_update: None,
            app_update_rx: None,
            checking_app_update: false,
            app_update_dismissed: false,
            worker_rx: None,
            busy: false,
            auto_launch_after_worker: false,
            close_after_worker: false,
            progress: 0.0,
            status_line: "Ready for deployment.".to_string(),
            logs: Vec::new(),
            detected_solar2d: None,
            native_exe: None,
            game_ready: false,
            running_child: None,
            running_pid: None,
        };
        if let Ok(exe) = std::env::current_exe() {
            cleanup_stale_updater_files(&exe);
        }
        if let Some(cached) = load_cached_catalog(&app.catalog_cache_dir()) {
            app.remote_mods_status = Some(cached.source_note);
            app.remote_mods = cached.mods;
            app.selected_remote_mod_idx = (!app.remote_mods.is_empty()).then_some(0);
        }
        app.refresh_state(&cc.egui_ctx);
        app.start_app_update_check(false);
        app.log("Client ready.");
        app
    }

    fn log(&mut self, msg: impl Into<String>) {
        let s = msg.into();
        self.status_line = s.clone();
        self.logs.push(s);
        if self.logs.len() > 80 {
            let drain = self.logs.len() - 80;
            self.logs.drain(0..drain);
        }
    }

    fn save_config(&self) {
        if let Ok(json) = serde_json::to_vec_pretty(&self.cfg) {
            let _ = fs::write(&self.config_path, json);
        }
    }

    fn load_textures(&mut self, ctx: &egui::Context, _rt_dir: &Path, _res_dir: &Path) {
        if self.textures_loaded {
            return;
        }
        let hero_rgba = generate_geiger_hero_backdrop_rgba(640, 360);
        self.hero_tex = Some(ctx.load_texture(
            "geiger_hero_bg",
            egui::ColorImage::from_rgba_unmultiplied([640, 360], &hero_rgba),
            egui::TextureOptions::LINEAR,
        ));
        let thumb_rgba = generate_geiger_radar_thumb_rgba(232, 136);
        self.map_thumb_tex = Some(ctx.load_texture(
            "geiger_map_thumb",
            egui::ColorImage::from_rgba_unmultiplied([232, 136], &thumb_rgba),
            egui::TextureOptions::LINEAR,
        ));
        self.wordmark_tex = None;
        let icon_rgba = generate_geiger_emblem_rgba(64);
        self.icon_tex = Some(ctx.load_texture(
            "geiger_icon",
            egui::ColorImage::from_rgba_unmultiplied([64, 64], &icon_rgba),
            egui::TextureOptions::LINEAR,
        ));
        self.textures_loaded = true;
    }

    fn refresh_state(&mut self, ctx: &egui::Context) {
        let rt_dir = PathBuf::from(&self.cfg.runtime_dir);
        let res_dir = runtime::resource_dir_for(&rt_dir);
        self.native_exe = runtime::find_native_game_exe(&rt_dir);
        self.game_ready = res_dir.join("main.lua").is_file()
            && res_dir.join("config.lua").is_file()
            && res_dir.join("build.settings").is_file()
            && res_dir.join("plugin_openssl_compat.lua").is_file()
            && res_dir.join("dayr_patched.car").is_file();
        self.modloader_ready = res_dir.join("modloader.lua").is_file();
        self.save_dir_present = find_pc_save_dir().is_some();

        self.installed_version = read_installed_version(&rt_dir)
            .map(|v| v.version)
            .unwrap_or_else(|| "Not installed".to_string());

        let src_p = PathBuf::from(self.cfg.source_path.trim());
        self.source_version = if src_p.is_file() {
            detect_version_from_source(&src_p).ok().map(|v| v.version)
        } else {
            None
        };

        let override_opt = if self.cfg.solar2d_override.trim().is_empty() {
            let sd = PathBuf::from(&self.cfg.solar2d_dir);
            if sd.is_dir() {
                Some(sd)
            } else {
                None
            }
        } else {
            Some(PathBuf::from(self.cfg.solar2d_override.trim()))
        };
        self.detected_solar2d = runtime::find_solar2d(override_opt.as_deref(), Some(&rt_dir));
        self.luac_detected = android::find_luac(override_opt.as_deref());
        self.load_textures(ctx, &rt_dir, &res_dir);
        self.applied_patch_cfg = load_applied_patch_cfg(&rt_dir);
        self.refresh_mods();
        self.refresh_save_backups();
    }

    fn backup_root(&self) -> PathBuf {
        let rt_dir = PathBuf::from(&self.cfg.runtime_dir);
        rt_dir
            .parent()
            .map(|p| p.to_path_buf())
            .unwrap_or_else(|| self.base_dir.clone())
            .join("save-backups")
    }

    fn refresh_save_backups(&mut self) {
        self.save_backups = list_pc_save_backups(&self.backup_root());
    }

    fn has_pending_patch_changes(&self) -> bool {
        if !self.game_ready {
            return false;
        }
        let Some(applied) = &self.applied_patch_cfg else {
            return false;
        };
        let Ok(current) = self.build_patch_config(PatchTarget::PcDesktop) else {
            return false;
        };
        !patch_configs_match(applied, &current)
    }

    fn refresh_mods(&mut self) {
        let rt_dir = PathBuf::from(&self.cfg.runtime_dir);
        let mods_dir = runtime::resource_dir_for(&rt_dir).join("mods");
        self.mods = discover_mods(&mods_dir);
        if self.mods.is_empty() {
            self.selected_mod_idx = None;
        } else if self.selected_mod_idx.map(|i| i >= self.mods.len()).unwrap_or(true) {
            self.selected_mod_idx = Some(0);
        }

        let dev_dir = self.base_dir.join("dev_mods");
        if dev_dir.is_dir() {
            self.dev_mods = discover_mods(&dev_dir);
            if self.dev_mods.is_empty() {
                self.selected_dev_mod_idx = None;
            } else if self
                .selected_dev_mod_idx
                .map(|i| i >= self.dev_mods.len())
                .unwrap_or(true)
            {
                self.selected_dev_mod_idx = Some(0);
            }
        } else {
            self.dev_mods.clear();
            self.selected_dev_mod_idx = None;
            if self.mods_sub_tab == ModsSubTab::DevMods {
                self.mods_sub_tab = ModsSubTab::Installed;
            }
        }

        self.confirm_delete_entry = None;
        self.mod_thumbs.retain(|k, _| !k.starts_with("local:"));
    }

    fn thumb_cache_dir(&self) -> PathBuf {
        PathBuf::from(&self.cfg.runtime_dir)
            .join(".cache")
            .join("mod_thumbs")
    }

    fn get_or_load_local_thumb(&mut self, ctx: &egui::Context, path: &Path) -> Option<TextureHandle> {
        let key = format!("local:{}", path.display());
        if let Some(cached) = self.mod_thumbs.get(&key) {
            return cached.clone();
        }
        let tex = fs::read(path)
            .ok()
            .and_then(|bytes| decode_thumbnail_texture(ctx, &key, &bytes));
        self.mod_thumbs.insert(key, tex.clone());
        tex
    }

    fn catalog_cache_dir(&self) -> PathBuf {
        PathBuf::from(&self.cfg.runtime_dir).join(".cache")
    }

    fn start_fetch_github_mods(&mut self) {
        if self.remote_mods_loading {
            return;
        }
        let cache_dir = self.catalog_cache_dir();
        if self.remote_mods.is_empty() {
            if let Some(cached) = load_cached_catalog(&cache_dir) {
                self.remote_mods_status = Some(cached.source_note);
                self.remote_mods = cached.mods;
                self.selected_remote_mod_idx = (!self.remote_mods.is_empty()).then_some(0);
            }
        }
        self.remote_mods_loading = true;
        self.remote_mods_loaded_once = true;
        self.remote_mods_error = None;
        let (tx, rx) = mpsc::channel();
        self.remote_mods_rx = Some(rx);
        thread::spawn(move || {
            let res =
                fetch_github_mod_catalog_cached(Some(&cache_dir)).map_err(|e| format!("{e:#}"));
            let _ = tx.send(res);
        });
    }

    fn ensure_remote_mod_thumb(&mut self, mod_id: &str, version: &str, url: &str) -> String {
        let key = thumbnail_cache_key(mod_id, version, url);
        if !self.mod_thumbs.contains_key(&key) && self.remote_thumbs_in_flight.insert(key.clone()) {
            let _ = self.remote_thumb_job_tx.send(RemoteThumbJob {
                cache_key: key.clone(),
                url: url.to_string(),
                cache_dir: self.thumb_cache_dir(),
            });
        }
        key
    }

    fn count_updatable_mods(&self) -> usize {
        self.mods
            .iter()
            .filter(|installed| {
                self.remote_mods
                    .iter()
                    .find(|rm| rm.id == installed.id)
                    .map(|rm| is_version_newer(&rm.version, &installed.version))
                    .unwrap_or(false)
            })
            .count()
    }

    fn start_install_remote_mod(&mut self, target_idx: usize) {
        self.start_install_remote_mod_ex(target_idx, false);
    }

    fn start_install_remote_mod_ex(&mut self, target_idx: usize, keep_target_disabled: bool) {
        if self.busy {
            return;
        }
        let Some(target) = self.remote_mods.get(target_idx).cloned() else {
            return;
        };
        let installed_ids: HashSet<String> = self
            .mods
            .iter()
            .filter(|m| m.enabled)
            .map(|m| m.id.clone())
            .collect();
        let plan = resolve_install_order(&target, &self.remote_mods, &installed_ids);
        let rt_dir = PathBuf::from(&self.cfg.runtime_dir);
        let mods_dir = runtime::resource_dir_for(&rt_dir).join("mods");
        let luac_override = self.luac_detected.clone();
        let high_ram_mode = self.cfg.high_ram_mode;

        self.busy = true;
        self.progress = 0.0;
        let (tx, rx) = mpsc::channel();
        self.worker_rx = Some(rx);

        thread::spawn(move || {
            let total_mods = plan.len().max(1);
            let mut installed_names = Vec::new();
            for (idx, entry) in plan.iter().enumerate() {
                let base_p = (idx as f32) / (total_mods as f32);
                let span = 0.90 / (total_mods as f32);
                let keep_dis = keep_target_disabled && entry.id == target.id;
                match install_remote_mod_with_options(entry, &mods_dir, keep_dis, false, |p, msg| {
                    let _ = tx.send(WorkerEvent::Progress(base_p + p * span, msg));
                }) {
                    Ok(id) => installed_names.push(id),
                    Err(e) => {
                        let _ = tx.send(WorkerEvent::Done(Err(format!(
                            "Failed to install `{}`: {e:#}",
                            entry.id
                        ))));
                        return;
                    }
                }
            }
            let _ = tx.send(WorkerEvent::Progress(
                0.94,
                "Updating mod_index.json...".to_string(),
            ));
            if !keep_target_disabled || plan.len() > 1 {
                let _ = precompile_mods_bytecode(&mods_dir, luac_override.as_deref());
            }
            let _ = write_mod_index_with_opts(&mods_dir, Some(high_ram_mode));
            let summary = if installed_names.len() > 1 {
                format!(
                    "Installed {} from GitHub (with dependencies: {}).",
                    target.name,
                    installed_names.join(", ")
                )
            } else {
                format!("Installed `{}` v{} from GitHub.", target.name, target.version)
            };
            let _ = tx.send(WorkerEvent::Done(Ok(summary)));
        });
    }

    fn start_update_all_mods(&mut self) {
        if self.busy || self.mods.is_empty() {
            return;
        }
        let t = ui_text(self.cfg.language);
        let installed_snapshot: Vec<(String, String, bool)> = self
            .mods
            .iter()
            .map(|m| (m.id.clone(), m.version.clone(), m.enabled))
            .collect();
        let fallback_catalog = self.remote_mods.clone();
        let cache_dir = self.catalog_cache_dir();
        let rt_dir = PathBuf::from(&self.cfg.runtime_dir);
        let mods_dir = runtime::resource_dir_for(&rt_dir).join("mods");
        let luac_override = self.luac_detected.clone();
        let high_ram_mode = self.cfg.high_ram_mode;
        let checking_msg = t.mods_checking_updates.to_string();
        let all_up_to_date_msg = t.mods_all_up_to_date.to_string();

        let cat_tx = if !self.remote_mods_loading {
            let (ctx_tx, ctx_rx) = mpsc::channel();
            self.remote_mods_loading = true;
            self.remote_mods_loaded_once = true;
            self.remote_mods_error = None;
            self.remote_mods_rx = Some(ctx_rx);
            Some(ctx_tx)
        } else {
            None
        };

        self.busy = true;
        self.progress = 0.02;
        self.log(checking_msg.clone());
        let (tx, rx) = mpsc::channel();
        self.worker_rx = Some(rx);

        thread::spawn(move || {
            let _ = tx.send(WorkerEvent::Progress(0.04, checking_msg));
            let catalog_mods = match fetch_github_mod_catalog_cached(Some(&cache_dir)) {
                Ok(cat) => {
                    if let Some(ctx_tx) = &cat_tx {
                        let _ = ctx_tx.send(Ok(cat.clone()));
                    }
                    cat.mods
                }
                Err(e) => {
                    let err_str = format!("{e:#}");
                    if let Some(ctx_tx) = &cat_tx {
                        let _ = ctx_tx.send(Err(err_str.clone()));
                    }
                    if !fallback_catalog.is_empty() {
                        fallback_catalog
                    } else {
                        let _ = tx.send(WorkerEvent::Done(Err(format!(
                            "Failed to check mod updates: {err_str}"
                        ))));
                        return;
                    }
                }
            };

            let plan = resolve_bulk_update_order(&installed_snapshot, &catalog_mods);
            if plan.is_empty() {
                let _ = tx.send(WorkerEvent::Done(Ok(all_up_to_date_msg)));
                return;
            }

            let total_mods = plan.len();
            let mut updated_names = Vec::with_capacity(total_mods);
            for (idx, item) in plan.iter().enumerate() {
                let base_p = 0.08 + (idx as f32) * (0.86 / total_mods as f32);
                let span = 0.86 / total_mods as f32;
                match install_remote_mod_with_options(
                    &item.entry,
                    &mods_dir,
                    item.keep_disabled,
                    false,
                    |p, msg| {
                        let _ = tx.send(WorkerEvent::Progress(
                            base_p + p * span,
                            format!("[{}/{}] {msg}", idx + 1, total_mods),
                        ));
                    },
                ) {
                    Ok(_) => {
                        updated_names.push(format!("{} v{}", item.entry.name, item.entry.version))
                    }
                    Err(e) => {
                        if idx > 0 {
                            let _ = precompile_mods_bytecode(&mods_dir, luac_override.as_deref());
                            let _ = write_mod_index_with_opts(&mods_dir, Some(high_ram_mode));
                        }
                        let _ = tx.send(WorkerEvent::Done(Err(format!(
                            "Failed to update `{}`: {e:#}",
                            item.entry.id
                        ))));
                        return;
                    }
                }
            }

            let _ = tx.send(WorkerEvent::Progress(
                0.96,
                "Compiling Lua 5.1 bytecode & updating mod_index.json...".to_string(),
            ));
            let _ = precompile_mods_bytecode(&mods_dir, luac_override.as_deref());
            let _ = write_mod_index_with_opts(&mods_dir, Some(high_ram_mode));
            let _ = tx.send(WorkerEvent::Done(Ok(format!(
                "Updated {} mod(s): {}.",
                updated_names.len(),
                updated_names.join(", ")
            ))));
        });
    }

    fn load_dev_mod(&mut self, idx: usize) {
        let Some(dev_mod) = self.dev_mods.get(idx) else {
            return;
        };
        let dev_path = self.base_dir.join("dev_mods").join(&dev_mod.entry_name);
        let rt_dir = PathBuf::from(&self.cfg.runtime_dir);
        let mods_dir = runtime::resource_dir_for(&rt_dir).join("mods");
        match install_dev_mod_folder(&dev_path, &mods_dir) {
            Ok(id) => {
                self.refresh_mods();
                self.selected_mod_idx = self.mods.iter().position(|m| m.id == id);
                self.mods_sub_tab = ModsSubTab::Installed;
                self.log(format!(
                    "Loaded dev mod `{id}` into {} (mod_index.json updated).",
                    mods_dir.display()
                ));
            }
            Err(e) => self.log(format!("ERROR loading dev mod: {e:#}")),
        }
    }

    fn toggle_mod(&mut self, idx: usize) {
        let rt_dir = PathBuf::from(&self.cfg.runtime_dir);
        let mods_dir = runtime::resource_dir_for(&rt_dir).join("mods");
        let entry = &self.mods[idx];
        let old_path = mods_dir.join(&entry.entry_name);
        let new_name = if entry.enabled {
            format!("{}.disabled", entry.entry_name)
        } else {
            entry
                .entry_name
                .strip_suffix(".disabled")
                .unwrap_or(&entry.entry_name)
                .to_string()
        };
        let new_path = mods_dir.join(&new_name);
        match fs::rename(&old_path, &new_path) {
            Ok(()) => {
                let _ = write_mod_index(&mods_dir);
                let action = if entry.enabled { "disabled" } else { "enabled" };
                self.refresh_mods();
                self.log(format!("Mod `{new_name}` {action} (mod_index.json updated)."));
            }
            Err(e) => self.log(format!("Failed to toggle mod: {e}")),
        }
    }

    fn build_patch_config(&self, target: PatchTarget) -> Result<PatchConfig, String> {
        let caps = if self.cfg.enable_caps {
            let parsed = self
                .cfg
                .caps_value
                .trim()
                .parse::<f64>()
                .map_err(|_| "Caps value must be a valid number".to_string())?;
            Some(parsed)
        } else {
            None
        };
        Ok(PatchConfig {
            desktop_mode: self.cfg.desktop_mode && target == PatchTarget::PcDesktop,
            caps,
            premium: self.cfg.premium,
            shop_bypass: self.cfg.shop_bypass,
            grant_belaz: self.cfg.grant_belaz,
            unbreakable_belaz: self.cfg.unbreakable_belaz,
            disable_gpgs: self.cfg.android_no_gpgs && target == PatchTarget::Android,
            word_size_bits: 32,
            target,
        })
    }

    fn start_prepare_worker(&mut self, source_override: Option<PathBuf>, skip_assets: bool) {
        if self.busy {
            return;
        }
        let patch_cfg = match self.build_patch_config(PatchTarget::PcDesktop) {
            Ok(c) => c,
            Err(e) => {
                self.log(format!("Patch config error: {e}"));
                return;
            }
        };
        let source = source_override.unwrap_or_else(|| PathBuf::from(self.cfg.source_path.trim()));
        if !source.is_file() {
            self.log("Select a valid game .xapk or .apk in Settings first.");
            return;
        }
        self.cfg.source_path = source.display().to_string();
        let out_dir = PathBuf::from(self.cfg.runtime_dir.trim());
        let solar2d_dir = if !self.cfg.solar2d_override.trim().is_empty() {
            Some(PathBuf::from(self.cfg.solar2d_override.trim()))
        } else if !self.cfg.solar2d_dir.trim().is_empty() {
            Some(PathBuf::from(self.cfg.solar2d_dir.trim()))
        } else {
            None
        };

        self.save_config();
        self.busy = true;
        self.progress = 0.05;
        self.log(if skip_assets {
            "Applying patches & refreshing ModLoader v2..."
        } else {
            "Updating game runtime (preserving saves & mods)..."
        });

        let (tx, rx) = mpsc::channel();
        self.worker_rx = Some(rx);

        thread::spawn(move || {
            let res = prepare_pc_runtime(
                &source,
                &out_dir,
                solar2d_dir.as_deref(),
                patch_cfg,
                skip_assets,
                true,
                |pct, msg| {
                    let _ = tx.send(WorkerEvent::Progress(pct, msg.to_string()));
                },
            );
            let done = res
                .map(|r| {
                    let bmsg = r
                        .backup_info
                        .as_ref()
                        .map(|(_, n)| format!(", backed up {n} save files"))
                        .unwrap_or_default();
                    let wmsg = if r.patch_report.warnings.is_empty() {
                        String::new()
                    } else {
                        format!(" ({} patch warnings)", r.patch_report.warnings.len())
                    };
                    format!(
                        "Ready v{} ({}/{} modules patched{}{bmsg}).",
                        r.version_info.version,
                        r.patch_report.modules_patched,
                        r.patch_report.total_modules,
                        wmsg
                    )
                })
                .map_err(|e| format!("{e:#}"));
            let _ = tx.send(WorkerEvent::Done(done));
        });
    }

    fn start_android_build_worker(&mut self) {
        if self.busy {
            return;
        }
        let patch_cfg = match self.build_patch_config(PatchTarget::Android) {
            Ok(c) => c,
            Err(e) => {
                self.log(format!("Patch config error: {e}"));
                return;
            }
        };
        let source = PathBuf::from(self.cfg.source_path.trim());
        if !source.is_file() {
            self.log("Select a valid game .xapk or .apk in Settings first.");
            return;
        }
        let out_apk = PathBuf::from(self.cfg.android_out_apk.trim());
        let keystore = PathBuf::from(self.cfg.android_keystore.trim());
        let rt_dir = PathBuf::from(self.cfg.runtime_dir.trim());
        let mods_dir = runtime::resource_dir_for(&rt_dir).join("mods");
        let solar2d_dir = if !self.cfg.solar2d_override.trim().is_empty() {
            Some(PathBuf::from(self.cfg.solar2d_override.trim()))
        } else if !self.cfg.solar2d_dir.trim().is_empty() {
            Some(PathBuf::from(self.cfg.solar2d_dir.trim()))
        } else {
            None
        };
        let inject_ml = self.cfg.android_modloader;
        let mods_arg = if self.cfg.android_bake_mods {
            Some(mods_dir)
        } else {
            None
        };

        self.save_config();
        self.busy = true;
        self.progress = 0.05;
        self.log("Building standalone save-preserving Android APK...");

        let (tx, rx) = mpsc::channel();
        self.worker_rx = Some(rx);

        thread::spawn(move || {
            let res = android::build_android_apk(
                &source,
                &out_apk,
                mods_arg.as_deref(),
                &keystore,
                solar2d_dir.as_deref(),
                patch_cfg,
                inject_ml,
                |pct, msg| {
                    let _ = tx.send(WorkerEvent::Progress(pct, msg.to_string()));
                },
            );
            let done = res
                .map(|r| {
                    format!(
                        "Android APK built: {} (v{}, {} mods bundled, {:.1} MB).",
                        r.output_apk.display(),
                        r.version_info.version,
                        r.bundled_mods,
                        r.apk_bytes as f64 / (1024.0 * 1024.0)
                    )
                })
                .map_err(|e| format!("{e:#}"));
            let _ = tx.send(WorkerEvent::Done(done));
        });
    }

    fn start_solar2d_install_worker(&mut self) {
        if self.busy {
            return;
        }
        let target_dir = PathBuf::from(self.cfg.solar2d_dir.trim());
        self.save_config();
        self.busy = true;
        self.progress = 0.02;
        self.log(format!(
            "Installing portable Solar2D {} into {}...",
            installer::SOLAR2D_VERSION,
            target_dir.display()
        ));

        let (tx, rx) = mpsc::channel();
        self.worker_rx = Some(rx);

        thread::spawn(move || {
            let res = installer::install_portable_solar2d(&target_dir, |pct, msg| {
                let _ = tx.send(WorkerEvent::Progress(pct, msg.to_string()));
            });
            let _ = tx.send(WorkerEvent::Done(
                res.map(|exe| format!("Solar2D ready at {}", exe.display()))
                    .map_err(|e| format!("{e:#}")),
            ));
        });
    }

    fn start_update_check(&mut self) {
        if self.checking_updates {
            return;
        }
        self.checking_updates = true;
        let installed = self.installed_version.clone();
        let mut scan_dirs = vec![self.base_dir.clone()];
        if let Some(p) = PathBuf::from(&self.cfg.runtime_dir).parent() {
            scan_dirs.push(p.to_path_buf());
        }
        if let Ok(profile) = std::env::var("USERPROFILE") {
            scan_dirs.push(PathBuf::from(profile).join("Downloads"));
        } else if let Ok(home) = std::env::var("HOME") {
            scan_dirs.push(PathBuf::from(home).join("Downloads"));
        }

        let (tx, rx) = mpsc::channel();
        self.update_rx = Some(rx);
        self.log("Checking local packages and store metadata for game updates...");

        thread::spawn(move || {
            let local_cands = find_newer_local_packages(&scan_dirs, &installed);
            let local_newer_pkg = local_cands
                .into_iter()
                .next()
                .map(|c| (c.path, c.info.version));
            let remote = check_google_play_version(&installed);

            let summary_line = if let Some((_, ref ver)) = local_newer_pkg {
                format!("Update ready locally: v{ver} (installed v{installed})")
            } else {
                match &remote {
                    RemoteVersionCheck::UpdateAvailable { remote } => {
                        format!("Official update v{remote} detected on Google Play! Download .xapk/.apk & apply.")
                    }
                    RemoteVersionCheck::UpToDate { remote } => {
                        format!("Up to date (installed v{installed}, Play Store shows v{remote}).")
                    }
                    RemoteVersionCheck::Unavailable(reason) => {
                        format!("Local v{installed} checked; {reason}")
                    }
                }
            };

            let _ = tx.send(UpdateStatusSummary {
                local_newer_pkg,
                remote_check: Some(remote),
                summary_line,
            });
        });
    }

    fn start_app_update_check(&mut self, manual: bool) {
        if self.checking_app_update {
            return;
        }
        self.checking_app_update = true;
        let (tx, rx) = mpsc::channel();
        self.app_update_rx = Some(rx);
        if manual {
            self.log(format!(
                "Checking GitHub Releases for launcher updates (current v{APP_VERSION})..."
            ));
        }
        thread::spawn(move || {
            let res = check_github_app_update(APP_VERSION);
            let _ = tx.send((manual, res));
        });
    }

    fn start_app_self_update_worker(&mut self, release: AppReleaseInfo) {
        if self.busy {
            return;
        }
        let current_exe = match std::env::current_exe() {
            Ok(p) => p,
            Err(e) => {
                self.log(format!("Cannot locate current launcher executable: {e}"));
                return;
            }
        };
        self.busy = true;
        self.auto_launch_after_worker = false;
        self.close_after_worker = true;
        self.progress = 0.02;
        self.log(format!("Starting launcher self-update to v{}...", release.version));

        let (tx, rx) = mpsc::channel();
        self.worker_rx = Some(rx);

        thread::spawn(move || {
            let res = (|| -> anyhow::Result<String> {
                let staged = download_launcher_update(&release, &current_exe, |pct, msg| {
                    let _ = tx.send(WorkerEvent::Progress(pct, msg));
                })?;
                launch_windows_self_replace(&current_exe, &staged)?;
                Ok(format!(
                    "Launcher update v{} staged. Restarting...",
                    release.version
                ))
            })();
            let _ = tx.send(WorkerEvent::Done(res.map_err(|e| format!("{e:#}"))));
        });
    }

    fn start_one_click_setup_worker(&mut self) {
        if self.busy {
            return;
        }
        let patch_cfg = match self.build_patch_config(PatchTarget::PcDesktop) {
            Ok(c) => c,
            Err(e) => {
                self.log(format!("Patch config error: {e}"));
                return;
            }
        };
        let source = PathBuf::from(self.cfg.source_path.trim());
        if !source.is_file() {
            self.log("Select or drop a valid game .xapk or .apk first.");
            return;
        }
        let out_dir = PathBuf::from(self.cfg.runtime_dir.trim());
        let solar2d_dir = PathBuf::from(self.cfg.solar2d_dir.trim());
        let need_solar2d = self.detected_solar2d.is_none()
            && self.cfg.solar2d_override.trim().is_empty()
            && self.native_exe.is_none();

        self.save_config();
        self.busy = true;
        self.auto_launch_after_worker = true;
        self.progress = 0.03;
        self.log("Running 1-click setup (Solar2D + PC runtime + launch)...");

        let (tx, rx) = mpsc::channel();
        self.worker_rx = Some(rx);

        thread::spawn(move || {
            if need_solar2d {
                let _ = tx.send(WorkerEvent::Progress(
                    0.05,
                    "Installing portable Solar2D runtime...".to_string(),
                ));
                if let Err(e) = installer::install_portable_solar2d(&solar2d_dir, |pct, msg| {
                    let _ = tx.send(WorkerEvent::Progress(pct * 0.4, msg.to_string()));
                }) {
                    let _ = tx.send(WorkerEvent::Done(Err(format!("{e:#}"))));
                    return;
                }
            }
            let res = prepare_pc_runtime(
                &source,
                &out_dir,
                Some(&solar2d_dir),
                patch_cfg,
                false,
                true,
                |pct, msg| {
                    let adj = if need_solar2d { 0.4 + pct * 0.6 } else { pct };
                    let _ = tx.send(WorkerEvent::Progress(adj, msg.to_string()));
                },
            );
            let done = res
                .map(|r| {
                    format!(
                        "Ready v{} ({}/{} modules patched). Launching game...",
                        r.version_info.version,
                        r.patch_report.modules_patched,
                        r.patch_report.total_modules
                    )
                })
                .map_err(|e| format!("{e:#}"));
            let _ = tx.send(WorkerEvent::Done(done));
        });
    }

    fn export_saves_zip_dialog(&mut self) {
        let Some(save_dir) = find_pc_save_dir() else {
            self.log("No PC saves found in the local Documents save folder yet.");
            return;
        };
        let bdir = self.backup_root();
        let _ = fs::create_dir_all(&bdir);
        let default_name = format!("geiger_pc_save_{}.zip", self.installed_version);
        if let Some(out_zip) = rfd::FileDialog::new()
            .add_filter("Geiger Save Archive", &["zip"])
            .set_directory(&bdir)
            .set_file_name(&default_name)
            .save_file()
        {
            let active_mods: Vec<SavedModRef> = self
                .mods
                .iter()
                .filter(|m| m.enabled)
                .map(|m| SavedModRef {
                    id: m.id.clone(),
                    name: m.name.clone(),
                    version: m.version.clone(),
                })
                .collect();
            match export_pc_saves_zip_with_mods(&save_dir, &out_zip, Some(&active_mods)) {
                Ok(n) => {
                    self.refresh_save_backups();
                    self.log(format!(
                        "Exported {n} PC save file(s) ({} active mod tag(s)) -> {}",
                        active_mods.len(),
                        out_zip.display()
                    ));
                }
                Err(e) => self.log(format!("ERROR exporting save zip: {e:#}")),
            }
        }
    }

    fn import_saves_zip_dialog(&mut self) {
        let Some(in_zip) = rfd::FileDialog::new()
            .add_filter("Geiger Save Archive", &["zip"])
            .pick_file()
        else {
            return;
        };
        self.import_saves_from_zip_path(&in_zip);
    }

    fn import_saves_from_zip_path(&mut self, in_zip: &Path) {
        if let Ok(Some(req_mods)) = read_save_zip_meta(in_zip) {
            let mut missing_lines = Vec::new();
            for req in &req_mods {
                match self.mods.iter().find(|m| m.id == req.id) {
                    None => {
                        let label = if req.name.is_empty() {
                            req.id.as_str()
                        } else {
                            req.name.as_str()
                        };
                        missing_lines.push(format!("• {label} ({}) [NOT INSTALLED]", req.id));
                    }
                    Some(cur) if !cur.enabled => {
                        missing_lines.push(format!("• {} ({}) [DISABLED]", cur.name, cur.id));
                    }
                    Some(_) => {}
                }
            }
            if !missing_lines.is_empty() {
                let details = missing_lines.join("\n");
                self.log(format!(
                    "WARNING: Save `{}` requires disabled/missing mods:\n{details}",
                    in_zip.display()
                ));
                let res = rfd::MessageDialog::new()
                    .set_level(rfd::MessageLevel::Warning)
                    .set_title("MISSING / DISABLED MODS WARNING")
                    .set_description(format!(
                        "This save was created with mod(s) that are currently disabled or not installed:\n\n{details}\n\nLoading without them can strip modded items on autosave or crash in combat. Import anyway?"
                    ))
                    .set_buttons(rfd::MessageButtons::YesNo)
                    .show();
                if res != rfd::MessageDialogResult::Yes {
                    self.log("Save import cancelled so you can enable or install the required mod(s) first.");
                    return;
                }
            }
        }
        let Some(save_dir) = find_pc_save_dir().or_else(|| {
            std::env::var("APPDATA")
                .ok()
                .map(|a| PathBuf::from(a).join("DayR").join("Documents"))
        }) else {
            self.log("Unable to locate local Documents save folder.");
            return;
        };
        let backup_root = self.backup_root();
        match import_pc_saves_zip(in_zip, &save_dir, &backup_root) {
            Ok((n, bdir)) => {
                self.save_dir_present = true;
                self.refresh_save_backups();
                let bk_msg = bdir
                    .map(|p| format!(" (previous save backed up to {})", p.display()))
                    .unwrap_or_default();
                self.log(format!("Imported {n} save file(s) from {}{bk_msg}.", in_zip.display()));
            }
            Err(e) => self.log(format!("ERROR importing save zip: {e:#}")),
        }
    }

    fn restore_folder_backup(&mut self, backup_dir: &Path) {
        let Some(save_dir) = find_pc_save_dir().or_else(|| {
            std::env::var("APPDATA")
                .ok()
                .map(|a| PathBuf::from(a).join("DayR").join("Documents"))
        }) else {
            self.log("Unable to locate local Documents save folder.");
            return;
        };
        if !backup_dir.is_dir() {
            self.log(format!("Backup directory missing: {}", backup_dir.display()));
            return;
        }
        if let Err(e) = fs::create_dir_all(&save_dir) {
            self.log(format!("ERROR preparing save dir: {e}"));
            return;
        }
        let _ = backup_pc_saves(&self.backup_root(), "pre_restore");
        let mut restored = 0usize;
        if let Ok(rd) = fs::read_dir(backup_dir) {
            for entry in rd.flatten() {
                let src = entry.path();
                if !src.is_file() {
                    continue;
                }
                let Some(name) = src.file_name().and_then(|s| s.to_str()) else {
                    continue;
                };
                if !is_allowed_save_file(name) {
                    continue;
                }
                let dst = save_dir.join(name);
                if fs::copy(&src, &dst).is_ok() {
                    restored += 1;
                }
            }
        }
        self.save_dir_present = restored > 0;
        self.refresh_save_backups();
        self.log(format!("Restored {restored} save file(s) from {}.", backup_dir.display()));
    }

    fn enable_mods_by_ids(&mut self, ids: &[String]) {
        let rt_dir = PathBuf::from(&self.cfg.runtime_dir);
        let mods_dir = runtime::resource_dir_for(&rt_dir).join("mods");
        let mut changed = 0usize;
        for mod_id in ids {
            if let Some(m) = self.mods.iter().find(|m| &m.id == mod_id && !m.enabled) {
                let old_path = mods_dir.join(&m.entry_name);
                let new_name = m
                    .entry_name
                    .strip_suffix(".disabled")
                    .unwrap_or(&m.entry_name)
                    .to_string();
                if fs::rename(&old_path, mods_dir.join(&new_name)).is_ok() {
                    changed += 1;
                }
            }
        }
        if changed > 0 {
            let _ = write_mod_index(&mods_dir);
            self.refresh_mods();
            self.log(format!("Enabled {changed} required mod(s) for save."));
        }
    }

    fn import_mod_dialog(&mut self) {
        let Some(src) = rfd::FileDialog::new()
            .add_filter("Geiger Mod (.zip, .json)", &["zip", "json"])
            .pick_file()
        else {
            return;
        };
        let rt = PathBuf::from(&self.cfg.runtime_dir);
        let mods_dir = runtime::resource_dir_for(&rt).join("mods");
        match import_mod_archive_or_json(&src, &mods_dir) {
            Ok(id) => {
                self.refresh_mods();
                self.selected_mod_idx = self.mods.iter().position(|m| m.id == id);
                self.log(format!("Imported & enabled mod `{id}` into {}", mods_dir.display()));
            }
            Err(e) => self.log(format!("ERROR importing mod: {e:#}")),
        }
    }

    fn backup_saves_now(&mut self) {
        let backup_root = self.backup_root();
        match backup_pc_saves(&backup_root, &self.installed_version) {
            Ok(Some((dir, n))) => {
                self.refresh_save_backups();
                self.log(format!("Backed up {n} save files to {}", dir.display()));
            }
            Ok(None) => {
                self.log("No PC saves exist in the local Documents save folder yet.");
            }
            Err(e) => {
                self.log(format!("ERROR backing up saves: {e:#}"));
            }
        }
    }

    fn is_in_game(&self) -> bool {
        self.running_child.is_some()
    }

    fn poll_running_child(&mut self, ctx: &egui::Context) {
        if let Some(child) = &mut self.running_child {
            match child.try_wait() {
                Ok(Some(status)) => {
                    let pid = self.running_pid.take().unwrap_or(0);
                    self.running_child = None;
                    self.log(format!("Game session ended (PID {pid}, status {status})."));
                    self.save_dir_present = find_pc_save_dir().is_some();
                }
                Ok(None) => {
                    ctx.request_repaint_after(Duration::from_millis(500));
                }
                Err(_) => {
                    self.running_child = None;
                    self.running_pid = None;
                }
            }
        }
    }

    fn launch_game(&mut self) {
        if self.is_in_game() {
            return;
        }
        let rt_dir = PathBuf::from(self.cfg.runtime_dir.trim());
        let res_dir = rt_dir.join("Resources");
        let _ = refresh_runtime_scripts(&res_dir);
        let _ = write_mod_index_with_opts(&res_dir.join("mods"), Some(self.cfg.high_ram_mode));
        self.save_config();

        if self.cfg.solar2d_override.trim().is_empty() {
            if let Some(native_exe) = runtime::find_native_game_exe(&rt_dir) {
                match runtime::spawn_native_game(&native_exe, &rt_dir) {
                    Ok(child) => {
                        let pid = child.id();
                        self.running_pid = Some(pid);
                        self.running_child = Some(child);
                        self.log(format!("Running Geiger Runtime Native PC (PID {pid})."));
                    }
                    Err(e) => self.log(format!("Launch failed: {e:#}")),
                }
                return;
            }
        }

        let Some(bin) = self.detected_solar2d.clone() else {
            self.log("Neither game executable nor Solar2D runtime was found — prepare or install first.");
            return;
        };
        match runtime::spawn_solar2d(&bin, &rt_dir, self.cfg.no_console) {
            Ok(child) => {
                let pid = child.id();
                self.running_pid = Some(pid);
                self.running_child = Some(child);
                self.log(format!("Running Geiger Runtime via Solar2D (PID {pid})."));
            }
            Err(e) => self.log(format!("Launch failed: {e:#}")),
        }
    }

    fn draw_backdrop(&self, ctx: &egui::Context) {
        let screen = ctx.screen_rect();
        let painter = ctx.layer_painter(LayerId::background());
        painter.rect_filled(screen, 0.0, BG_OBSIDIAN);

        if let Some(tex) = &self.hero_tex {
            let uv = aspect_fill_uv(screen, tex.size_vec2());
            let tint = match self.active_tab {
                NavTab::Game => Color32::from_rgba_unmultiplied(240, 236, 228, 255),
                _ => Color32::from_rgba_unmultiplied(150, 148, 144, 255),
            };
            painter.image(tex.id(), screen, uv, tint);
        }

        let left_alpha = if self.active_tab == NavTab::Game { 232 } else { 244 };
        let right_alpha = if self.active_tab == NavTab::Game { 64 } else { 196 };
        add_quad_gradient(
            &painter,
            screen,
            Color32::from_rgba_unmultiplied(8, 9, 12, left_alpha),
            Color32::from_rgba_unmultiplied(8, 9, 12, right_alpha),
            Color32::from_rgba_unmultiplied(8, 9, 12, 245),
            Color32::from_rgba_unmultiplied(
                8,
                9,
                12,
                if self.active_tab == NavTab::Game { 175 } else { 235 },
            ),
        );

        let border_painter =
            ctx.layer_painter(LayerId::new(Order::Foreground, Id::new("window_border")));
        border_painter.rect_stroke(
            screen.shrink(0.5),
            0.0,
            Stroke::new(1.0, Color32::from_rgb(48, 52, 58)),
            egui::StrokeKind::Inside,
        );
    }

    fn draw_top_bar(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::top("topbar")
            .exact_height(50.0)
            .frame(
                egui::Frame::new()
                    .fill(BG_BAR)
                    .stroke(Stroke::NONE)
                    .inner_margin(egui::Margin::symmetric(0, 0)),
            )
            .show(ctx, |ui| {
                let bar_rect = ui.max_rect();
                ui.painter().line_segment(
                    [
                        Pos2::new(bar_rect.left(), bar_rect.bottom()),
                        Pos2::new(bar_rect.right(), bar_rect.bottom()),
                    ],
                    Stroke::new(1.0, BORDER_SUBTLE),
                );

                let t = ui_text(self.cfg.language);
                let pending_update_ver = match &self.app_update {
                    Some(AppUpdateCheck::UpdateAvailable { release, .. }) => {
                        Some(release.version.clone())
                    }
                    _ => None,
                };
                let tier = select_topbar_tier(bar_rect.width(), pending_update_ver.is_some());
                let (ed_icon, ed_text, ed_col) = if self.cfg.premium {
                    (UiIcon::Crown, t.offline_premium, SAND_BRIGHT)
                } else {
                    (UiIcon::ShieldCheck, t.offline_standard, TEXT_MUTED)
                };
                let badge_galley = ui.painter().layout_no_wrap(
                    ed_text.to_string(),
                    egui::FontId::proportional(11.5),
                    ed_col,
                );
                let show_brand_text = matches!(tier, TopBarTier::Full);
                let show_premium_badge = matches!(tier, TopBarTier::Full);
                let compact_tabs = matches!(tier, TopBarTier::CompactTabs);

                let badge_w = if show_premium_badge {
                    badge_galley.size().x + 42.0
                } else {
                    0.0
                };
                let logs_w = if compact_tabs { 42.0 } else { 80.0 };
                let lang_w = 72.0;
                let update_w = if pending_update_ver.is_some() { 108.0 } else { 0.0 };
                let win_ctrl_w = 114.0;
                let right_cluster_w =
                    (win_ctrl_w + lang_w + logs_w + badge_w + update_w + 18.0).min(bar_rect.width() * 0.48);

                let left_rect = Rect::from_min_max(
                    bar_rect.left_top(),
                    Pos2::new(
                        (bar_rect.right() - right_cluster_w - 8.0).max(bar_rect.left() + 180.0),
                        bar_rect.bottom(),
                    ),
                );
                let right_rect = Rect::from_min_max(
                    Pos2::new(bar_rect.right() - right_cluster_w, bar_rect.top()),
                    bar_rect.right_bottom(),
                );

                let mut used_left_right = left_rect.left();
                ui.allocate_new_ui(egui::UiBuilder::new().max_rect(left_rect), |ui| {
                    ui.set_clip_rect(left_rect);
                    ui.horizontal_centered(|ui| {
                        ui.add_space(12.0);
                        let brand_start_x = ui.cursor().left();
                        if let Some(tex) = &self.icon_tex {
                            ui.add(egui::Image::new((tex.id(), Vec2::splat(24.0))));
                            ui.add_space(7.0);
                        }
                        if show_brand_text {
                            ui.label(
                                RichText::new("GEIGER LAUNCHER")
                                    .size(13.0)
                                    .strong()
                                    .color(TEXT_MUTED),
                            );
                            ui.add_space(6.0);
                        }
                        ui.label(
                            RichText::new(format!("v{APP_VERSION}"))
                                .size(11.5)
                                .color(TEXT_DIM),
                        );
                        let brand_end_x = ui.cursor().left();
                        let brand_drag_rect = Rect::from_min_max(
                            Pos2::new(brand_start_x, left_rect.top()),
                            Pos2::new(brand_end_x, left_rect.bottom()),
                        );
                        let brand_drag = ui.interact(
                            brand_drag_rect,
                            ui.id().with("topbar_brand_drag"),
                            Sense::click_and_drag(),
                        );
                        if brand_drag.drag_started() {
                            ctx.send_viewport_cmd(ViewportCommand::StartDrag);
                        }
                        if brand_drag.double_clicked() {
                            let is_max = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
                            ctx.send_viewport_cmd(ViewportCommand::Maximized(!is_max));
                        }

                        ui.add_space(if compact_tabs { 8.0 } else { 14.0 });

                        let enabled_mods_count = self.mods.iter().filter(|m| m.enabled).count();
                        let mods_tab_label = if enabled_mods_count > 0 {
                            format!("{} ({})", t.nav_mods, enabled_mods_count)
                        } else {
                            t.nav_mods.to_string()
                        };
                        for (tab, icon, label) in [
                            (NavTab::Game, UiIcon::Play, t.nav_game.to_string()),
                            (NavTab::Mods, UiIcon::Pkg, mods_tab_label),
                            (NavTab::Patches, UiIcon::Sliders, t.nav_patches.to_string()),
                            (NavTab::Saves, UiIcon::Folder, t.nav_saves.to_string()),
                            (NavTab::Android, UiIcon::Phone, t.nav_android.to_string()),
                            (NavTab::Settings, UiIcon::Gear, t.nav_settings.to_string()),
                        ] {
                            if nav_tab_button(
                                ui,
                                bar_rect.bottom(),
                                icon,
                                &label,
                                self.active_tab == tab,
                                compact_tabs,
                            ) {
                                self.active_tab = tab;
                                if tab == NavTab::Saves {
                                    self.refresh_save_backups();
                                }
                            }
                            ui.add_space(if compact_tabs { 1.0 } else { 3.0 });
                        }
                        used_left_right = ui.cursor().left();
                    });
                });

                let gap_rect = Rect::from_min_max(
                    Pos2::new(used_left_right.min(right_rect.left()), bar_rect.top()),
                    Pos2::new(right_rect.left(), bar_rect.bottom()),
                );
                if gap_rect.width() > 6.0 {
                    let drag_resp = ui.interact(
                        gap_rect,
                        ui.id().with("topbar_center_drag"),
                        Sense::click_and_drag(),
                    );
                    if drag_resp.drag_started() {
                        ctx.send_viewport_cmd(ViewportCommand::StartDrag);
                    }
                    if drag_resp.double_clicked() {
                        let is_max = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
                        ctx.send_viewport_cmd(ViewportCommand::Maximized(!is_max));
                    }
                }

                ui.allocate_new_ui(egui::UiBuilder::new().max_rect(right_rect), |ui| {
                    ui.set_clip_rect(right_rect);
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        // Crisp vector Close button (avoid font glyph issues)
                        let close_btn = ui.allocate_response(Vec2::new(38.0, 50.0), Sense::click());
                        if close_btn.hovered() {
                            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                        }
                        let close_bg = if close_btn.hovered() {
                            Color32::from_rgb(176, 52, 42)
                        } else {
                            Color32::TRANSPARENT
                        };
                        ui.painter().rect_filled(close_btn.rect, 0.0, close_bg);
                        let close_col = if close_btn.hovered() { Color32::WHITE } else { TEXT_MUTED };
                        let cc = close_btn.rect.center();
                        let r = 5.0;
                        ui.painter().line_segment(
                            [Pos2::new(cc.x - r, cc.y - r), Pos2::new(cc.x + r, cc.y + r)],
                            Stroke::new(1.7, close_col),
                        );
                        ui.painter().line_segment(
                            [Pos2::new(cc.x + r, cc.y - r), Pos2::new(cc.x - r, cc.y + r)],
                            Stroke::new(1.7, close_col),
                        );
                        if close_btn.clicked() {
                            ctx.send_viewport_cmd(ViewportCommand::Close);
                        }

                        // Crisp vector Maximize / Restore button
                        let is_max = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
                        let max_btn = ui.allocate_response(Vec2::new(38.0, 50.0), Sense::click());
                        if max_btn.hovered() {
                            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                            ui.painter()
                                .rect_filled(max_btn.rect, 0.0, Color32::from_rgb(30, 34, 40));
                        }
                        let max_col = if max_btn.hovered() { TEXT_BONE } else { TEXT_MUTED };
                        let mc = max_btn.rect.center();
                        if is_max {
                            let back = Rect::from_center_size(Pos2::new(mc.x + 1.5, mc.y - 1.5), Vec2::splat(8.0));
                            let front = Rect::from_center_size(Pos2::new(mc.x - 1.5, mc.y + 1.5), Vec2::splat(8.0));
                            ui.painter().rect_stroke(back, 0.0, Stroke::new(1.3, max_col), egui::StrokeKind::Inside);
                            ui.painter().rect_filled(front, 0.0, BG_BAR);
                            ui.painter().rect_stroke(front, 0.0, Stroke::new(1.3, max_col), egui::StrokeKind::Inside);
                        } else {
                            let sq = Rect::from_center_size(mc, Vec2::splat(9.5));
                            ui.painter().rect_stroke(sq, 0.0, Stroke::new(1.4, max_col), egui::StrokeKind::Inside);
                        }
                        if max_btn.clicked() {
                            ctx.send_viewport_cmd(ViewportCommand::Maximized(!is_max));
                        }

                        // Crisp vector Minimize button
                        let min_btn = ui.allocate_response(Vec2::new(36.0, 50.0), Sense::click());
                        if min_btn.hovered() {
                            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                            ui.painter()
                                .rect_filled(min_btn.rect, 0.0, Color32::from_rgb(30, 34, 40));
                        }
                        let min_col = if min_btn.hovered() { TEXT_BONE } else { TEXT_MUTED };
                        let minc = min_btn.rect.center();
                        ui.painter().line_segment(
                            [Pos2::new(minc.x - 5.5, minc.y + 1.0), Pos2::new(minc.x + 5.5, minc.y + 1.0)],
                            Stroke::new(1.6, min_col),
                        );
                        if min_btn.clicked() {
                            ctx.send_viewport_cmd(ViewportCommand::Minimized(true));
                        }

                        ui.add_space(4.0);
                        let lang_label = match self.cfg.language {
                            Lang::En => "EN | VI",
                            Lang::Vi => "VI | EN",
                        };
                        let lang_btn = ui.add(
                            egui::Button::new(
                                RichText::new(lang_label).size(12.0).strong().color(SAND_BRIGHT),
                            )
                            .fill(Color32::from_rgb(26, 28, 34))
                            .stroke(Stroke::new(1.0, BORDER_STEEL))
                            .corner_radius(CornerRadius::same(4))
                            .min_size(Vec2::new(62.0, 30.0)),
                        );
                        if lang_btn.hovered() {
                            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                        }
                        if lang_btn.clicked() {
                            self.cfg.language = match self.cfg.language {
                                Lang::En => Lang::Vi,
                                Lang::Vi => Lang::En,
                            };
                            self.save_config();
                        }

                        ui.add_space(6.0);
                        if top_icon_toggle_button(
                            ui,
                            UiIcon::Terminal,
                            if compact_tabs { "" } else { "LOGS" },
                            "Toggle activity & crash logs",
                            self.show_logs,
                        )
                        .clicked()
                        {
                            self.show_logs = !self.show_logs;
                        }

                        if show_premium_badge {
                            ui.add_space(6.0);
                            egui::Frame::new()
                                .fill(Color32::from_rgb(22, 24, 29))
                                .stroke(Stroke::new(1.0, BORDER_STEEL))
                                .corner_radius(CornerRadius::same(4))
                                .inner_margin(egui::Margin::symmetric(10, 5))
                                .show(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        ui.spacing_mut().item_spacing.x = 6.0;
                                        draw_inline_icon(ui, 14.0, ed_icon, ed_col);
                                        ui.label(RichText::new(ed_text).size(11.5).strong().color(ed_col));
                                    });
                                });
                        }

                        if let Some(upd_ver) = pending_update_ver {
                            ui.add_space(6.0);
                            let upd_btn = ui.add(
                                egui::Button::new(
                                    RichText::new(format!("UPDATE v{upd_ver}"))
                                        .size(11.5)
                                        .strong()
                                        .color(SAND_BRIGHT),
                                )
                                .fill(Color32::from_rgb(44, 34, 18))
                                .stroke(Stroke::new(1.0, SAND_HOVER))
                                .corner_radius(CornerRadius::same(4))
                                .min_size(Vec2::new(98.0, 30.0)),
                            );
                            if upd_btn.hovered() {
                                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                            }
                            if upd_btn.clicked() {
                                self.app_update_dismissed = false;
                                self.active_tab = NavTab::Settings;
                            }
                        }
                    });
                });
            });
    }

    fn draw_bottom_dock(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::bottom("action_dock")
            .exact_height(98.0)
            .frame(
                egui::Frame::new()
                    .fill(BG_DOCK)
                    .stroke(Stroke::NONE)
                    .inner_margin(egui::Margin::symmetric(20, 13)),
            )
            .show(ctx, |ui| {
                let dock_rect = ui.max_rect().expand2(Vec2::new(20.0, 13.0));
                ui.painter().line_segment(
                    [
                        Pos2::new(dock_rect.left(), dock_rect.top()),
                        Pos2::new(dock_rect.right(), dock_rect.top()),
                    ],
                    Stroke::new(1.0, BORDER_STEEL),
                );
                let any_loading = self.busy
                    || self.remote_mods_loading
                    || self.checking_updates
                    || self.checking_app_update;
                if any_loading {
                    ctx.request_repaint();
                    let t_sec = ctx.input(|i| i.time);
                    let track_rect = Rect::from_min_size(
                        dock_rect.left_top(),
                        Vec2::new(dock_rect.width(), 5.0),
                    );
                    ui.painter().rect_filled(track_rect, 0.0, Color32::from_rgb(20, 23, 28));
                    if self.busy && self.progress > 0.04 {
                        let w = dock_rect.width() * self.progress.clamp(0.04, 1.0);
                        let fill_rect = Rect::from_min_size(dock_rect.left_top(), Vec2::new(w, 5.0));
                        paint_shimmer_bar(
                            ui.painter(),
                            fill_rect,
                            0,
                            t_sec,
                            SAND_BASE,
                            SAND_BRIGHT,
                        );
                    } else {
                        paint_shimmer_bar(
                            ui.painter(),
                            track_rect,
                            0,
                            t_sec,
                            Color32::from_rgb(32, 36, 44),
                            SAND_HOVER,
                        );
                    }
                }

                let pending_patches = self.has_pending_patch_changes();
                let t = ui_text(self.cfg.language);
                let enabled_mods = self.mods.iter().filter(|m| m.enabled).count();

                ui.horizontal_centered(|ui| {
                    ui.vertical(|ui| {
                        ui.set_width((ui.available_width() - 455.0).max(280.0));
                        ui.add_space(4.0);

                        ui.horizontal(|ui| {
                            meta_kv(ui, "GAME:", &format!("v{}", self.installed_version), TEXT_BONE);
                            ui.add_space(16.0);
                            meta_kv(
                                ui,
                                "MODLOADER:",
                                "v4.0",
                                if self.modloader_ready { OLIVE_READY } else { SAND_BRIGHT },
                            );
                            ui.add_space(16.0);
                            meta_kv(
                                ui,
                                "MODS:",
                                &format!("{enabled_mods}"),
                                if enabled_mods > 0 { SAND_BRIGHT } else { TEXT_MUTED },
                            );

                            if pending_patches {
                                ui.add_space(14.0);
                                egui::Frame::new()
                                    .fill(Color32::from_rgba_unmultiplied(88, 56, 20, 210))
                                    .stroke(Stroke::new(1.0, SAND_HOVER))
                                    .corner_radius(CornerRadius::same(4))
                                    .inner_margin(egui::Margin::symmetric(8, 3))
                                    .show(ui, |ui| {
                                        ui.label(
                                            RichText::new(t.dirty_patch_badge)
                                                .size(11.5)
                                                .strong()
                                                .color(SAND_BRIGHT),
                                        );
                                    });
                            }
                        });

                        ui.add_space(8.0);
                        ui.horizontal(|ui| {
                            if any_loading {
                                draw_loading_spinner(ui, 16.0, SAND_BRIGHT);
                            }
                            ui.add(
                                egui::Label::new(
                                    RichText::new(&self.status_line)
                                        .size(13.0)
                                        .color(if self.status_line.starts_with("ERROR:") {
                                            RUST_WARN
                                        } else if any_loading {
                                            SAND_BRIGHT
                                        } else {
                                            TEXT_MUTED
                                        }),
                                )
                                .truncate(),
                            );
                        });
                    });

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let in_game = self.is_in_game();
                        let has_engine =
                            self.native_exe.is_some() || self.detected_solar2d.is_some();
                        let has_source = Path::new(self.cfg.source_path.trim()).is_file();
                        let can_install_play = !self.busy && !self.game_ready && has_source;

                        let (cta_text, cta_enabled, action_mode) = if self.busy {
                            (t.btn_working, false, 0u8)
                        } else if in_game {
                            (t.btn_in_game, false, 0u8)
                        } else if self.game_ready && has_engine && pending_patches {
                            (t.btn_apply_and_play, true, 3u8)
                        } else if self.game_ready && has_engine {
                            (t.btn_play, true, 1u8)
                        } else if can_install_play {
                            (t.btn_install_and_play, true, 2u8)
                        } else {
                            (t.btn_setup, false, 0u8)
                        };

                        if tactical_play_button(
                            ui,
                            cta_text,
                            cta_enabled,
                            in_game,
                            pending_patches,
                            self.busy,
                        )
                        .clicked()
                            && cta_enabled
                        {
                            match action_mode {
                                1 => self.launch_game(),
                                2 => self.start_one_click_setup_worker(),
                                3 => {
                                    self.auto_launch_after_worker = true;
                                    self.start_prepare_worker(None, true);
                                }
                                _ => {}
                            }
                        }

                        ui.add_space(12.0);
                        if icon_outline_button(
                            ui,
                            Vec2::new(152.0, 44.0),
                            UiIcon::Refresh,
                            t.btn_verify_files,
                            !self.busy && has_source,
                        )
                        .clicked()
                        {
                            self.start_prepare_worker(None, false);
                        }
                    });
                });
            });
    }

    fn ui_game_tab(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let t = ui_text(self.cfg.language);
        let has_source = Path::new(self.cfg.source_path.trim()).is_file();
        ui.add_space(16.0);
        ui.horizontal(|ui| {
            ui.add_space(22.0);
            ui.vertical(|ui| {
                ui.set_max_width(488.0);

                ui.horizontal(|ui| {
                    if let Some(tex) = &self.icon_tex {
                        ui.add(egui::Image::new((tex.id(), Vec2::splat(48.0))));
                        ui.add_space(12.0);
                    }
                    ui.vertical(|ui| {
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new("GEIGER")
                                    .size(36.0)
                                    .strong()
                                    .color(TEXT_BONE),
                            );
                            ui.add_space(8.0);
                            egui::Frame::new()
                                .fill(Color32::from_rgb(56, 44, 22))
                                .stroke(Stroke::new(1.0, SAND_HOVER))
                                .corner_radius(CornerRadius::same(3))
                                .inner_margin(egui::Margin::symmetric(8, 3))
                                .show(ui, |ui| {
                                    ui.label(
                                        RichText::new("MOD LOADER")
                                            .size(11.5)
                                            .strong()
                                            .color(SAND_BRIGHT),
                                    );
                                });
                        });
                        ui.label(
                            RichText::new(format!(
                                "TARGET {}   •   {}   •   FORGE CORE V4.0",
                                self.installed_version,
                                if self.native_exe.is_some() {
                                    "WIN32 NATIVE"
                                } else {
                                    "SOLAR2D DESKTOP"
                                }
                            ))
                            .size(13.0)
                            .strong()
                            .color(SAND_HOVER),
                        );
                    });
                });

                ui.add_space(8.0);
                let scam_resp = egui::Frame::new()
                    .fill(Color32::from_rgba_unmultiplied(38, 28, 14, 224))
                    .stroke(Stroke::new(1.0, SAND_HOVER))
                    .corner_radius(CornerRadius::same(3))
                    .inner_margin(egui::Margin::symmetric(10, 6))
                    .show(ui, |ui| {
                        ui.set_max_width(440.0);
                        ui.add(
                            egui::Label::new(
                                RichText::new(t.free_anti_scam_notice)
                                    .size(11.0)
                                    .strong()
                                    .color(SAND_BRIGHT),
                            )
                            .wrap(),
                        );
                    })
                    .response
                    .interact(Sense::click());
                if scam_resp.hovered() {
                    ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                }
                if scam_resp.clicked() {
                    open_url_in_browser("https://github.com/vinhelysia/geiger-mod-loader");
                }

                // First-time 2-step onboarding card when setup is incomplete or no source package selected
                if !self.game_ready || !has_source {
                    ui.add_space(12.0);
                    egui::Frame::new()
                        .fill(Color32::from_rgba_unmultiplied(24, 30, 24, 232))
                        .stroke(Stroke::new(1.0, SAND_HOVER))
                        .corner_radius(CornerRadius::same(1))
                        .inner_margin(egui::Margin::same(12))
                        .show(ui, |ui| {
                            ui.set_width(396.0);
                            ui.label(
                                RichText::new(t.setup_card_title)
                                    .size(11.5)
                                    .strong()
                                    .color(SAND_BRIGHT),
                            );
                            ui.add_space(4.0);
                            ui.label(RichText::new(t.setup_step1).size(11.5).color(TEXT_BONE));
                            if has_source {
                                ui.label(
                                    RichText::new(format!(
                                        "✔ {}",
                                        Path::new(self.cfg.source_path.trim())
                                            .file_name()
                                            .and_then(|s| s.to_str())
                                            .unwrap_or(&self.cfg.source_path)
                                    ))
                                    .size(11.0)
                                    .color(OLIVE_READY),
                                );
                            }
                            ui.add_space(4.0);
                            ui.horizontal_wrapped(|ui| {
                                if ui.button(t.btn_select_xapk).clicked() {
                                    if let Some(p) = rfd::FileDialog::new()
                                        .add_filter("Android Package", &["xapk", "apk"])
                                        .pick_file()
                                    {
                                        self.cfg.source_path = p.display().to_string();
                                        self.save_config();
                                        self.refresh_state(ctx);
                                    }
                                }
                                if ui.button(t.btn_download_uptodown).clicked() {
                                    open_url_in_browser("https://day-r.en.uptodown.com/android");
                                }
                                if ui.button(t.btn_download_apkpure).clicked() {
                                    open_url_in_browser(
                                        "https://apkpure.com/day-r-survival-last-survivor/com.gm_shaber.dayr",
                                    );
                                }
                            });
                            ui.add_space(6.0);
                            ui.label(RichText::new(t.setup_step2).size(11.0).color(TEXT_MUTED));
                            ui.label(RichText::new(t.drop_hint).size(10.5).color(TEXT_DIM));
                        });
                }

                // Launcher self-update banner when GitHub Releases has a newer launcher build
                if !self.app_update_dismissed {
                    if let Some(AppUpdateCheck::UpdateAvailable { current, release }) =
                        self.app_update.clone()
                    {
                        ui.add_space(12.0);
                        egui::Frame::new()
                            .fill(Color32::from_rgba_unmultiplied(44, 34, 18, 224))
                            .stroke(Stroke::new(1.0, SAND_HOVER))
                            .corner_radius(CornerRadius::same(1))
                            .inner_margin(egui::Margin::same(10))
                            .show(ui, |ui| {
                                ui.set_width(396.0);
                                ui.horizontal(|ui| {
                                    ui.label(
                                        RichText::new(t.app_update_banner_title)
                                            .size(11.0)
                                            .strong()
                                            .color(SAND_BRIGHT),
                                    );
                                    ui.with_layout(
                                        Layout::right_to_left(Align::Center),
                                        |ui| {
                                            if ui.small_button("✕").clicked() {
                                                self.app_update_dismissed = true;
                                            }
                                        },
                                    );
                                });
                                ui.label(
                                    RichText::new(format!(
                                        "v{current} -> v{} ({})",
                                        release.version, release.name
                                    ))
                                    .size(11.5)
                                    .color(TEXT_BONE),
                                );
                                ui.add_space(4.0);
                                ui.horizontal(|ui| {
                                    if cfg!(target_os = "windows") && release.download_url.is_some()
                                    {
                                        if ui
                                            .add_enabled(
                                                !self.busy,
                                                egui::Button::new(
                                                    RichText::new(t.app_update_download_btn)
                                                        .color(SAND_BRIGHT),
                                                ),
                                            )
                                            .clicked()
                                        {
                                            self.start_app_self_update_worker(release.clone());
                                        }
                                    }
                                    if ui.button(t.app_update_open_releases).clicked() {
                                        open_url_in_browser(&release.html_url);
                                    }
                                });
                            });
                    }
                }

                // Live update notification banner when a newer local package or Play Store update exists
                if let Some(upd) = self.update_status.clone() {
                    let is_remote_avail = matches!(
                        upd.remote_check,
                        Some(RemoteVersionCheck::UpdateAvailable { .. })
                    );
                    if upd.local_newer_pkg.is_some() || is_remote_avail {
                        ui.add_space(12.0);
                        egui::Frame::new()
                            .fill(Color32::from_rgba_unmultiplied(44, 34, 18, 224))
                            .stroke(Stroke::new(1.0, SAND_HOVER))
                            .corner_radius(CornerRadius::same(1))
                            .inner_margin(egui::Margin::same(10))
                            .show(ui, |ui| {
                                ui.set_width(396.0);
                                ui.label(
                                    RichText::new(t.update_avail_title)
                                        .size(11.0)
                                        .strong()
                                        .color(SAND_BRIGHT),
                                );
                                ui.label(
                                    RichText::new(&upd.summary_line)
                                        .size(11.5)
                                        .color(TEXT_BONE),
                                );
                                ui.add_space(4.0);
                                ui.horizontal(|ui| {
                                    if let Some((pkg_path, ver)) = &upd.local_newer_pkg {
                                        if ui
                                            .add_enabled(
                                                !self.busy,
                                                egui::Button::new(
                                                    RichText::new(format!("Update to v{ver} (Keep Saves)"))
                                                        .color(SAND_BRIGHT),
                                                ),
                                            )
                                            .clicked()
                                        {
                                            self.start_prepare_worker(Some(pkg_path.clone()), false);
                                        }
                                    } else if ui
                                        .add_enabled(
                                            !self.busy,
                                            egui::Button::new(t.update_select_pkg),
                                        )
                                        .clicked()
                                    {
                                        if let Some(p) = rfd::FileDialog::new()
                                            .add_filter("Android Package", &["xapk", "apk"])
                                            .pick_file()
                                        {
                                            self.start_prepare_worker(Some(p), false);
                                        }
                                    }
                                });
                            });
                    }
                }

                ui.add_space(16.0);

                egui::Frame::new()
                    .fill(BG_CARD_GLASS)
                    .stroke(Stroke::new(1.0, BORDER_STEEL))
                    .corner_radius(CornerRadius::same(5))
                    .inner_margin(egui::Margin::same(18))
                    .show(ui, |ui| {
                        ui.set_width(488.0);
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(t.briefing_title)
                                    .size(13.5)
                                    .strong()
                                    .color(SAND_BRIGHT),
                            );
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                ui.label(
                                    RichText::new(if self.game_ready { t.status_ready } else { t.status_setup_needed })
                                        .size(12.0)
                                        .strong()
                                        .color(if self.game_ready { OLIVE_READY } else { RUST_WARN }),
                                );
                            });
                        });
                        ui.add_space(6.0);
                        let line_rect = ui.available_rect_before_wrap();
                        ui.painter().line_segment(
                            [
                                Pos2::new(line_rect.left(), line_rect.top()),
                                Pos2::new(line_rect.right(), line_rect.top()),
                            ],
                            Stroke::new(1.0, Color32::from_rgb(56, 52, 44)),
                        );
                        ui.add_space(12.0);

                        ui.horizontal(|ui| {
                            if let Some(thumb) = &self.map_thumb_tex {
                                ui.add(
                                    egui::Image::new((thumb.id(), Vec2::new(116.0, 68.0)))
                                        .corner_radius(CornerRadius::same(4)),
                                );
                                ui.add_space(14.0);
                            }
                            ui.vertical(|ui| {
                                ui.label(
                                    RichText::new(t.briefing_subtitle_title)
                                        .size(15.5)
                                        .strong()
                                        .color(TEXT_BONE),
                                );
                                ui.label(
                                    RichText::new(t.briefing_subtitle_body)
                                        .size(13.0)
                                        .color(TEXT_MUTED),
                                );
                            });
                        });

                        ui.add_space(14.0);
                        let enabled_mods = self.mods.iter().filter(|m| m.enabled).count();
                        let tile_w = 148.0;
                        let is_vi = matches!(self.cfg.language, Lang::Vi);
                        let status_val = if self.modloader_ready {
                            if is_vi { "Sẵn sàng v4.0" } else { "v4.0 Ready" }
                        } else if is_vi {
                            "Cần cài đặt"
                        } else {
                            "Needs Prep"
                        };
                        let mods_val = if is_vi {
                            format!("Đang bật {enabled_mods}")
                        } else {
                            format!("{enabled_mods} Active")
                        };
                        let saves_val = if self.save_dir_present {
                            if is_vi { "Đã bảo vệ" } else { "Protected" }
                        } else if is_vi {
                            "Hồ sơ mới"
                        } else {
                            "New Profile"
                        };
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 8.0;
                            if dashboard_stat_tile(
                                ui,
                                tile_w,
                                UiIcon::ShieldCheck,
                                t.tile_status_label,
                                status_val,
                                if self.modloader_ready { OLIVE_READY } else { RUST_WARN },
                            )
                            .clicked()
                            {
                                self.active_tab = NavTab::Settings;
                            }
                            if dashboard_stat_tile(
                                ui,
                                tile_w,
                                UiIcon::Pkg,
                                t.tile_mods_label,
                                &mods_val,
                                if enabled_mods > 0 { SAND_BRIGHT } else { TEXT_MUTED },
                            )
                            .clicked()
                            {
                                self.active_tab = NavTab::Mods;
                            }
                            if dashboard_stat_tile(
                                ui,
                                tile_w,
                                UiIcon::Folder,
                                t.tile_saves_label,
                                saves_val,
                                if self.save_dir_present { OLIVE_READY } else { TEXT_MUTED },
                            )
                            .clicked()
                            {
                                self.active_tab = NavTab::Saves;
                                self.refresh_save_backups();
                            }
                        });

                        ui.add_space(12.0);
                        ui.separator();
                        ui.add_space(8.0);

                        let active_chips: Vec<(UiIcon, String)> = {
                            let mut v = Vec::new();
                            if self.cfg.desktop_mode {
                                v.push((UiIcon::Sliders, "PC Controls".to_string()));
                            }
                            if self.cfg.enable_caps {
                                v.push((UiIcon::Coins, format!("Caps {}", self.cfg.caps_value)));
                            }
                            if self.cfg.premium {
                                v.push((UiIcon::Crown, "Premium + Extra".to_string()));
                            }
                            if self.cfg.shop_bypass {
                                v.push((UiIcon::ShieldCheck, "Offline Shop".to_string()));
                            }
                            if self.cfg.grant_belaz {
                                v.push((UiIcon::Wrench, "BelAZ".to_string()));
                            }
                            if self.cfg.unbreakable_belaz {
                                v.push((UiIcon::Wrench, "Unbreakable BelAZ".to_string()));
                            }
                            if self.cfg.high_ram_mode {
                                v.push((UiIcon::Terminal, "4GB+ Boost".to_string()));
                            }
                            v
                        };

                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(t.active_cfg_label)
                                    .size(11.0)
                                    .strong()
                                    .color(SAND_BASE),
                            );
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if ui
                                    .add(
                                        egui::Button::new(
                                            RichText::new(t.btn_configure)
                                                .size(11.0)
                                                .color(SAND_HOVER),
                                        )
                                        .fill(Color32::TRANSPARENT)
                                        .stroke(Stroke::NONE),
                                    )
                                    .clicked()
                                {
                                    self.active_tab = NavTab::Patches;
                                }
                            });
                        });
                        ui.add_space(4.0);
                        if active_chips.is_empty() {
                            ui.label(RichText::new(t.vanilla_label).size(11.5).color(TEXT_MUTED));
                        } else {
                            ui.horizontal_wrapped(|ui| {
                                ui.spacing_mut().item_spacing = Vec2::new(6.0, 5.0);
                                for (icon, text) in &active_chips {
                                    icon_chip(ui, *icon, text, SAND_BRIGHT);
                                }
                            });
                        }

                        ui.add_space(10.0);
                        let high_ram_lbl = match self.cfg.language {
                            Lang::Vi => "Tăng tốc RAM 4 GB+ (Pin texture trên VRAM + Nạp CAR trên RAM + Giảm giật GC)",
                            Lang::En => "4 GB+ RAM Performance Boost (VRAM Texture Pinning + Resident CAR + Fast GC)",
                        };
                        if ui
                            .checkbox(
                                &mut self.cfg.high_ram_mode,
                                RichText::new(high_ram_lbl).size(12.0).color(TEXT_BONE),
                            )
                            .changed()
                        {
                            self.save_config();
                            let mods_dir = PathBuf::from(self.cfg.runtime_dir.trim())
                                .join("Resources")
                                .join("mods");
                            let _ = write_mod_index_with_opts(&mods_dir, Some(self.cfg.high_ram_mode));
                        }

                        ui.add_space(10.0);
                        ui.horizontal(|ui| {
                            if ui
                                .add(
                                    egui::Button::new(
                                        RichText::new(t.btn_browse_mods_short)
                                            .size(12.5)
                                            .strong()
                                            .color(SAND_BRIGHT),
                                    )
                                    .min_size(Vec2::new(104.0, 32.0)),
                                )
                                .clicked()
                            {
                                self.active_tab = NavTab::Mods;
                                self.mods_sub_tab = ModsSubTab::BrowseGitHub;
                            }
                            if self.checking_updates {
                                draw_loading_spinner(ui, 15.0, SAND_BRIGHT);
                            }
                            if ui
                                .add_enabled(
                                    !self.checking_updates && !self.busy,
                                    egui::Button::new(
                                        RichText::new(if self.checking_updates {
                                            t.dock_checking_updates
                                        } else {
                                            t.dock_check_updates
                                        })
                                        .size(12.5),
                                    )
                                    .min_size(Vec2::new(112.0, 32.0)),
                                )
                                .clicked()
                            {
                                self.start_update_check();
                            }
                            if ui
                                .add(
                                    egui::Button::new(RichText::new(t.dock_open_game_dir).size(12.5))
                                        .min_size(Vec2::new(96.0, 32.0)),
                                )
                                .clicked()
                            {
                                open_folder(&PathBuf::from(&self.cfg.runtime_dir));
                            }
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if ui
                                    .add(
                                        egui::Button::new(
                                            RichText::new("Android >")
                                                .size(12.5)
                                                .color(SAND_HOVER),
                                        )
                                        .fill(Color32::TRANSPARENT)
                                        .stroke(Stroke::NONE),
                                    )
                                    .clicked()
                                {
                                    self.active_tab = NavTab::Android;
                                }
                            });
                        });
                    });

                if self.show_logs {
                    ui.add_space(10.0);
                    self.ui_log_drawer(ui, 488.0, 125.0);
                }
            });
        });
    }

    fn ui_log_drawer(&self, ui: &mut egui::Ui, width: f32, height: f32) {
        let t = ui_text(self.cfg.language);
        egui::Frame::new()
            .fill(BG_PANEL_GLASS)
            .stroke(Stroke::new(1.0, BORDER_STEEL))
            .corner_radius(CornerRadius::same(1))
            .inner_margin(egui::Margin::same(10))
            .show(ui, |ui| {
                ui.set_width(width);
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(t.diag_title)
                            .size(11.0)
                            .strong()
                            .color(SAND_BASE),
                    );
                    let err_log = PathBuf::from(&self.cfg.runtime_dir).join("dayr_pc_error.log");
                    if err_log.is_file() {
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if ui
                                .button(RichText::new(t.open_crash_log).size(10.5).color(RUST_WARN))
                                .clicked()
                            {
                                open_file_in_os(&err_log);
                            }
                        });
                    }
                });
                ui.add_space(4.0);
                egui::ScrollArea::vertical()
                    .max_height(height)
                    .stick_to_bottom(true)
                    .show(ui, |ui| {
                        for line in &self.logs {
                            ui.label(
                                RichText::new(format!("> {line}"))
                                    .monospace()
                                    .size(11.0)
                                    .color(TEXT_MUTED),
                            );
                        }
                    });
            });
    }

    fn ui_patches_tab(&mut self, ui: &mut egui::Ui) {
        let t = ui_text(self.cfg.language);
        ui.add_space(10.0);
        egui::ScrollArea::vertical().show(ui, |ui| {
            egui::Frame::new()
                .fill(BG_PANEL_GLASS)
                .stroke(Stroke::new(1.0, BORDER_STEEL))
                .corner_radius(CornerRadius::same(5))
                .inner_margin(egui::Margin::same(20))
                .show(ui, |ui| {
                    ui.set_width((ui.available_width() - 28.0).max(520.0));
                    ui.horizontal(|ui| {
                        draw_inline_icon(ui, 20.0, UiIcon::Sliders, SAND_BRIGHT);
                        ui.add_space(8.0);
                        ui.label(
                            RichText::new(t.patches_header)
                                .size(16.0)
                                .strong()
                                .color(SAND_BRIGHT),
                        );
                    });
                    ui.add_space(6.0);
                    ui.separator();
                    ui.add_space(10.0);

                    let mut dirty = false;
                    dirty |= option_card_row(
                        ui,
                        UiIcon::Sliders,
                        TEXT_MUTED,
                        t.patch_desktop,
                        t.patch_desktop_sub,
                        &mut self.cfg.desktop_mode,
                        None,
                    );
                    ui.add_space(6.0);
                    dirty |= option_card_row(
                        ui,
                        UiIcon::Coins,
                        SAND_BRIGHT,
                        t.patch_caps,
                        t.patch_caps_sub,
                        &mut self.cfg.enable_caps,
                        Some(&mut self.cfg.caps_value),
                    );
                    ui.add_space(6.0);
                    dirty |= option_card_row(
                        ui,
                        UiIcon::Crown,
                        SAND_BRIGHT,
                        t.patch_premium,
                        t.patch_premium_sub,
                        &mut self.cfg.premium,
                        None,
                    );
                    ui.add_space(6.0);
                    dirty |= option_card_row(
                        ui,
                        UiIcon::ShieldCheck,
                        OLIVE_READY,
                        t.patch_shop_bypass,
                        t.patch_shop_sub,
                        &mut self.cfg.shop_bypass,
                        None,
                    );
                    ui.add_space(6.0);
                    dirty |= option_card_row(
                        ui,
                        UiIcon::Wrench,
                        TEXT_MUTED,
                        t.patch_grant_belaz,
                        t.patch_belaz_sub,
                        &mut self.cfg.grant_belaz,
                        None,
                    );
                    ui.add_space(6.0);
                    dirty |= option_card_row(
                        ui,
                        UiIcon::Wrench,
                        TEXT_MUTED,
                        t.patch_unbreakable_belaz,
                        t.patch_unbreakable_sub,
                        &mut self.cfg.unbreakable_belaz,
                        None,
                    );
                    ui.add_space(6.0);
                    let high_ram_changed = option_card_row(
                        ui,
                        UiIcon::Terminal,
                        SAND_BRIGHT,
                        match self.cfg.language {
                            Lang::Vi => "Tăng tốc hiệu năng (RAM 4 GB+)",
                            Lang::En => "4 GB+ RAM Performance Boost",
                        },
                        match self.cfg.language {
                            Lang::Vi => "Giữ texture mod trên VRAM, nạp toàn bộ CAR vào RAM 4 GB LAA, đệm 144 ô bản đồ & giảm giật Lua GC",
                            Lang::En => "Pin mod textures in VRAM, keep CAR resident in 4 GB LAA RAM, cache 144 map tiles & cut Lua GC pauses",
                        },
                        &mut self.cfg.high_ram_mode,
                        None,
                    );
                    if high_ram_changed {
                        let mods_dir = PathBuf::from(self.cfg.runtime_dir.trim())
                            .join("Resources")
                            .join("mods");
                        let _ = write_mod_index_with_opts(&mods_dir, Some(self.cfg.high_ram_mode));
                    }
                    dirty |= high_ram_changed;

                    if dirty {
                        self.save_config();
                    }

                    ui.add_space(16.0);
                    ui.horizontal(|ui| {
                        if ui
                            .add_enabled(
                                !self.busy,
                                egui::Button::new(
                                    RichText::new(t.btn_apply_patches_fast)
                                        .size(13.5)
                                        .strong()
                                        .color(SAND_BRIGHT),
                                )
                                .fill(Color32::from_rgb(56, 44, 24))
                                .stroke(Stroke::new(1.0, SAND_HOVER))
                                .min_size(Vec2::new(210.0, 40.0)),
                            )
                            .clicked()
                        {
                            self.start_prepare_worker(None, true);
                        }
                        ui.add_space(12.0);
                        if ui
                            .add_enabled(
                                !self.busy,
                                egui::Button::new(
                                    RichText::new(t.btn_full_reextract).size(13.5),
                                )
                                .min_size(Vec2::new(215.0, 40.0)),
                            )
                            .clicked()
                        {
                            self.start_prepare_worker(None, false);
                        }
                    });
                });
        });
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct SplitPaneLayout {
    stacked: bool,
    list_size: Vec2,
    detail_size: Vec2,
}

const MODS_SPLIT_BREAKPOINT_W: f32 = 680.0;
const MODS_SPLIT_GAP: f32 = 16.0;

fn compute_split_pane_layout(avail: Vec2) -> SplitPaneLayout {
    let avail_w = avail.x.max(280.0);
    let avail_h = avail.y.max(200.0);
    if avail_w < MODS_SPLIT_BREAKPOINT_W {
        let usable_h = (avail_h - MODS_SPLIT_GAP).max(200.0);
        let list_h = (usable_h * 0.45)
            .clamp(140.0, 340.0)
            .min((usable_h - 110.0).max(110.0));
        let detail_h = (usable_h - list_h).max(110.0);
        SplitPaneLayout {
            stacked: true,
            list_size: Vec2::new(avail_w, list_h),
            detail_size: Vec2::new(avail_w, detail_h),
        }
    } else {
        let usable_w = (avail_w - MODS_SPLIT_GAP).max(480.0);
        let left_w = (usable_w * 0.38)
            .clamp(270.0, 480.0)
            .min((usable_w - 260.0).max(220.0));
        let right_w = (usable_w - left_w).max(240.0);
        SplitPaneLayout {
            stacked: false,
            list_size: Vec2::new(left_w, avail_h),
            detail_size: Vec2::new(right_w, avail_h),
        }
    }
}

fn show_responsive_split<T>(
    ui: &mut egui::Ui,
    layout: SplitPaneLayout,
    state: &mut T,
    left_ui: impl FnOnce(&mut T, &mut egui::Ui),
    right_ui: impl FnOnce(&mut T, &mut egui::Ui),
) {
    if layout.stacked {
        ui.allocate_ui_with_layout(layout.list_size, Layout::top_down(Align::LEFT), |ui| {
            ui.set_min_size(layout.list_size);
            ui.set_max_size(layout.list_size);
            left_ui(state, ui);
        });
        ui.add_space(4.0);
        ui.separator();
        ui.add_space(4.0);
        ui.allocate_ui_with_layout(layout.detail_size, Layout::top_down(Align::LEFT), |ui| {
            ui.set_min_size(layout.detail_size);
            ui.set_max_size(layout.detail_size);
            right_ui(state, ui);
        });
    } else {
        let total = Vec2::new(
            layout.list_size.x + MODS_SPLIT_GAP + layout.detail_size.x,
            layout.list_size.y,
        );
        ui.allocate_ui_with_layout(total, Layout::left_to_right(Align::Min), |ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            ui.allocate_ui_with_layout(layout.list_size, Layout::top_down(Align::LEFT), |ui| {
                ui.set_min_size(layout.list_size);
                ui.set_max_size(layout.list_size);
                left_ui(state, ui);
            });
            ui.separator();
            ui.allocate_ui_with_layout(
                layout.detail_size,
                Layout::top_down(Align::LEFT),
                |ui| {
                    ui.set_min_size(layout.detail_size);
                    ui.set_max_size(layout.detail_size);
                    right_ui(state, ui);
                },
            );
        });
    }
}

impl LauncherApp {
    fn ui_mods_tab(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let t = ui_text(self.cfg.language);
        let has_dev_mods_dir = self.base_dir.join("dev_mods").is_dir();

        if !self.remote_mods_loaded_once && !self.remote_mods_loading {
            self.start_fetch_github_mods();
        }
        let updatable_count = self.count_updatable_mods();
        let update_all_lbl = if updatable_count > 0 {
            format!("{} ({updatable_count})", t.btn_update_all_mods)
        } else {
            t.btn_update_all_mods.to_string()
        };

        ui.add_space(10.0);
        let outer_avail = ui.available_size();
        let inner_w = (outer_avail.x - 28.0).max(320.0);
        let inner_h = (outer_avail.y - 24.0).max(260.0);
        egui::Frame::new()
            .fill(BG_PANEL_GLASS)
            .stroke(Stroke::new(1.0, BORDER_STEEL))
            .corner_radius(CornerRadius::same(5))
            .inner_margin(egui::Margin::same(20))
            .show(ui, |ui| {
                ui.set_min_size(Vec2::new(inner_w, inner_h));
                ui.set_max_size(Vec2::new(inner_w, inner_h));
                ui.horizontal(|ui| {
                    draw_inline_icon(ui, 20.0, UiIcon::Pkg, SAND_BRIGHT);
                    ui.add_space(8.0);
                    ui.label(
                        RichText::new(t.mods_header)
                            .size(16.0)
                            .strong()
                            .color(SAND_BRIGHT),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let header_btn_h = 34.0;
                        let draw_update_all_btn = |ui: &mut egui::Ui, busy: bool, has_mods: bool| {
                            let (fill, stroke_col, fg) = if updatable_count > 0 {
                                (Color32::from_rgb(66, 50, 22), SAND_HOVER, SAND_BRIGHT)
                            } else {
                                (BG_SURFACE, BORDER_STEEL, SAND_BRIGHT)
                            };
                            let resp = ui.add_enabled(
                                !busy && has_mods,
                                egui::Button::new(
                                    RichText::new(&update_all_lbl)
                                        .size(13.0)
                                        .strong()
                                        .color(fg),
                                )
                                .fill(fill)
                                .stroke(Stroke::new(if updatable_count > 0 { 1.5 } else { 1.0 }, stroke_col))
                                .min_size(Vec2::new(112.0, header_btn_h)),
                            );
                            if resp.hovered() && !busy && has_mods {
                                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                            }
                            resp.clicked()
                        };

                        match self.mods_sub_tab {
                            ModsSubTab::Installed => {
                                if ui
                                    .add(
                                        egui::Button::new(RichText::new(t.btn_open_mods_dir).size(13.0))
                                            .min_size(Vec2::new(110.0, header_btn_h)),
                                    )
                                    .clicked()
                                {
                                    let rt = PathBuf::from(&self.cfg.runtime_dir);
                                    open_folder(&runtime::resource_dir_for(&rt).join("mods"));
                                }
                                if ui
                                    .add(
                                        egui::Button::new(RichText::new(t.btn_refresh_index).size(13.0))
                                            .min_size(Vec2::new(88.0, header_btn_h)),
                                    )
                                    .clicked()
                                {
                                    let rt = PathBuf::from(&self.cfg.runtime_dir);
                                    let mdir = runtime::resource_dir_for(&rt).join("mods");
                                    let _ = write_mod_index(&mdir);
                                    self.refresh_mods();
                                    self.log("Regenerated mods/mod_index.json.");
                                }
                                if draw_update_all_btn(ui, self.busy, !self.mods.is_empty()) {
                                    self.start_update_all_mods();
                                }
                                if ui
                                    .add(
                                        egui::Button::new(
                                            RichText::new(t.btn_import_mod)
                                                .size(13.0)
                                                .strong()
                                                .color(SAND_BRIGHT),
                                        )
                                        .fill(Color32::from_rgb(44, 36, 22))
                                        .stroke(Stroke::new(1.0, SAND_BASE))
                                        .min_size(Vec2::new(136.0, header_btn_h)),
                                    )
                                    .clicked()
                                {
                                    self.import_mod_dialog();
                                }
                            }
                            ModsSubTab::BrowseGitHub => {
                                if ui
                                    .add(
                                        egui::Button::new(RichText::new(t.btn_open_github).size(13.0))
                                            .min_size(Vec2::new(104.0, header_btn_h)),
                                    )
                                    .clicked()
                                {
                                    open_url_in_browser(
                                        "https://github.com/vinhelysia/geiger-mod-loader/tree/main/mods",
                                    );
                                }
                                let refresh_lbl = if self.remote_mods_loading {
                                    t.btn_working
                                } else {
                                    t.mods_github_refresh
                                };
                                if ui
                                    .add_enabled(
                                        !self.remote_mods_loading,
                                        egui::Button::new(
                                            RichText::new(refresh_lbl).size(13.0).color(SAND_BRIGHT),
                                        )
                                        .min_size(Vec2::new(118.0, header_btn_h)),
                                    )
                                    .clicked()
                                {
                                    self.start_fetch_github_mods();
                                }
                                if draw_update_all_btn(ui, self.busy, !self.mods.is_empty()) {
                                    self.start_update_all_mods();
                                }
                                if self.remote_mods_loading {
                                    draw_loading_spinner(ui, 18.0, SAND_BRIGHT);
                                }
                            }
                            ModsSubTab::DevMods => {
                                if ui
                                    .add(
                                        egui::Button::new(
                                            RichText::new(t.btn_open_dev_mods_dir).size(13.0),
                                        )
                                        .min_size(Vec2::new(112.0, header_btn_h)),
                                    )
                                    .clicked()
                                {
                                    open_folder(&self.base_dir.join("dev_mods"));
                                }
                                if ui
                                    .add(
                                        egui::Button::new(RichText::new(t.mods_github_refresh).size(13.0))
                                            .min_size(Vec2::new(104.0, header_btn_h)),
                                    )
                                    .clicked()
                                {
                                    self.refresh_mods();
                                }
                            }
                        }
                    });
                });

                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    let mut tabs = vec![
                        (
                            ModsSubTab::Installed,
                            format!("{} ({})", t.mods_sub_installed, self.mods.len()),
                            UiIcon::Pkg,
                        ),
                        (
                            ModsSubTab::BrowseGitHub,
                            t.mods_sub_github.to_string(),
                            UiIcon::Globe,
                        ),
                    ];
                    if has_dev_mods_dir {
                        tabs.push((
                            ModsSubTab::DevMods,
                            format!("{} ({})", t.mods_sub_dev, self.dev_mods.len()),
                            UiIcon::Wrench,
                        ));
                    }
                    for (sub, lbl, icon) in tabs {
                        let active = self.mods_sub_tab == sub;
                        let fill = if active {
                            Color32::from_rgb(42, 36, 26)
                        } else {
                            BG_SURFACE
                        };
                        let stroke = if active { SAND_HOVER } else { BORDER_STEEL };
                        let fg = if active { SAND_BRIGHT } else { TEXT_MUTED };
                        let resp = egui::Frame::new()
                            .fill(fill)
                            .stroke(Stroke::new(if active { 1.5 } else { 1.0 }, stroke))
                            .corner_radius(CornerRadius::same(4))
                            .inner_margin(egui::Margin::symmetric(14, 8))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 7.0;
                                    draw_inline_icon(ui, 16.0, icon, fg);
                                    ui.label(RichText::new(&lbl).size(13.5).strong().color(fg));
                                });
                            })
                            .response
                            .interact(Sense::click());
                        if resp.hovered() {
                            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                        }
                        if resp.clicked() {
                            self.mods_sub_tab = sub;
                        }
                    }
                });

                ui.add_space(8.0);
                ui.separator();
                ui.add_space(10.0);

                match self.mods_sub_tab {
                    ModsSubTab::Installed => self.ui_mods_installed(ui, ctx),
                    ModsSubTab::BrowseGitHub => self.ui_mods_github(ui),
                    ModsSubTab::DevMods => self.ui_mods_dev(ui, ctx),
                }
            });
    }
}

struct ModCardBadge<'a> {
    text: &'a str,
    fg: Color32,
    bg: Color32,
    border: Color32,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ModCardAction {
    None,
    Select,
    Toggle,
}

#[allow(clippy::too_many_arguments)]
fn render_mod_list_card(
    ui: &mut egui::Ui,
    width: f32,
    thumb: Option<&TextureHandle>,
    title: &str,
    meta_line: &str,
    badge: Option<ModCardBadge<'_>>,
    selected: bool,
    active: bool,
    switch_opt: Option<(egui::Id, bool)>,
) -> ModCardAction {
    let (card_rect, card_resp) = ui.allocate_exact_size(Vec2::new(width, 72.0), Sense::click());

    let switch_rect = if switch_opt.is_some() {
        Some(Rect::from_min_size(
            Pos2::new(card_rect.right() - 58.0, card_rect.center().y - 13.0),
            Vec2::new(46.0, 26.0),
        ))
    } else {
        None
    };

    let switch_resp = switch_opt
        .zip(switch_rect)
        .map(|((sw_id, _), sw_rect)| ui.interact(sw_rect, sw_id, Sense::click()));

    let hovered_switch = switch_resp.as_ref().map(|r| r.hovered()).unwrap_or(false);
    if card_resp.hovered() || hovered_switch {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }

    let (card_bg, card_stroke, stroke_w) = if selected {
        (Color32::from_rgb(36, 32, 24), SAND_HOVER, 1.5)
    } else if card_resp.hovered() {
        (Color32::from_rgb(26, 30, 38), SAND_BASE, 1.0)
    } else {
        (Color32::from_rgb(17, 20, 25), BORDER_STEEL, 1.0)
    };

    let painter = ui.painter();
    painter.rect(
        card_rect,
        CornerRadius::same(5),
        card_bg,
        Stroke::new(stroke_w, card_stroke),
        egui::StrokeKind::Inside,
    );

    if selected {
        let accent = Rect::from_min_max(
            Pos2::new(card_rect.left() + 1.0, card_rect.top() + 5.0),
            Pos2::new(card_rect.left() + 5.0, card_rect.bottom() - 5.0),
        );
        painter.rect_filled(accent, CornerRadius::same(2), SAND_BRIGHT);
    }

    let thumb_rect = Rect::from_min_size(
        Pos2::new(card_rect.left() + 12.0, card_rect.center().y - 24.0),
        Vec2::splat(48.0),
    );
    paint_mod_thumb_at(painter, thumb_rect, thumb, active);

    let text_left = thumb_rect.right() + 12.0;
    let text_right = switch_rect
        .map(|r| r.left() - 10.0)
        .unwrap_or_else(|| card_rect.right() - 12.0);
    let title_col = if selected {
        SAND_BRIGHT
    } else if active {
        TEXT_BONE
    } else {
        TEXT_MUTED
    };

    if text_right > text_left + 12.0 {
        let title_clip = Rect::from_min_max(
            Pos2::new(text_left, card_rect.top() + 6.0),
            Pos2::new(text_right, card_rect.top() + 38.0),
        );
        painter.with_clip_rect(title_clip).text(
            Pos2::new(text_left, card_rect.top() + 23.0),
            egui::Align2::LEFT_CENTER,
            title,
            egui::FontId::proportional(14.5),
            title_col,
        );

        let meta_y = card_rect.top() + 48.0;
        let meta_font = egui::FontId::monospace(12.0);
        let meta_galley = painter.layout_no_wrap(meta_line.to_string(), meta_font.clone(), TEXT_MUTED);
        let meta_clip = Rect::from_min_max(
            Pos2::new(text_left, meta_y - 11.0),
            Pos2::new(text_right, meta_y + 11.0),
        );
        painter.with_clip_rect(meta_clip).text(
            Pos2::new(text_left, meta_y),
            egui::Align2::LEFT_CENTER,
            meta_line,
            meta_font,
            if active { TEXT_MUTED } else { TEXT_DIM },
        );

        if let Some(b) = badge {
            let badge_font = egui::FontId::proportional(10.5);
            let bgalley = painter.layout_no_wrap(b.text.to_string(), badge_font.clone(), b.fg);
            let pill_w = bgalley.size().x + 14.0;
            let pill_x = text_left + meta_galley.size().x + 10.0;
            if pill_x + pill_w <= text_right {
                let pill_rect = Rect::from_min_size(
                    Pos2::new(pill_x, meta_y - 9.5),
                    Vec2::new(pill_w, 19.0),
                );
                painter.rect(
                    pill_rect,
                    CornerRadius::same(4),
                    b.bg,
                    Stroke::new(1.0, b.border),
                    egui::StrokeKind::Inside,
                );
                painter.text(
                    pill_rect.center(),
                    egui::Align2::CENTER_CENTER,
                    b.text,
                    badge_font,
                    b.fg,
                );
            }
        }
    }

    if let (Some((_, sw_on)), Some(sw_rect)) = (switch_opt, switch_rect) {
        let track_col = if sw_on {
            Color32::from_rgb(76, 122, 60)
        } else {
            Color32::from_rgb(38, 42, 50)
        };
        let track_border = if hovered_switch {
            SAND_HOVER
        } else if sw_on {
            OLIVE_READY
        } else {
            BORDER_STEEL
        };
        painter.rect(
            sw_rect,
            CornerRadius::same(13),
            track_col,
            Stroke::new(1.0, track_border),
            egui::StrokeKind::Inside,
        );
        let knob_x = if sw_on {
            sw_rect.right() - 13.0
        } else {
            sw_rect.left() + 13.0
        };
        painter.circle_filled(
            Pos2::new(knob_x, sw_rect.center().y),
            9.5,
            if sw_on { Color32::from_rgb(236, 245, 230) } else { TEXT_MUTED },
        );
    }

    if switch_resp.as_ref().map(|r| r.clicked()).unwrap_or(false) {
        return ModCardAction::Toggle;
    }
    if card_resp.clicked() {
        let clicked_switch = switch_rect
            .zip(card_resp.interact_pointer_pos())
            .map(|(sw, p)| sw.contains(p))
            .unwrap_or(false);
        if !clicked_switch {
            return ModCardAction::Select;
        }
    }
    ModCardAction::None
}

fn draw_mods_loading_skeleton(ui: &mut egui::Ui, loading_label: &str, layout: SplitPaneLayout) {
    ui.ctx().request_repaint();
    let t_sec = ui.ctx().input(|i| i.time);

    egui::Frame::new()
        .fill(Color32::from_rgb(24, 28, 34))
        .stroke(Stroke::new(1.0, SAND_BASE))
        .corner_radius(CornerRadius::same(5))
        .inner_margin(egui::Margin::symmetric(16, 12))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                draw_loading_spinner(ui, 22.0, SAND_BRIGHT);
                ui.add_space(10.0);
                ui.label(RichText::new(loading_label).size(14.5).strong().color(SAND_BRIGHT));
            });
        });

    ui.add_space(10.0);
    let mut dummy = ();
    show_responsive_split(
        ui,
        layout,
        &mut dummy,
        |_, ui| {
            let card_w = (ui.available_width() - 10.0).max(180.0);
            for _ in 0..5 {
                let (rect, _) = ui.allocate_exact_size(Vec2::new(card_w, 72.0), Sense::hover());
                let painter = ui.painter();
                painter.rect(
                    rect,
                    CornerRadius::same(5),
                    Color32::from_rgb(17, 20, 25),
                    Stroke::new(1.0, BORDER_STEEL),
                    egui::StrokeKind::Inside,
                );
                let thumb_r = Rect::from_min_size(
                    Pos2::new(rect.left() + 12.0, rect.center().y - 24.0),
                    Vec2::splat(48.0),
                );
                paint_shimmer_bar(
                    painter,
                    thumb_r,
                    4,
                    t_sec,
                    Color32::from_rgb(26, 30, 38),
                    Color32::from_rgb(56, 62, 74),
                );
                let title_w = (rect.width() - 110.0).max(60.0);
                let line1 = Rect::from_min_size(
                    Pos2::new(thumb_r.right() + 12.0, rect.top() + 16.0),
                    Vec2::new(title_w, 15.0),
                );
                let line2 = Rect::from_min_size(
                    Pos2::new(thumb_r.right() + 12.0, rect.top() + 41.0),
                    Vec2::new(title_w * 0.6, 12.0),
                );
                paint_shimmer_bar(
                    painter,
                    line1,
                    3,
                    t_sec + 0.15,
                    Color32::from_rgb(28, 32, 40),
                    Color32::from_rgb(66, 72, 86),
                );
                paint_shimmer_bar(
                    painter,
                    line2,
                    3,
                    t_sec + 0.3,
                    Color32::from_rgb(24, 28, 35),
                    Color32::from_rgb(54, 60, 72),
                );
                ui.add_space(6.0);
            }
        },
        |_, ui| {
            let avail_h = ui.available_height().max(220.0);
            let avail_w = ui.available_width().max(240.0);
            let (rect, _) = ui.allocate_exact_size(Vec2::new(avail_w, avail_h.min(340.0)), Sense::hover());
            let painter = ui.painter();
            painter.rect(
                rect,
                CornerRadius::same(5),
                Color32::from_rgb(16, 19, 24),
                Stroke::new(1.0, BORDER_STEEL),
                egui::StrokeKind::Inside,
            );
            let thumb_r = Rect::from_min_size(
                Pos2::new(rect.left() + 20.0, rect.top() + 20.0),
                Vec2::splat(76.0),
            );
            paint_shimmer_bar(
                painter,
                thumb_r,
                5,
                t_sec,
                Color32::from_rgb(26, 30, 38),
                Color32::from_rgb(58, 64, 76),
            );
            let hdr_w = (rect.width() - 140.0).max(100.0);
            paint_shimmer_bar(
                painter,
                Rect::from_min_size(Pos2::new(thumb_r.right() + 16.0, rect.top() + 28.0), Vec2::new(hdr_w * 0.72, 20.0)),
                4,
                t_sec + 0.1,
                Color32::from_rgb(30, 34, 42),
                Color32::from_rgb(72, 78, 92),
            );
            paint_shimmer_bar(
                painter,
                Rect::from_min_size(Pos2::new(thumb_r.right() + 16.0, rect.top() + 58.0), Vec2::new(hdr_w * 0.45, 14.0)),
                3,
                t_sec + 0.25,
                Color32::from_rgb(24, 28, 35),
                Color32::from_rgb(54, 60, 72),
            );
            for row in 0..3 {
                let rw = (rect.width() - 48.0).max(120.0) * if row == 2 { 0.65 } else { 0.94 };
                paint_shimmer_bar(
                    painter,
                    Rect::from_min_size(
                        Pos2::new(rect.left() + 20.0, thumb_r.bottom() + 28.0 + (row as f32) * 24.0),
                        Vec2::new(rw, 14.0),
                    ),
                    3,
                    t_sec + 0.15 * (row as f64),
                    Color32::from_rgb(24, 28, 35),
                    Color32::from_rgb(56, 62, 74),
                );
            }
        },
    );
}

impl LauncherApp {
    fn ui_mods_installed(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let t = ui_text(self.cfg.language);
        if self.mods.is_empty() {
            ui.label(RichText::new(t.mods_empty).size(14.0).color(TEXT_MUTED));
            return;
        }

        let layout = compute_split_pane_layout(ui.available_size());
        let remote_updates: HashMap<String, (usize, String)> = self
            .remote_mods
            .iter()
            .enumerate()
            .map(|(i, rm)| (rm.id.clone(), (i, rm.version.clone())))
            .collect();
        let mut list_toggle_idx: Option<usize> = None;
        let mut detail_toggle_idx: Option<usize> = None;
        let mut delete_entry: Option<String> = None;
        let mut update_remote_req: Option<(usize, bool)> = None;

        show_responsive_split(
            ui,
            layout,
            self,
            |app, ui| {
                ui.label(RichText::new(t.mods_discovered).size(12.5).strong().color(SAND_BASE));
                ui.add_space(8.0);
                let list_h = ui.available_height().max(120.0);
                let total_rows = app.mods.len();
                egui::ScrollArea::vertical()
                    .id_salt("mods_list_scroll")
                    .max_height(list_h)
                    .auto_shrink([false, false])
                    .show_rows(ui, 72.0, total_rows, |ui, row_range| {
                        let card_w = (ui.available_width() - 12.0).max(180.0);
                        for idx in row_range {
                            let icon_path = app.mods[idx].icon_path.clone();
                            let row_thumb = icon_path
                                .as_deref()
                                .and_then(|p| app.get_or_load_local_thumb(ctx, p));
                            let m = &app.mods[idx];
                            let selected = app.selected_mod_idx == Some(idx);
                            let kind_tag = match m.kind {
                                ModKind::FolderLua => "LUA",
                                ModKind::FlatJson => "JSON",
                            };
                            let remote_update = remote_updates
                                .get(&m.id)
                                .filter(|(_, rv)| is_version_newer(rv, &m.version));
                            let meta_line = if let Some((_, rv)) = remote_update {
                                format!("v{} -> v{}  ·  {kind_tag}", m.version, rv)
                            } else {
                                format!("v{}  ·  {kind_tag}", m.version)
                            };
                            let badge = if remote_update.is_some() {
                                ModCardBadge {
                                    text: t.mods_badge_update,
                                    fg: SAND_BRIGHT,
                                    bg: Color32::from_rgb(56, 44, 22),
                                    border: SAND_HOVER,
                                }
                            } else if m.enabled {
                                ModCardBadge {
                                    text: t.status_enabled,
                                    fg: Color32::from_rgb(174, 224, 146),
                                    bg: Color32::from_rgb(28, 44, 24),
                                    border: OLIVE_READY,
                                }
                            } else {
                                ModCardBadge {
                                    text: t.status_disabled,
                                    fg: TEXT_MUTED,
                                    bg: Color32::from_rgb(26, 29, 35),
                                    border: BORDER_STEEL,
                                }
                            };
                            let action = render_mod_list_card(
                                ui,
                                card_w,
                                row_thumb.as_ref(),
                                &m.name,
                                &meta_line,
                                Some(badge),
                                selected,
                                m.enabled,
                                Some((ui.id().with(("inst_sw", idx)), m.enabled)),
                            );
                            match action {
                                ModCardAction::Select => {
                                    app.selected_mod_idx = Some(idx);
                                    app.confirm_delete_entry = None;
                                }
                                ModCardAction::Toggle => {
                                    list_toggle_idx = Some(idx);
                                }
                                ModCardAction::None => {}
                            }
                            ui.add_space(6.0);
                        }
                    });
            },
            |app, ui| {
                let detail_h = ui.available_height().max(120.0);
                egui::ScrollArea::vertical()
                    .id_salt("mods_installed_detail_scroll")
                    .max_height(detail_h)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        if let Some(sel_idx) = app.selected_mod_idx {
                            let sel_icon_path = app.mods.get(sel_idx).and_then(|m| m.icon_path.clone());
                            let sel_thumb_owned = sel_icon_path
                                .as_deref()
                                .and_then(|p| app.get_or_load_local_thumb(ctx, p));
                            if let Some(m) = app.mods.get(sel_idx) {
                                let sel_thumb = sel_thumb_owned.as_ref();
                                egui::Frame::new()
                                    .fill(Color32::from_rgb(16, 19, 24))
                                    .stroke(Stroke::new(1.0, BORDER_STEEL))
                                    .corner_radius(CornerRadius::same(5))
                                    .inner_margin(egui::Margin::same(20))
                                    .show(ui, |ui| {
                                        ui.horizontal(|ui| {
                                            draw_mod_thumb(ui, sel_thumb, 76.0, m.enabled);
                                            ui.add_space(12.0);
                                            ui.vertical(|ui| {
                                                ui.horizontal_wrapped(|ui| {
                                                    ui.label(
                                                        RichText::new(&m.name)
                                                            .size(18.5)
                                                            .strong()
                                                            .color(SAND_BRIGHT),
                                                    );
                                                    ui.add_space(6.0);
                                                    icon_chip(ui, UiIcon::Pkg, &format!("v{}", m.version), TEXT_BONE);
                                                });
                                                ui.add_space(4.0);
                                                ui.horizontal_wrapped(|ui| {
                                                    for (tab, label) in [
                                                        (ModDetailTab::Overview, t.mod_tab_overview),
                                                        (ModDetailTab::Source, t.mod_tab_source),
                                                    ] {
                                                        let active = app.mod_detail_tab == tab;
                                                        let tab_btn = ui.add(
                                                            egui::Button::new(
                                                                RichText::new(label).size(13.0).strong().color(if active {
                                                                    SAND_BRIGHT
                                                                } else {
                                                                    TEXT_MUTED
                                                                }),
                                                            )
                                                            .fill(if active {
                                                                Color32::from_rgb(42, 36, 26)
                                                            } else {
                                                                BG_SURFACE
                                                            })
                                                            .stroke(Stroke::new(1.0, if active { SAND_HOVER } else { BORDER_STEEL }))
                                                            .min_size(Vec2::new(96.0, 32.0)),
                                                        );
                                                        if tab_btn.hovered() {
                                                            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                                                        }
                                                        if tab_btn.clicked() {
                                                            app.mod_detail_tab = tab;
                                                        }
                                                    }
                                                    ui.add_space(8.0);
                                                    if let Some((r_idx, new_ver)) = remote_updates
                                                        .get(&m.id)
                                                        .filter(|(_, rv)| is_version_newer(rv, &m.version))
                                                    {
                                                        let upd_btn = ui.add_enabled(
                                                            !app.busy,
                                                            egui::Button::new(
                                                                RichText::new(format!("{} (v{new_ver})", t.btn_update_mod))
                                                                    .size(13.0)
                                                                    .strong()
                                                                    .color(SAND_BRIGHT),
                                                            )
                                                            .fill(Color32::from_rgb(56, 44, 24))
                                                            .stroke(Stroke::new(1.0, SAND_HOVER))
                                                            .min_size(Vec2::new(118.0, 32.0)),
                                                        );
                                                        if upd_btn.hovered() && !app.busy {
                                                            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                                                        }
                                                        if upd_btn.clicked() {
                                                            update_remote_req = Some((*r_idx, !m.enabled));
                                                        }
                                                    }
                                                    let toggle_lbl = if m.enabled { t.btn_disable_mod } else { t.btn_enable_mod };
                                                    let tog_btn = ui.add(
                                                        egui::Button::new(
                                                            RichText::new(toggle_lbl)
                                                                .size(13.0)
                                                                .strong()
                                                                .color(if m.enabled { TEXT_BONE } else { OLIVE_READY }),
                                                        )
                                                        .min_size(Vec2::new(104.0, 32.0)),
                                                    );
                                                    if tog_btn.hovered() {
                                                        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                                                    }
                                                    if tog_btn.clicked() {
                                                        detail_toggle_idx = Some(sel_idx);
                                                    }

                                                    let is_confirming = app
                                                        .confirm_delete_entry
                                                        .as_deref()
                                                        == Some(m.entry_name.as_str());
                                                    let del_label = if is_confirming {
                                                        t.btn_confirm_delete
                                                    } else {
                                                        t.btn_delete_mod
                                                    };
                                                    let del_btn = ui.add(
                                                        egui::Button::new(
                                                            RichText::new(del_label)
                                                                .size(13.0)
                                                                .color(if is_confirming {
                                                                    Color32::from_rgb(244, 179, 168)
                                                                } else {
                                                                    RUST_WARN
                                                                }),
                                                        )
                                                        .fill(if is_confirming {
                                                            Color32::from_rgb(64, 24, 22)
                                                        } else {
                                                            BG_SURFACE
                                                        })
                                                        .stroke(Stroke::new(1.0, if is_confirming { RUST_WARN } else { BORDER_STEEL }))
                                                        .min_size(Vec2::new(92.0, 32.0)),
                                                    );
                                                    if del_btn.hovered() {
                                                        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                                                    }
                                                    if del_btn.clicked() {
                                                        if is_confirming {
                                                            delete_entry = Some(m.entry_name.clone());
                                                        } else {
                                                            app.confirm_delete_entry =
                                                                Some(m.entry_name.clone());
                                                        }
                                                    }
                                                });
                                            });
                                        });
                                        ui.add_space(10.0);
                                        ui.separator();
                                        ui.add_space(10.0);

                                        match app.mod_detail_tab {
                                            ModDetailTab::Overview => {
                                                egui::Grid::new("mod_meta_grid")
                                                    .num_columns(2)
                                                    .spacing([22.0, 8.0])
                                                    .show(ui, |ui| {
                                                        ui.label(RichText::new("ID").size(12.5).color(TEXT_DIM));
                                                        ui.label(RichText::new(&m.id).monospace().size(13.5).color(TEXT_BONE));
                                                        ui.end_row();

                                                        ui.label(RichText::new("Version").size(12.5).color(TEXT_DIM));
                                                        ui.label(RichText::new(&m.version).size(13.5).color(TEXT_BONE));
                                                        ui.end_row();

                                                        ui.label(RichText::new("Author").size(12.5).color(TEXT_DIM));
                                                        ui.label(RichText::new(&m.author).size(13.5).color(TEXT_BONE));
                                                        ui.end_row();

                                                        ui.label(RichText::new("Status").size(12.5).color(TEXT_DIM));
                                                        ui.label(
                                                            RichText::new(if m.enabled {
                                                                t.status_enabled
                                                            } else {
                                                                t.status_disabled
                                                            })
                                                            .size(13.5)
                                                            .strong()
                                                            .color(if m.enabled {
                                                                OLIVE_READY
                                                            } else {
                                                                TEXT_MUTED
                                                            }),
                                                        );
                                                        ui.end_row();
                                                    });
                                                ui.add_space(14.0);
                                                ui.label(
                                                    RichText::new(if m.description.is_empty() {
                                                        "No description provided."
                                                    } else {
                                                        m.description.as_str()
                                                    })
                                                    .size(14.0)
                                                    .color(TEXT_BONE),
                                                );
                                            }
                                            ModDetailTab::Source => {
                                                let preview_h = ui.available_height().max(150.0);
                                                egui::ScrollArea::vertical()
                                                    .id_salt("mods_preview_scroll")
                                                    .max_height(preview_h)
                                                    .auto_shrink([false, false])
                                                    .show(ui, |ui| {
                                                        ui.label(
                                                            RichText::new(&m.preview)
                                                                .monospace()
                                                                .size(12.5)
                                                                .color(TEXT_MUTED),
                                                        );
                                                    });
                                            }
                                        }
                                    });
                            }
                        } else {
                            ui.label(RichText::new(t.mods_select_hint).size(14.0).color(TEXT_MUTED));
                        }
                    });
            },
        );

        if let Some((r_idx, keep_dis)) = update_remote_req {
            self.start_install_remote_mod_ex(r_idx, keep_dis);
        }
        if let Some(idx) = list_toggle_idx.or(detail_toggle_idx) {
            self.toggle_mod(idx);
        }
        if let Some(entry_name) = delete_entry {
            let rt_dir = PathBuf::from(&self.cfg.runtime_dir);
            let mods_dir = runtime::resource_dir_for(&rt_dir).join("mods");
            match delete_mod_entry(&mods_dir, &entry_name) {
                Ok(()) => {
                    self.confirm_delete_entry = None;
                    self.refresh_mods();
                    self.log(format!("Deleted mod `{entry_name}` from {}", mods_dir.display()));
                }
                Err(e) => self.log(format!("Failed to delete mod `{entry_name}`: {e}")),
            }
        }
    }

    fn ui_mods_github(&mut self, ui: &mut egui::Ui) {
        let t = ui_text(self.cfg.language);
        let search_w = (ui.available_width() * 0.42).clamp(220.0, 380.0);
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new(t.search_label).size(13.5).strong().color(TEXT_BONE));
            ui.add_sized(
                [search_w, 34.0],
                egui::TextEdit::singleline(&mut self.remote_search_query)
                    .font(egui::FontId::proportional(13.5))
                    .hint_text(t.mods_github_search_hint),
            );
            if !self.remote_search_query.is_empty()
                && ui
                    .add(
                        egui::Button::new(RichText::new("X").size(12.0).color(TEXT_MUTED))
                            .min_size(Vec2::new(30.0, 32.0)),
                    )
                    .clicked()
            {
                self.remote_search_query.clear();
            }
            if let Some(note) = &self.remote_mods_status {
                ui.add_space(6.0);
                ui.label(RichText::new(note).size(12.5).color(TEXT_DIM));
            }
        });
        ui.add_space(10.0);

        let layout = compute_split_pane_layout(ui.available_size());
        if self.remote_mods_loading && self.remote_mods.is_empty() {
            draw_mods_loading_skeleton(ui, t.mods_github_loading, layout);
            return;
        }
        if let Some(err) = &self.remote_mods_error {
            egui::Frame::new()
                .fill(Color32::from_rgb(44, 22, 20))
                .stroke(Stroke::new(1.0, RUST_WARN))
                .corner_radius(CornerRadius::same(4))
                .inner_margin(egui::Margin::same(12))
                .show(ui, |ui| {
                    ui.label(
                        RichText::new(format!("{} ({err})", t.mods_github_offline))
                            .size(13.5)
                            .color(Color32::from_rgb(244, 179, 168)),
                    );
                });
            if self.remote_mods.is_empty() {
                return;
            }
            ui.add_space(8.0);
        }
        if self.remote_mods.is_empty() {
            ui.label(RichText::new(t.mods_github_empty).size(14.0).color(TEXT_MUTED));
            return;
        }

        let installed_by_id: HashMap<String, (String, bool, usize)> = self
            .mods
            .iter()
            .enumerate()
            .map(|(i, m)| (m.id.clone(), (m.version.clone(), m.enabled, i)))
            .collect();

        let q = self.remote_search_query.trim().to_ascii_lowercase();
        let filtered_indices: Vec<usize> = self
            .remote_mods
            .iter()
            .enumerate()
            .filter(|(_, m)| {
                q.is_empty()
                    || m.name.to_ascii_lowercase().contains(&q)
                    || m.id.to_ascii_lowercase().contains(&q)
                    || m.author.to_ascii_lowercase().contains(&q)
            })
            .map(|(i, _)| i)
            .collect();

        if let Some(sel_idx) = self.selected_remote_mod_idx {
            if let Some((mid, ver, url)) = self.remote_mods.get(sel_idx).and_then(|m| {
                m.icon_url
                    .as_ref()
                    .map(|u| (m.id.clone(), m.version.clone(), u.clone()))
            }) {
                self.ensure_remote_mod_thumb(&mid, &ver, &url);
            }
        }

        let mut install_idx: Option<usize> = None;
        let mut toggle_installed_idx: Option<usize> = None;

        show_responsive_split(
            ui,
            layout,
            self,
            |app, ui| {
                let list_h = ui.available_height().max(120.0);
                let prev_item_spacing_y = ui.spacing().item_spacing.y;
                ui.spacing_mut().item_spacing.y = 6.0;
                egui::ScrollArea::vertical()
                    .id_salt("github_mods_list_scroll")
                    .max_height(list_h)
                    .auto_shrink([false, false])
                    .show_rows(ui, 72.0, filtered_indices.len(), |ui, row_range| {
                        let card_w = (ui.available_width() - 12.0).max(180.0);
                        let mut lazy_thumb_reqs: Vec<(String, String, String)> = Vec::new();
                        for row in row_range {
                            let idx = filtered_indices[row];
                            let m = &app.remote_mods[idx];
                            let selected = app.selected_remote_mod_idx == Some(idx);
                            let installed = installed_by_id.get(&m.id);
                            let has_update = installed
                                .map(|(cur_ver, _, _)| is_version_newer(&m.version, cur_ver))
                                .unwrap_or(false);
                            let thumb = m.icon_url.as_ref().and_then(|u| {
                                let tkey = thumbnail_cache_key(&m.id, &m.version, u);
                                if let Some(entry) = app.mod_thumbs.get(&tkey) {
                                    entry.as_ref()
                                } else {
                                    if !app.remote_thumbs_in_flight.contains(&tkey) {
                                        lazy_thumb_reqs.push((
                                            m.id.clone(),
                                            m.version.clone(),
                                            u.clone(),
                                        ));
                                    }
                                    None
                                }
                            });

                            let kb = (m.total_bytes as f64 / 1024.0).max(0.1);
                            let meta_line = format!("v{}  ·  {:.0} KB", m.version, kb);
                            let badge = if has_update {
                                Some(ModCardBadge {
                                    text: t.mods_badge_update,
                                    fg: SAND_BRIGHT,
                                    bg: Color32::from_rgb(56, 44, 22),
                                    border: SAND_HOVER,
                                })
                            } else if installed.is_some() {
                                Some(ModCardBadge {
                                    text: t.mods_badge_installed,
                                    fg: Color32::from_rgb(174, 224, 146),
                                    bg: Color32::from_rgb(28, 44, 24),
                                    border: OLIVE_READY,
                                })
                            } else {
                                None
                            };

                            if render_mod_list_card(
                                ui,
                                card_w,
                                thumb,
                                &m.name,
                                &meta_line,
                                badge,
                                selected,
                                installed.is_some(),
                                None,
                            ) == ModCardAction::Select
                            {
                                app.selected_remote_mod_idx = Some(idx);
                            }
                        }
                        for (mid, ver, url) in lazy_thumb_reqs {
                            app.ensure_remote_mod_thumb(&mid, &ver, &url);
                        }
                    });
                ui.spacing_mut().item_spacing.y = prev_item_spacing_y;
            },
            |app, ui| {
                let detail_h = ui.available_height().max(120.0);
                egui::ScrollArea::vertical()
                    .id_salt("github_mods_detail_scroll")
                    .max_height(detail_h)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        if let Some(sel_idx) = app.selected_remote_mod_idx {
                            if let Some(m) = app.remote_mods.get(sel_idx) {
                                let thumb = m
                                    .icon_url
                                    .as_ref()
                                    .and_then(|u| {
                                        let tkey = thumbnail_cache_key(&m.id, &m.version, u);
                                        app.mod_thumbs.get(&tkey)
                                    })
                                    .and_then(|o| o.as_ref());
                                let installed = installed_by_id.get(&m.id);
                                let has_update = installed
                                    .map(|(cur_ver, _, _)| is_version_newer(&m.version, cur_ver))
                                    .unwrap_or(false);

                                egui::Frame::new()
                                    .fill(Color32::from_rgb(16, 19, 24))
                                    .stroke(Stroke::new(1.0, BORDER_STEEL))
                                    .corner_radius(CornerRadius::same(5))
                                    .inner_margin(egui::Margin::same(20))
                                    .show(ui, |ui| {
                                        ui.horizontal(|ui| {
                                            draw_mod_thumb(ui, thumb, 76.0, installed.is_some());
                                            ui.add_space(12.0);
                                            ui.vertical(|ui| {
                                                ui.horizontal_wrapped(|ui| {
                                                    ui.label(
                                                        RichText::new(&m.name)
                                                            .size(18.5)
                                                            .strong()
                                                            .color(SAND_BRIGHT),
                                                    );
                                                    ui.add_space(6.0);
                                                    icon_chip(ui, UiIcon::Pkg, &format!("v{}", m.version), TEXT_BONE);
                                                });
                                                ui.add_space(4.0);
                                                ui.label(
                                                    RichText::new(format!("{}  ·  ID: {}", m.author, m.id))
                                                        .size(13.5)
                                                        .color(TEXT_MUTED),
                                                );
                                                ui.add_space(4.0);
                                                let meta_str = if let Some(gv) = &m.game_version {
                                                    format!(
                                                        "Target: {gv}  ·  {} files ({:.1} KB)",
                                                        m.files.len(),
                                                        m.total_bytes as f64 / 1024.0
                                                    )
                                                } else {
                                                    format!(
                                                        "{} files ({:.1} KB)",
                                                        m.files.len(),
                                                        m.total_bytes as f64 / 1024.0
                                                    )
                                                };
                                                ui.label(RichText::new(meta_str).size(12.5).color(TEXT_DIM));
                                            });
                                        });

                                        ui.add_space(12.0);
                                        ui.separator();
                                        ui.add_space(10.0);

                                        ui.label(
                                            RichText::new(if m.description.is_empty() {
                                                "No description provided."
                                            } else {
                                                m.description.as_str()
                                            })
                                            .size(14.0)
                                            .color(TEXT_BONE),
                                        );

                                        if !m.dependencies.is_empty() {
                                            ui.add_space(12.0);
                                            ui.label(
                                                RichText::new(t.mods_deps_label)
                                                    .size(13.0)
                                                    .strong()
                                                    .color(SAND_BASE),
                                            );
                                            for dep in &m.dependencies {
                                                let dep_ok = installed_by_id.contains_key(&dep.id);
                                                let ver_note = dep
                                                    .min_version
                                                    .as_deref()
                                                    .map(|v| format!(" >= {v}"))
                                                    .unwrap_or_default();
                                                let status = if dep_ok {
                                                    "installed"
                                                } else {
                                                    "will auto-install"
                                                };
                                                ui.label(
                                                    RichText::new(format!(
                                                        "• {}{} ({status})",
                                                        dep.id, ver_note
                                                    ))
                                                    .monospace()
                                                    .size(12.5)
                                                    .color(if dep_ok { OLIVE_READY } else { SAND_HOVER }),
                                                );
                                            }
                                        }

                                        ui.add_space(16.0);
                                        ui.horizontal_wrapped(|ui| {
                                            ui.spacing_mut().item_spacing.x = 10.0;
                                            let btn_text = if has_update {
                                                format!("{} (v{})", t.btn_update_mod, m.version)
                                            } else if installed.is_some() {
                                                t.btn_reinstall_mod.to_string()
                                            } else {
                                                t.btn_install_mod.to_string()
                                            };
                                            let primary_btn = ui.add_enabled(
                                                !app.busy,
                                                egui::Button::new(
                                                    RichText::new(btn_text)
                                                        .size(14.0)
                                                        .strong()
                                                        .color(SAND_BRIGHT),
                                                )
                                                .fill(Color32::from_rgb(56, 44, 24))
                                                .stroke(Stroke::new(1.0, SAND_HOVER))
                                                .min_size(Vec2::new(156.0, 38.0)),
                                            );
                                            if primary_btn.hovered() && !app.busy {
                                                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                                            }
                                            if primary_btn.clicked() {
                                                install_idx = Some(sel_idx);
                                            }

                                            if let Some((_, is_enabled, local_idx)) = installed {
                                                let toggle_lbl = if *is_enabled {
                                                    t.btn_disable_mod
                                                } else {
                                                    t.btn_enable_mod
                                                };
                                                let tog_btn = ui.add(
                                                    egui::Button::new(
                                                        RichText::new(toggle_lbl)
                                                            .size(13.5)
                                                            .strong()
                                                            .color(if *is_enabled { TEXT_BONE } else { OLIVE_READY }),
                                                    )
                                                    .min_size(Vec2::new(116.0, 38.0)),
                                                );
                                                if tog_btn.hovered() {
                                                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                                                }
                                                if tog_btn.clicked() {
                                                    toggle_installed_idx = Some(*local_idx);
                                                }
                                            }

                                            let gh_btn = ui.add(
                                                egui::Button::new(RichText::new(t.btn_open_github).size(13.5))
                                                    .min_size(Vec2::new(126.0, 38.0)),
                                            );
                                            if gh_btn.hovered() {
                                                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                                            }
                                            if gh_btn.clicked() {
                                                open_url_in_browser(&m.github_url);
                                            }

                                            if app.busy {
                                                draw_loading_spinner(ui, 18.0, SAND_BRIGHT);
                                                ui.label(
                                                    RichText::new(&app.status_line)
                                                        .size(13.0)
                                                        .color(SAND_BRIGHT),
                                                );
                                            }
                                        });
                                    });
                            }
                        } else {
                            ui.label(RichText::new(t.mods_select_hint).size(14.0).color(TEXT_MUTED));
                        }
                    });
            },
        );

        if let Some(idx) = install_idx {
            self.start_install_remote_mod(idx);
        }
        if let Some(local_idx) = toggle_installed_idx {
            self.toggle_mod(local_idx);
        }
    }

    fn ui_mods_dev(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let t = ui_text(self.cfg.language);
        ui.label(RichText::new(t.mods_dev_hint).size(13.5).color(TEXT_MUTED));
        ui.add_space(8.0);

        if self.dev_mods.is_empty() {
            ui.label(RichText::new(t.mods_dev_empty).size(14.0).color(TEXT_MUTED));
            return;
        }

        let layout = compute_split_pane_layout(ui.available_size());
        let mut load_idx: Option<usize> = None;

        show_responsive_split(
            ui,
            layout,
            self,
            |app, ui| {
                let list_h = ui.available_height().max(120.0);
                let total_rows = app.dev_mods.len();
                egui::ScrollArea::vertical()
                    .id_salt("dev_mods_list_scroll")
                    .max_height(list_h)
                    .auto_shrink([false, false])
                    .show_rows(ui, 72.0, total_rows, |ui, row_range| {
                        let card_w = (ui.available_width() - 12.0).max(180.0);
                        for idx in row_range {
                            let icon_path = app.dev_mods[idx].icon_path.clone();
                            let row_thumb = icon_path
                                .as_deref()
                                .and_then(|p| app.get_or_load_local_thumb(ctx, p));
                            let m = &app.dev_mods[idx];
                            let selected = app.selected_dev_mod_idx == Some(idx);
                            let meta_line = format!("{}  ·  v{}", m.id, m.version);
                            if render_mod_list_card(
                                ui,
                                card_w,
                                row_thumb.as_ref(),
                                &m.name,
                                &meta_line,
                                None,
                                selected,
                                true,
                                None,
                            ) == ModCardAction::Select
                            {
                                app.selected_dev_mod_idx = Some(idx);
                            }
                            ui.add_space(6.0);
                        }
                    });
            },
            |app, ui| {
                let detail_h = ui.available_height().max(120.0);
                egui::ScrollArea::vertical()
                    .id_salt("dev_mods_detail_scroll")
                    .max_height(detail_h)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        if let Some(sel_idx) = app.selected_dev_mod_idx {
                            let sel_icon_path = app.dev_mods.get(sel_idx).and_then(|m| m.icon_path.clone());
                            let sel_thumb_owned = sel_icon_path
                                .as_deref()
                                .and_then(|p| app.get_or_load_local_thumb(ctx, p));
                            if let Some(m) = app.dev_mods.get(sel_idx) {
                                let sel_thumb = sel_thumb_owned.as_ref();
                                egui::Frame::new()
                                    .fill(Color32::from_rgb(16, 19, 24))
                                    .stroke(Stroke::new(1.0, BORDER_STEEL))
                                    .corner_radius(CornerRadius::same(5))
                                    .inner_margin(egui::Margin::same(20))
                                    .show(ui, |ui| {
                                        ui.horizontal(|ui| {
                                            draw_mod_thumb(ui, sel_thumb, 76.0, true);
                                            ui.add_space(12.0);
                                            ui.vertical(|ui| {
                                                ui.horizontal_wrapped(|ui| {
                                                    ui.label(
                                                        RichText::new(&m.name)
                                                            .size(18.5)
                                                            .strong()
                                                            .color(SAND_BRIGHT),
                                                    );
                                                    ui.add_space(6.0);
                                                    icon_chip(ui, UiIcon::Pkg, &format!("v{}", m.version), TEXT_BONE);
                                                });
                                                ui.add_space(4.0);
                                                ui.label(
                                                    RichText::new(format!("ID: {}  ·  {}", m.id, m.author))
                                                        .size(13.5)
                                                        .color(TEXT_MUTED),
                                                );
                                            });
                                        });
                                        ui.add_space(12.0);
                                        ui.separator();
                                        ui.add_space(10.0);
                                        ui.label(
                                            RichText::new(if m.description.is_empty() {
                                                "No description provided."
                                            } else {
                                                m.description.as_str()
                                            })
                                            .size(14.0)
                                            .color(TEXT_BONE),
                                        );
                                        ui.add_space(16.0);
                                        let load_btn = ui.add(
                                            egui::Button::new(
                                                RichText::new(t.btn_load_dev_mod)
                                                    .size(14.0)
                                                    .strong()
                                                    .color(SAND_BRIGHT),
                                            )
                                            .fill(Color32::from_rgb(56, 44, 24))
                                            .stroke(Stroke::new(1.0, SAND_HOVER))
                                            .min_size(Vec2::new(156.0, 38.0)),
                                        );
                                        if load_btn.hovered() {
                                            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                                        }
                                        if load_btn.clicked() {
                                            load_idx = Some(sel_idx);
                                        }
                                    });
                            }
                        } else {
                            ui.label(RichText::new(t.mods_select_hint).size(14.0).color(TEXT_MUTED));
                        }
                    });
            },
        );

        if let Some(idx) = load_idx {
            self.load_dev_mod(idx);
        }
    }

    fn ui_saves_tab(&mut self, ui: &mut egui::Ui) {
        let t = ui_text(self.cfg.language);
        ui.add_space(10.0);
        let outer_avail = ui.available_size();
        let inner_w = (outer_avail.x - 38.0).max(300.0);
        let inner_h = (outer_avail.y - 38.0).max(240.0);
        egui::Frame::new()
            .fill(BG_PANEL_GLASS)
            .stroke(Stroke::new(1.0, BORDER_STEEL))
            .corner_radius(CornerRadius::same(5))
            .inner_margin(egui::Margin::same(20))
            .show(ui, |ui| {
                ui.set_min_size(Vec2::new(inner_w, inner_h));
                ui.set_max_size(Vec2::new(inner_w, inner_h));
                ui.horizontal(|ui| {
                    draw_inline_icon(ui, 20.0, UiIcon::Folder, SAND_BRIGHT);
                    ui.add_space(8.0);
                    ui.label(
                        RichText::new(t.saves_header)
                            .size(16.0)
                            .strong()
                            .color(SAND_BRIGHT),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let btn_h = 34.0;
                        if ui
                            .add(egui::Button::new(RichText::new(t.dock_open_game_dir).size(13.0)).min_size(Vec2::new(98.0, btn_h)))
                            .clicked()
                        {
                            if let Some(save_dir) = find_pc_save_dir() {
                                open_folder(&save_dir);
                            } else {
                                open_folder(&self.backup_root());
                            }
                        }
                        if ui
                            .add_enabled(
                                !self.busy,
                                egui::Button::new(RichText::new(t.dock_import_save).size(13.0)).min_size(Vec2::new(112.0, btn_h)),
                            )
                            .clicked()
                        {
                            self.import_saves_zip_dialog();
                        }
                        if ui
                            .add_enabled(
                                !self.busy,
                                egui::Button::new(RichText::new(t.dock_export_save).size(13.0)).min_size(Vec2::new(112.0, btn_h)),
                            )
                            .clicked()
                        {
                            self.export_saves_zip_dialog();
                        }
                        if ui
                            .add_enabled(
                                !self.busy,
                                egui::Button::new(
                                    RichText::new(t.dock_backup_saves).size(13.0).strong().color(SAND_BRIGHT),
                                )
                                .min_size(Vec2::new(116.0, btn_h)),
                            )
                            .clicked()
                        {
                            self.backup_saves_now();
                        }
                    });
                });
                ui.add_space(6.0);
                ui.label(RichText::new(t.saves_sub).size(13.0).color(TEXT_MUTED));
                ui.add_space(6.0);
                ui.separator();
                ui.add_space(8.0);

                ui.horizontal(|ui| {
                    icon_chip(
                        ui,
                        UiIcon::Folder,
                        if self.save_dir_present {
                            "Active PC Save: Found"
                        } else {
                            "Active PC Save: Empty"
                        },
                        if self.save_dir_present {
                            OLIVE_READY
                        } else {
                            TEXT_MUTED
                        },
                    );
                    icon_chip(
                        ui,
                        UiIcon::Download,
                        &format!("Snapshots: {}", self.save_backups.len()),
                        TEXT_BONE,
                    );
                    if ui.button(t.btn_refresh_index).clicked() {
                        self.save_dir_present = find_pc_save_dir().is_some();
                        self.refresh_save_backups();
                    }
                });
                ui.add_space(10.0);

                if self.save_backups.is_empty() {
                    ui.label(RichText::new(t.saves_empty).color(TEXT_MUTED));
                    return;
                }

                let mut pending_restore_zip: Option<PathBuf> = None;
                let mut pending_restore_dir: Option<PathBuf> = None;
                let mut pending_enable_mods: Option<Vec<String>> = None;
                let snapshots = self.save_backups.clone();

                let saves_h = ui.available_height().max(140.0);
                egui::ScrollArea::vertical()
                    .id_salt("saves_vault_scroll")
                    .max_height(saves_h)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        for entry in &snapshots {
                            let kb = (entry.total_bytes + 1023) / 1024;
                            let mut disabled_ids = Vec::new();
                            let mut missing_count = 0usize;
                            if let Some(mods) = &entry.saved_mods {
                                for req in mods {
                                    match self.mods.iter().find(|m| m.id == req.id) {
                                        None => missing_count += 1,
                                        Some(m) if !m.enabled => disabled_ids.push(m.id.clone()),
                                        Some(_) => {}
                                    }
                                }
                            }

                            egui::Frame::new()
                                .fill(Color32::from_rgb(17, 19, 24))
                                .stroke(Stroke::new(1.0, BORDER_STEEL))
                                .corner_radius(CornerRadius::same(2))
                                .inner_margin(egui::Margin::symmetric(12, 9))
                                .show(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        draw_inline_icon(
                                            ui,
                                            16.0,
                                            if entry.is_zip {
                                                UiIcon::Download
                                            } else {
                                                UiIcon::Folder
                                            },
                                            SAND_BRIGHT,
                                        );
                                        ui.add_space(4.0);
                                        ui.vertical(|ui| {
                                            ui.horizontal(|ui| {
                                                ui.label(
                                                    RichText::new(&entry.display_name)
                                                        .size(14.0)
                                                        .strong()
                                                        .color(TEXT_BONE),
                                                );
                                                ui.label(
                                                    RichText::new(if entry.is_zip {
                                                        "[ZIP]"
                                                    } else {
                                                        "[FOLDER]"
                                                    })
                                                    .monospace()
                                                    .size(11.5)
                                                    .color(SAND_BASE),
                                                );
                                                ui.label(
                                                    RichText::new(format!(
                                                        "{} file(s) • {} KB",
                                                        entry.file_count, kb
                                                    ))
                                                    .size(12.5)
                                                    .color(TEXT_MUTED),
                                                );
                                            });
                                            if let Some(mods) = &entry.saved_mods {
                                                let mod_ok =
                                                    disabled_ids.is_empty() && missing_count == 0;
                                                ui.horizontal(|ui| {
                                                    draw_inline_icon(
                                                        ui,
                                                        14.0,
                                                        UiIcon::ShieldCheck,
                                                        if mod_ok {
                                                            OLIVE_READY
                                                        } else {
                                                            RUST_WARN
                                                        },
                                                    );
                                                    let summary = if mods.is_empty() {
                                                        "Vanilla save (0 mods)".to_string()
                                                    } else if mod_ok {
                                                        format!(
                                                            "{} mod(s) matched",
                                                            mods.len()
                                                        )
                                                    } else {
                                                        format!(
                                                            "{} mod(s) • {} disabled, {} missing",
                                                            mods.len(),
                                                            disabled_ids.len(),
                                                            missing_count
                                                        )
                                                    };
                                                    ui.label(
                                                        RichText::new(summary).size(12.5).color(
                                                            if mod_ok {
                                                                TEXT_MUTED
                                                            } else {
                                                                SAND_BRIGHT
                                                            },
                                                        ),
                                                    );
                                                });
                                            }
                                        });

                                        ui.with_layout(
                                            Layout::right_to_left(Align::Center),
                                            |ui| {
                                                if ui
                                                    .add_enabled(
                                                        !self.busy,
                                                        egui::Button::new(
                                                            RichText::new(t.btn_restore_save)
                                                                .size(13.0)
                                                                .strong()
                                                                .color(SAND_BRIGHT),
                                                        )
                                                        .min_size(Vec2::new(104.0, 34.0)),
                                                    )
                                                    .clicked()
                                                {
                                                    if entry.is_zip {
                                                        pending_restore_zip =
                                                            Some(entry.path.clone());
                                                    } else {
                                                        pending_restore_dir =
                                                            Some(entry.path.clone());
                                                    }
                                                }
                                                if !disabled_ids.is_empty()
                                                    && ui
                                                        .add(
                                                            egui::Button::new(
                                                                RichText::new(t.btn_enable_save_mods).size(13.0),
                                                            )
                                                            .min_size(Vec2::new(124.0, 34.0)),
                                                        )
                                                        .clicked()
                                                {
                                                    pending_enable_mods = Some(disabled_ids);
                                                }
                                            },
                                        );
                                    });
                                });
                            ui.add_space(5.0);
                        }
                    });

                if let Some(ids) = pending_enable_mods {
                    self.enable_mods_by_ids(&ids);
                }
                if let Some(zip_path) = pending_restore_zip {
                    self.import_saves_from_zip_path(&zip_path);
                }
                if let Some(dir_path) = pending_restore_dir {
                    self.restore_folder_backup(&dir_path);
                }
            });
    }

    fn ui_android_tab(&mut self, ui: &mut egui::Ui) {
        let t = ui_text(self.cfg.language);
        ui.add_space(14.0);
        egui::Frame::new()
            .fill(BG_PANEL_GLASS)
            .stroke(Stroke::new(1.0, BORDER_STEEL))
            .corner_radius(CornerRadius::same(5))
            .inner_margin(egui::Margin::same(20))
            .show(ui, |ui| {
                ui.set_width((ui.available_width() - 28.0).max(520.0));
                ui.horizontal(|ui| {
                    draw_inline_icon(ui, 20.0, UiIcon::Phone, SAND_BRIGHT);
                    ui.add_space(8.0);
                    ui.label(
                        RichText::new(t.android_header)
                            .size(16.0)
                            .strong()
                            .color(SAND_BRIGHT),
                    );
                });
                ui.add_space(6.0);
                ui.separator();
                ui.add_space(10.0);

                egui::Frame::new()
                    .fill(Color32::from_rgb(17, 19, 24))
                    .stroke(Stroke::new(1.0, BORDER_STEEL))
                    .corner_radius(CornerRadius::same(2))
                    .inner_margin(egui::Margin::symmetric(12, 8))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(t.android_patches_title)
                                    .size(10.5)
                                    .strong()
                                    .color(SAND_BASE),
                            );
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if ui.button(RichText::new(t.btn_edit_patches).size(10.5)).clicked()
                                {
                                    self.active_tab = NavTab::Patches;
                                }
                            });
                        });
                        ui.add_space(4.0);
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing = Vec2::new(6.0, 4.0);
                            if self.cfg.premium {
                                icon_chip(ui, UiIcon::Crown, "Premium + Extra", SAND_BRIGHT);
                            }
                            if self.cfg.enable_caps {
                                icon_chip(
                                    ui,
                                    UiIcon::Coins,
                                    &format!("Caps {}", self.cfg.caps_value),
                                    SAND_BRIGHT,
                                );
                            }
                            if self.cfg.shop_bypass {
                                icon_chip(ui, UiIcon::ShieldCheck, "Shop Bypass", OLIVE_READY);
                            }
                            if self.cfg.android_no_gpgs {
                                icon_chip(ui, UiIcon::ShieldCheck, "No-GPGS", OLIVE_READY);
                            }
                            if self.cfg.android_modloader {
                                icon_chip(ui, UiIcon::Pkg, "ModLoader v4.0", OLIVE_READY);
                            }
                            if self.cfg.grant_belaz {
                                icon_chip(ui, UiIcon::Wrench, "BelAZ", TEXT_BONE);
                            }
                            if self.cfg.unbreakable_belaz {
                                icon_chip(ui, UiIcon::Wrench, "No-Wear BelAZ", TEXT_BONE);
                            }
                        });
                    });
                ui.add_space(10.0);

                ui.horizontal(|ui| {
                    meta_kv(
                        ui,
                        t.android_src_ver,
                        self.source_version.as_deref().unwrap_or("Not selected"),
                        TEXT_BONE,
                    );
                    ui.add_space(20.0);
                    let ks_exists = Path::new(self.cfg.android_keystore.trim()).is_file();
                    meta_kv(
                        ui,
                        t.android_keystore_label,
                        if ks_exists {
                            t.android_keystore_ok
                        } else {
                            t.android_keystore_new
                        },
                        if ks_exists { OLIVE_READY } else { SAND_BRIGHT },
                    );
                    ui.add_space(20.0);
                    meta_kv(
                        ui,
                        "LUAC 5.1:",
                        if self.luac_detected.is_some() {
                            t.android_luac_ready
                        } else {
                            t.android_luac_missing
                        },
                        if self.luac_detected.is_some() {
                            OLIVE_READY
                        } else {
                            RUST_WARN
                        },
                    );
                });

                ui.add_space(12.0);
                if settings_path_row(
                    ui,
                    t.android_out_apk,
                    &mut self.cfg.android_out_apk,
                    None,
                ) {
                    if let Some(p) = rfd::FileDialog::new()
                        .add_filter("Android APK", &["apk"])
                        .save_file()
                    {
                        self.cfg.android_out_apk = p.display().to_string();
                        self.save_config();
                    }
                }
                ui.add_space(8.0);

                if settings_path_row(
                    ui,
                    t.android_ks_path,
                    &mut self.cfg.android_keystore,
                    None,
                ) {
                    if let Some(p) = rfd::FileDialog::new()
                        .add_filter("PKCS#12 Keystore", &["p12", "pfx"])
                        .pick_file()
                    {
                        self.cfg.android_keystore = p.display().to_string();
                        self.save_config();
                    }
                }

                ui.add_space(10.0);
                if ui.checkbox(&mut self.cfg.android_modloader, t.android_cb_modloader).changed() {
                    self.save_config();
                }
                if ui.checkbox(&mut self.cfg.android_no_gpgs, t.android_cb_no_gpgs).changed() {
                    self.save_config();
                }
                if ui.checkbox(&mut self.cfg.android_bake_mods, t.android_cb_bake_mods).changed() {
                    self.save_config();
                }

                let active_mods: Vec<String> = self
                    .mods
                    .iter()
                    .filter(|m| m.enabled)
                    .map(|m| m.entry_name.clone())
                    .collect();
                ui.add_space(6.0);
                ui.label(
                    RichText::new(if !self.cfg.android_bake_mods {
                        t.android_base_mode_hint.to_string()
                    } else if active_mods.is_empty() {
                        "Enabled mods to bundle: 0 (toggle mods in the MODS tab; live Documents/mods also supported on Android)".to_string()
                    } else {
                        format!(
                            "Enabled mods to bundle ({}): {}",
                            active_mods.len(),
                            active_mods.join(", ")
                        )
                    })
                    .size(11.5)
                    .color(if self.cfg.android_no_gpgs { TEXT_MUTED } else { RUST_WARN }),
                );

                ui.add_space(16.0);
                ui.horizontal(|ui| {
                    let can_build = !self.busy
                        && Path::new(self.cfg.source_path.trim()).is_file()
                        && (!self.cfg.android_modloader || self.luac_detected.is_some());
                    if ui
                        .add_enabled(
                            can_build,
                            egui::Button::new(
                                RichText::new(t.btn_build_android_apk)
                                    .size(14.0)
                                    .strong()
                                    .color(SAND_BRIGHT),
                            )
                            .fill(Color32::from_rgb(56, 44, 24))
                            .stroke(Stroke::new(1.0, SAND_HOVER))
                            .min_size(Vec2::new(210.0, 40.0)),
                        )
                        .clicked()
                    {
                        self.start_android_build_worker();
                    }
                    ui.add_space(12.0);
                    if ui
                        .add(
                            egui::Button::new(RichText::new(t.btn_open_apk_dir).size(13.5))
                                .min_size(Vec2::new(150.0, 40.0)),
                        )
                        .clicked()
                    {
                        let parent = PathBuf::from(&self.cfg.android_out_apk)
                            .parent()
                            .map(|p| p.to_path_buf())
                            .unwrap_or_else(|| self.base_dir.clone());
                        open_folder(&parent);
                    }
                });
            });
    }

    fn ui_settings_tab(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let t = ui_text(self.cfg.language);
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.add_space(14.0);
                egui::Frame::new()
                    .fill(BG_PANEL_GLASS)
                    .stroke(Stroke::new(1.0, BORDER_STEEL))
                    .corner_radius(CornerRadius::same(5))
                    .inner_margin(egui::Margin::same(20))
                    .show(ui, |ui| {
                        ui.set_width((ui.available_width() - 28.0).max(520.0));
                        ui.horizontal(|ui| {
                            draw_inline_icon(ui, 20.0, UiIcon::Gear, SAND_BRIGHT);
                            ui.add_space(8.0);
                            ui.label(
                                RichText::new(t.settings_header)
                                    .size(16.0)
                                    .strong()
                                    .color(SAND_BRIGHT),
                            );
                        });
                        ui.add_space(6.0);
                        ui.separator();
                        ui.add_space(10.0);

                        if settings_path_row(
                            ui,
                            t.settings_src_pkg,
                            &mut self.cfg.source_path,
                            None,
                        ) {
                            if let Some(p) = rfd::FileDialog::new()
                                .add_filter("Android Package", &["xapk", "apk"])
                                .pick_file()
                            {
                                self.cfg.source_path = p.display().to_string();
                                self.save_config();
                                self.refresh_state(ctx);
                            }
                        }
                        ui.add_space(4.0);
                        ui.horizontal_wrapped(|ui| {
                            ui.add_space(193.0);
                            if ui.small_button("Uptodown (.xapk)").clicked() {
                                open_url_in_browser("https://day-r.en.uptodown.com/android");
                            }
                            if ui.small_button("APKPure (.xapk)").clicked() {
                                open_url_in_browser(
                                    "https://apkpure.com/day-r-survival-last-survivor/com.gm_shaber.dayr",
                                );
                            }
                            if ui.small_button("Google Play (US/Global)").clicked() {
                                open_url_in_browser(
                                    "https://play.google.com/store/apps/details?id=com.gm_shaber.dayr&gl=US",
                                );
                            }
                        });
                        ui.add_space(8.0);

                        if settings_path_row(
                            ui,
                            t.settings_runtime_dir,
                            &mut self.cfg.runtime_dir,
                            None,
                        ) {
                            if let Some(p) = rfd::FileDialog::new().pick_folder() {
                                self.cfg.runtime_dir = p.display().to_string();
                                self.textures_loaded = false;
                                self.save_config();
                                self.refresh_state(ctx);
                            }
                        }
                        ui.add_space(8.0);

                        if settings_path_row(
                            ui,
                            t.settings_solar2d_dir,
                            &mut self.cfg.solar2d_dir,
                            None,
                        ) {
                            if let Some(p) = rfd::FileDialog::new().pick_folder() {
                                self.cfg.solar2d_dir = p.display().to_string();
                                self.save_config();
                                self.refresh_state(ctx);
                            }
                        }
                        ui.add_space(8.0);

                        if settings_path_row(
                            ui,
                            t.settings_solar2d_override,
                            &mut self.cfg.solar2d_override,
                            Some("Blank = prefer standalone game executable (auto-fallback to Solar2D)"),
                        ) {
                            if let Some(p) = rfd::FileDialog::new().pick_file() {
                                self.cfg.solar2d_override = p.display().to_string();
                                self.save_config();
                                self.refresh_state(ctx);
                            }
                        }

                        ui.add_space(10.0);
                        if ui
                            .checkbox(&mut self.cfg.no_console, t.settings_no_console)
                            .changed()
                        {
                            self.save_config();
                        }

                        ui.add_space(10.0);
                        let high_ram_lbl = match self.cfg.language {
                            Lang::Vi => "Tăng tốc RAM 4 GB+ (Pin texture trên VRAM + Nạp CAR trên RAM + Giảm giật GC)",
                            Lang::En => "4 GB+ RAM Performance Boost (VRAM Texture Pinning + Resident CAR + Fast GC)",
                        };
                        if ui
                            .checkbox(
                                &mut self.cfg.high_ram_mode,
                                RichText::new(high_ram_lbl).size(12.0).color(TEXT_BONE),
                            )
                            .changed()
                        {
                            self.save_config();
                            let mods_dir = PathBuf::from(self.cfg.runtime_dir.trim())
                                .join("Resources")
                                .join("mods");
                            let _ = write_mod_index_with_opts(&mods_dir, Some(self.cfg.high_ram_mode));
                        }

                        ui.add_space(10.0);
                        ui.horizontal(|ui| {
                            if ui.button(t.btn_save_rescan).clicked() {
                                self.textures_loaded = false;
                                self.save_config();
                                self.refresh_state(ctx);
                                self.log("Configuration saved and paths rescanned.");
                            }
                            ui.add_space(8.0);
                            if ui.button(t.dock_open_game_dir).clicked() {
                                open_folder(&PathBuf::from(&self.cfg.runtime_dir));
                            }
                            ui.add_space(8.0);
                            if ui
                                .add_enabled(!self.busy, egui::Button::new(t.btn_download_solar2d))
                                .clicked()
                            {
                                self.start_solar2d_install_worker();
                            }
                        });
                    });

                ui.add_space(12.0);
                egui::Frame::new()
                    .fill(BG_PANEL_GLASS)
                    .stroke(Stroke::new(1.0, BORDER_STEEL))
                    .corner_radius(CornerRadius::same(5))
                    .inner_margin(egui::Margin::same(20))
                    .show(ui, |ui| {
                        ui.set_width((ui.available_width() - 28.0).max(520.0));
                        ui.label(
                            RichText::new(t.app_update_section_title)
                                .size(15.0)
                                .strong()
                                .color(SAND_BRIGHT),
                        );
                        ui.add_space(6.0);
                        ui.separator();
                        ui.add_space(8.0);

                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(format!("Geiger Launcher v{APP_VERSION}"))
                                    .size(12.0)
                                    .strong()
                                    .color(TEXT_BONE),
                            );
                            ui.add_space(12.0);
                            let lic_resp = ui
                                .add(
                                    egui::Label::new(
                                        RichText::new(t.app_update_license_label)
                                            .size(11.5)
                                            .color(TEXT_MUTED),
                                    )
                                    .sense(Sense::click()),
                                );
                            if lic_resp.hovered() {
                                ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                            }
                            if lic_resp.clicked() {
                                open_url_in_browser(
                                    "https://github.com/vinhelysia/geiger-mod-loader/blob/main/LICENSE",
                                );
                            }
                        });
                        ui.add_space(6.0);
                        ui.label(
                            RichText::new(t.free_anti_scam_notice)
                                .size(11.0)
                                .color(SAND_BRIGHT),
                        );
                        ui.add_space(6.0);

                        match self.app_update.clone() {
                            Some(AppUpdateCheck::UpdateAvailable { current, release }) => {
                                ui.label(
                                    RichText::new(format!(
                                        "{}: v{current} -> v{} ({})",
                                        t.app_update_banner_title, release.version, release.name
                                    ))
                                    .size(11.5)
                                    .color(SAND_BRIGHT),
                                );
                                if !release.notes.is_empty() {
                                    let preview: String = release
                                        .notes
                                        .lines()
                                        .take(4)
                                        .collect::<Vec<_>>()
                                        .join("\n");
                                    ui.add_space(4.0);
                                    ui.label(
                                        RichText::new(preview).size(11.0).color(TEXT_MUTED),
                                    );
                                }
                                ui.add_space(8.0);
                                ui.horizontal(|ui| {
                                    if cfg!(target_os = "windows")
                                        && release.download_url.is_some()
                                        && ui
                                            .add_enabled(
                                                !self.busy,
                                                egui::Button::new(
                                                    RichText::new(t.app_update_download_btn)
                                                        .color(SAND_BRIGHT),
                                                ),
                                            )
                                            .clicked()
                                    {
                                        self.start_app_self_update_worker(release.clone());
                                    }
                                    if ui.button(t.app_update_open_releases).clicked() {
                                        open_url_in_browser(&release.html_url);
                                    }
                                });
                            }
                            Some(AppUpdateCheck::UpToDate { current, latest }) => {
                                ui.label(
                                    RichText::new(format!(
                                        "{} (v{current}, GitHub v{latest})",
                                        t.app_update_up_to_date
                                    ))
                                    .size(11.5)
                                    .color(OLIVE_READY),
                                );
                            }
                            Some(AppUpdateCheck::Unavailable(reason)) => {
                                ui.label(
                                    RichText::new(reason).size(11.5).color(TEXT_MUTED),
                                );
                            }
                            None => {
                                ui.label(
                                    RichText::new(if self.checking_app_update {
                                        t.btn_checking_launcher_update
                                    } else {
                                        GITHUB_RELEASES_URL
                                    })
                                    .size(11.5)
                                    .color(TEXT_MUTED),
                                );
                            }
                        }

                        ui.add_space(10.0);
                        ui.horizontal(|ui| {
                            if self.checking_app_update {
                                draw_loading_spinner(ui, 15.0, SAND_BRIGHT);
                            }
                            let check_label = if self.checking_app_update {
                                t.btn_checking_launcher_update
                            } else {
                                t.btn_check_launcher_update
                            };
                            if ui
                                .add_enabled(
                                    !self.checking_app_update && !self.busy,
                                    egui::Button::new(RichText::new(check_label).size(13.5))
                                        .min_size(Vec2::new(172.0, 36.0)),
                                )
                                .clicked()
                            {
                                self.start_app_update_check(true);
                            }
                            ui.add_space(8.0);
                            if ui
                                .add(
                                    egui::Button::new(RichText::new(t.app_update_open_releases).size(13.5))
                                        .min_size(Vec2::new(146.0, 36.0)),
                                )
                                .clicked()
                            {
                                open_url_in_browser(GITHUB_RELEASES_URL);
                            }
                        });
                    });
            });
    }
}

impl eframe::App for LauncherApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll_running_child(ctx);

        // Handle drag-and-drop .xapk / .apk packages cleanly
        let dropped = ctx.input(|i| i.raw.dropped_files.clone());
        if let Some(path) = dropped.into_iter().filter_map(|df| df.path).find(|p| {
            let ext = p
                .extension()
                .and_then(|s| s.to_str())
                .unwrap_or("")
                .to_ascii_lowercase();
            ext == "xapk" || ext == "apk"
        }) {
            self.cfg.source_path = path.display().to_string();
            self.save_config();
            self.refresh_state(ctx);
            self.log(format!("Selected package via drag-and-drop: {}", path.display()));
        }

        if let Some(rx) = &self.update_rx {
            if let Ok(summary) = rx.try_recv() {
                self.checking_updates = false;
                self.update_rx = None;
                self.log(summary.summary_line.clone());
                self.update_status = Some(summary);
            } else {
                ctx.request_repaint();
            }
        }

        if let Some(rx) = &self.app_update_rx {
            if let Ok((manual, res)) = rx.try_recv() {
                self.checking_app_update = false;
                self.app_update_rx = None;
                match &res {
                    AppUpdateCheck::UpdateAvailable { current, release } => {
                        self.app_update_dismissed = false;
                        self.log(format!(
                            "Launcher update available: v{current} -> v{}",
                            release.version
                        ));
                    }
                    AppUpdateCheck::UpToDate { current, latest } => {
                        if manual {
                            self.log(format!(
                                "Launcher is up to date (v{current}, GitHub v{latest})."
                            ));
                        }
                    }
                    AppUpdateCheck::Unavailable(reason) => {
                        if manual {
                            self.log(format!("Launcher update check: {reason}"));
                        }
                    }
                }
                self.app_update = Some(res);
            } else {
                ctx.request_repaint();
            }
        }

        if let Some(rx) = &self.remote_mods_rx {
            if let Ok(res) = rx.try_recv() {
                self.remote_mods_loading = false;
                self.remote_mods_rx = None;
                match res {
                    Ok(cat) => {
                        let prev_selected_id = self
                            .selected_remote_mod_idx
                            .and_then(|i| self.remote_mods.get(i))
                            .map(|m| m.id.clone());
                        self.remote_mods_status = Some(cat.source_note.clone());
                        self.remote_mods_error = None;
                        self.remote_mods = cat.mods;
                        self.selected_remote_mod_idx = if self.remote_mods.is_empty() {
                            None
                        } else if let Some(pid) = prev_selected_id {
                            self.remote_mods
                                .iter()
                                .position(|m| m.id == pid)
                                .or(Some(0))
                        } else {
                            Some(0)
                        };
                        self.log(format!(
                            "GitHub mod catalog loaded ({} mod(s)).",
                            self.remote_mods.len()
                        ));
                    }
                    Err(err) => {
                        self.remote_mods_error = Some(err.clone());
                        self.log(format!("GitHub mod catalog fetch failed: {err}"));
                    }
                }
            } else {
                ctx.request_repaint();
            }
        }

        let mut got_thumb = false;
        while let Ok((cache_key, decoded_opt)) = self.remote_thumb_rx.try_recv() {
            self.remote_thumbs_in_flight.remove(&cache_key);
            let tex = decoded_opt
                .as_ref()
                .map(|dec| texture_from_decoded_thumb(ctx, &cache_key, dec));
            self.mod_thumbs.insert(cache_key, tex);
            got_thumb = true;
        }
        if got_thumb {
            ctx.request_repaint();
        }

        if let Some(rx) = &self.worker_rx {
            let mut finished_msg: Option<Result<String, String>> = None;
            while let Ok(ev) = rx.try_recv() {
                match ev {
                    WorkerEvent::Progress(p, msg) => {
                        self.progress = p;
                        self.status_line = msg;
                    }
                    WorkerEvent::Done(res) => {
                        finished_msg = Some(res);
                    }
                }
            }
            if let Some(res) = finished_msg {
                self.worker_rx = None;
                self.busy = false;
                self.textures_loaded = false;
                let auto_launch = std::mem::take(&mut self.auto_launch_after_worker);
                let close_after = std::mem::take(&mut self.close_after_worker);
                match res {
                    Ok(ok_msg) => {
                        self.progress = 1.0;
                        self.log(ok_msg);
                        self.refresh_state(ctx);
                        if close_after {
                            ctx.send_viewport_cmd(ViewportCommand::Close);
                        } else if auto_launch {
                            self.launch_game();
                        }
                    }
                    Err(err_msg) => {
                        self.progress = 0.0;
                        self.show_logs = true;
                        self.log(format!("ERROR: {err_msg}"));
                        self.refresh_state(ctx);
                    }
                }
            } else {
                ctx.request_repaint();
            }
        }

        handle_frameless_resize(ctx);
        self.draw_backdrop(ctx);
        self.draw_top_bar(ctx);
        self.draw_bottom_dock(ctx);

        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(Color32::TRANSPARENT)
                    .inner_margin(egui::Margin::symmetric(18, 12)),
            )
            .show(ctx, |ui| match self.active_tab {
                NavTab::Game => self.ui_game_tab(ui, ctx),
                NavTab::Mods => self.ui_mods_tab(ui, ctx),
                NavTab::Saves => self.ui_saves_tab(ui),
                NavTab::Patches => self.ui_patches_tab(ui),
                NavTab::Android => self.ui_android_tab(ui),
                NavTab::Settings => self.ui_settings_tab(ui, ctx),
            });
    }
}

#[derive(Clone, Copy)]
enum UiIcon {
    Play,
    Pkg,
    Folder,
    Sliders,
    Phone,
    Gear,
    ShieldCheck,
    Crown,
    Coins,
    Wrench,
    Refresh,
    Download,
    Terminal,
    Globe,
}

fn paint_icon(painter: &egui::Painter, rect: Rect, icon: UiIcon, color: Color32) {
    let s = rect.width().min(rect.height());
    let u = s / 16.0;
    let ox = rect.left() + (rect.width() - s) * 0.5;
    let oy = rect.top() + (rect.height() - s) * 0.5;
    let p = |x: f32, y: f32| Pos2::new(ox + x * u, oy + y * u);
    let sw = (1.5 * u).clamp(1.2, 2.2);
    let st = Stroke::new(sw, color);

    match icon {
        UiIcon::Play => {
            painter.add(egui::Shape::convex_polygon(
                vec![p(4.0, 2.5), p(13.5, 8.0), p(4.0, 13.5)],
                color,
                Stroke::NONE,
            ));
        }
        UiIcon::Pkg => {
            let pts = [
                p(8.0, 1.8),
                p(13.8, 5.0),
                p(13.8, 11.0),
                p(8.0, 14.2),
                p(2.2, 11.0),
                p(2.2, 5.0),
            ];
            for i in 0..pts.len() {
                painter.line_segment([pts[i], pts[(i + 1) % pts.len()]], st);
            }
            painter.line_segment([p(2.2, 5.0), p(8.0, 8.2)], st);
            painter.line_segment([p(13.8, 5.0), p(8.0, 8.2)], st);
            painter.line_segment([p(8.0, 8.2), p(8.0, 14.2)], st);
        }
        UiIcon::Folder => {
            let pts = [
                p(1.8, 3.5),
                p(6.4, 3.5),
                p(7.8, 5.2),
                p(14.2, 5.2),
                p(14.2, 13.0),
                p(1.8, 13.0),
            ];
            for i in 0..pts.len() {
                painter.line_segment([pts[i], pts[(i + 1) % pts.len()]], st);
            }
        }
        UiIcon::Sliders => {
            painter.line_segment([p(2.0, 4.0), p(14.0, 4.0)], st);
            painter.line_segment([p(2.0, 8.0), p(14.0, 8.0)], st);
            painter.line_segment([p(2.0, 12.0), p(14.0, 12.0)], st);
            painter.circle_filled(p(5.2, 4.0), 1.6 * u, color);
            painter.circle_filled(p(10.8, 8.0), 1.6 * u, color);
            painter.circle_filled(p(6.8, 12.0), 1.6 * u, color);
        }
        UiIcon::Phone => {
            painter.rect_stroke(
                Rect::from_min_max(p(4.0, 1.8), p(12.0, 14.2)),
                CornerRadius::same(2),
                st,
                egui::StrokeKind::Inside,
            );
            painter.circle_filled(p(8.0, 12.3), 0.95 * u, color);
        }
        UiIcon::Gear => {
            painter.circle_stroke(p(8.0, 8.0), 3.2 * u, st);
            painter.circle_filled(p(8.0, 8.0), 1.1 * u, color);
            for (x1, y1, x2, y2) in [
                (8.0, 1.8, 8.0, 3.8),
                (8.0, 12.2, 8.0, 14.2),
                (1.8, 8.0, 3.8, 8.0),
                (12.2, 8.0, 14.2, 8.0),
                (3.6, 3.6, 5.0, 5.0),
                (11.0, 11.0, 12.4, 12.4),
                (12.4, 3.6, 11.0, 5.0),
                (5.0, 11.0, 3.6, 12.4),
            ] {
                painter.line_segment([p(x1, y1), p(x2, y2)], st);
            }
        }
        UiIcon::ShieldCheck => {
            let pts = [
                p(8.0, 1.8),
                p(13.5, 4.0),
                p(13.0, 9.2),
                p(8.0, 14.2),
                p(3.0, 9.2),
                p(2.5, 4.0),
            ];
            for i in 0..pts.len() {
                painter.line_segment([pts[i], pts[(i + 1) % pts.len()]], st);
            }
            painter.line_segment([p(5.5, 8.0), p(7.4, 10.0)], st);
            painter.line_segment([p(7.4, 10.0), p(10.8, 6.2)], st);
        }
        UiIcon::Crown => {
            let pts = [
                p(2.0, 12.5),
                p(2.6, 4.8),
                p(5.8, 8.2),
                p(8.0, 3.2),
                p(10.2, 8.2),
                p(13.4, 4.8),
                p(14.0, 12.5),
            ];
            for i in 0..pts.len() {
                painter.line_segment([pts[i], pts[(i + 1) % pts.len()]], st);
            }
        }
        UiIcon::Coins => {
            painter.circle_stroke(p(6.8, 9.0), 4.2 * u, st);
            painter.line_segment([p(6.8, 6.6), p(6.8, 11.4)], st);
            painter.circle_stroke(p(10.4, 5.6), 3.0 * u, st);
        }
        UiIcon::Wrench => {
            painter.line_segment([p(3.0, 13.0), p(10.2, 5.8)], st);
            painter.circle_stroke(p(11.6, 4.4), 2.5 * u, st);
            painter.line_segment([p(11.6, 4.4), p(13.5, 2.5)], Stroke::new(sw, BG_PANEL_GLASS));
        }
        UiIcon::Refresh => {
            let r = 4.8 * u;
            let c = p(8.0, 8.0);
            let mut prev = Pos2::new(c.x + r, c.y);
            for deg in (30..=300).step_by(30) {
                let rad = (deg as f32).to_radians();
                let next = Pos2::new(c.x + r * rad.cos(), c.y + r * rad.sin());
                painter.line_segment([prev, next], st);
                prev = next;
            }
            painter.line_segment([p(10.2, 4.8), p(13.4, 4.8)], st);
            painter.line_segment([p(13.4, 4.8), p(13.4, 1.8)], st);
        }
        UiIcon::Download => {
            painter.line_segment([p(8.0, 2.2), p(8.0, 10.2)], st);
            painter.line_segment([p(4.8, 7.2), p(8.0, 10.4)], st);
            painter.line_segment([p(11.2, 7.2), p(8.0, 10.4)], st);
            painter.line_segment([p(2.5, 13.2), p(13.5, 13.2)], st);
        }
        UiIcon::Terminal => {
            painter.rect_stroke(
                Rect::from_min_max(p(1.8, 2.6), p(14.2, 13.4)),
                CornerRadius::same(2),
                st,
                egui::StrokeKind::Inside,
            );
            painter.line_segment([p(4.4, 6.0), p(6.8, 8.0)], st);
            painter.line_segment([p(6.8, 8.0), p(4.4, 10.0)], st);
            painter.line_segment([p(8.2, 10.0), p(11.4, 10.0)], st);
        }
        UiIcon::Globe => {
            painter.circle_stroke(p(8.0, 8.0), 5.8 * u, st);
            painter.line_segment([p(2.3, 8.0), p(13.7, 8.0)], st);
            painter.line_segment([p(8.0, 2.2), p(8.0, 13.8)], st);
            painter.line_segment([p(4.4, 4.4), p(11.6, 4.4)], st);
            painter.line_segment([p(4.4, 11.6), p(11.6, 11.6)], st);
        }
    }
}

fn draw_inline_icon(ui: &mut egui::Ui, size: f32, icon: UiIcon, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    paint_icon(ui.painter(), rect, icon, color);
}

fn icon_chip(ui: &mut egui::Ui, icon: UiIcon, label: &str, color: Color32) {
    egui::Frame::new()
        .fill(Color32::from_rgb(20, 23, 28))
        .stroke(Stroke::new(1.0, BORDER_STEEL))
        .corner_radius(CornerRadius::same(4))
        .inner_margin(egui::Margin::symmetric(9, 5))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                draw_inline_icon(ui, 14.0, icon, color);
                ui.label(RichText::new(label).size(12.0).color(color));
            });
        });
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TopBarTier {
    Full,
    CompactBrand,
    CompactTabs,
}

fn select_topbar_tier(avail_w: f32, has_update_btn: bool) -> TopBarTier {
    let full_min = if has_update_btn { 1440.0 } else { 1340.0 };
    let brand_min = if has_update_btn { 1180.0 } else { 1080.0 };
    if avail_w >= full_min {
        TopBarTier::Full
    } else if avail_w >= brand_min {
        TopBarTier::CompactBrand
    } else {
        TopBarTier::CompactTabs
    }
}

fn nav_tab_button(
    ui: &mut egui::Ui,
    bar_bottom_y: f32,
    icon: UiIcon,
    label: &str,
    selected: bool,
    compact: bool,
) -> bool {
    let font_sz = if compact { 12.5 } else { 13.5 };
    let icon_sz = if compact { 14.0 } else { 16.0 };
    let pad_w = if compact { 28.0 } else { 38.0 };
    let galley = ui.painter().layout_no_wrap(
        label.to_string(),
        egui::FontId::proportional(font_sz),
        TEXT_BONE,
    );
    let w = (galley.size().x + pad_w).max(if compact { 68.0 } else { 84.0 });
    let resp = ui.allocate_response(Vec2::new(w, 48.0), Sense::click());
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let color = if selected {
        TEXT_BONE
    } else if resp.hovered() {
        SAND_BRIGHT
    } else {
        TEXT_MUTED
    };

    if resp.hovered() && !selected {
        ui.painter()
            .rect_filled(resp.rect.shrink2(Vec2::new(2.0, 6.0)), 4.0, Color32::from_rgb(24, 28, 34));
    }

    let left_pad = if compact { 8.0 } else { 10.0 };
    let icon_rect = Rect::from_min_size(
        Pos2::new(resp.rect.left() + left_pad, resp.rect.center().y - icon_sz * 0.5),
        Vec2::splat(icon_sz),
    );
    paint_icon(ui.painter(), icon_rect, icon, if selected { SAND_BRIGHT } else { color });
    ui.painter().text(
        Pos2::new(icon_rect.right() + 6.0, resp.rect.center().y),
        egui::Align2::LEFT_CENTER,
        label,
        egui::FontId::proportional(font_sz),
        color,
    );

    if selected {
        let y = bar_bottom_y - 1.5;
        ui.painter().line_segment(
            [
                Pos2::new(resp.rect.left() + 6.0, y),
                Pos2::new(resp.rect.right() - 6.0, y),
            ],
            Stroke::new(2.5, SAND_HOVER),
        );
    }
    resp.clicked()
}

fn top_icon_toggle_button(
    ui: &mut egui::Ui,
    icon: UiIcon,
    label: &str,
    tooltip: &str,
    active: bool,
) -> egui::Response {
    let icon_only = label.is_empty();
    let btn_w = if icon_only { 36.0 } else { 72.0 };
    let resp = ui.allocate_response(Vec2::new(btn_w, 30.0), Sense::click());
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let bg = if active {
        Color32::from_rgb(36, 40, 48)
    } else if resp.hovered() {
        Color32::from_rgb(28, 31, 37)
    } else {
        Color32::from_rgb(20, 22, 27)
    };
    let border = if active || resp.hovered() {
        SAND_BASE
    } else {
        BORDER_STEEL
    };
    let fg = if active || resp.hovered() {
        SAND_BRIGHT
    } else {
        TEXT_MUTED
    };
    ui.painter().rect(
        resp.rect,
        CornerRadius::same(4),
        bg,
        Stroke::new(1.0, border),
        egui::StrokeKind::Inside,
    );
    if icon_only {
        let icon_rect = Rect::from_center_size(resp.rect.center(), Vec2::splat(15.0));
        paint_icon(ui.painter(), icon_rect, icon, fg);
    } else {
        let icon_rect = Rect::from_min_size(
            Pos2::new(resp.rect.left() + 8.0, resp.rect.center().y - 7.0),
            Vec2::splat(14.0),
        );
        paint_icon(ui.painter(), icon_rect, icon, fg);
        ui.painter().text(
            Pos2::new(icon_rect.right() + 5.0, resp.rect.center().y),
            egui::Align2::LEFT_CENTER,
            label,
            egui::FontId::proportional(12.0),
            fg,
        );
    }
    resp.on_hover_text(tooltip)
}

fn icon_outline_button(
    ui: &mut egui::Ui,
    size: Vec2,
    icon: UiIcon,
    label: &str,
    enabled: bool,
) -> egui::Response {
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let resp = ui.allocate_response(size, sense);
    if enabled && resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let (bg, border, fg) = if !enabled {
        (
            Color32::from_rgb(20, 22, 26),
            BORDER_SUBTLE,
            TEXT_DIM,
        )
    } else if resp.hovered() {
        (
            Color32::from_rgb(32, 36, 44),
            SAND_BASE,
            SAND_BRIGHT,
        )
    } else {
        (
            Color32::from_rgb(22, 25, 30),
            BORDER_STEEL,
            TEXT_BONE,
        )
    };
    ui.painter().rect(
        resp.rect,
        CornerRadius::same(4),
        bg,
        Stroke::new(1.0, border),
        egui::StrokeKind::Inside,
    );
    let icon_rect = Rect::from_min_size(
        Pos2::new(resp.rect.left() + 12.0, resp.rect.center().y - 7.5),
        Vec2::splat(15.0),
    );
    paint_icon(ui.painter(), icon_rect, icon, fg);
    ui.painter().text(
        Pos2::new(icon_rect.right() + 8.0, resp.rect.center().y),
        egui::Align2::LEFT_CENTER,
        label,
        egui::FontId::proportional(13.0),
        fg,
    );
    resp
}

fn dashboard_stat_tile(
    ui: &mut egui::Ui,
    width: f32,
    icon: UiIcon,
    label: &str,
    value: &str,
    val_color: Color32,
) -> egui::Response {
    let resp = ui.allocate_response(Vec2::new(width, 62.0), Sense::click());
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let (bg, border) = if resp.hovered() {
        (Color32::from_rgb(28, 32, 39), SAND_BASE)
    } else {
        (Color32::from_rgb(18, 21, 26), BORDER_STEEL)
    };
    ui.painter().rect(
        resp.rect,
        CornerRadius::same(4),
        bg,
        Stroke::new(1.0, border),
        egui::StrokeKind::Inside,
    );
    let icon_rect = Rect::from_min_size(
        Pos2::new(resp.rect.left() + 12.0, resp.rect.top() + 11.0),
        Vec2::splat(15.0),
    );
    paint_icon(ui.painter(), icon_rect, icon, val_color);
    ui.painter().text(
        Pos2::new(icon_rect.right() + 7.0, resp.rect.top() + 18.5),
        egui::Align2::LEFT_CENTER,
        label,
        egui::FontId::proportional(11.0),
        TEXT_MUTED,
    );
    ui.painter().text(
        Pos2::new(resp.rect.left() + 12.0, resp.rect.top() + 43.0),
        egui::Align2::LEFT_CENTER,
        value,
        egui::FontId::proportional(14.5),
        val_color,
    );
    resp
}

fn option_card_row(
    ui: &mut egui::Ui,
    icon: UiIcon,
    icon_color: Color32,
    title: &str,
    subtitle: &str,
    checked: &mut bool,
    extra_text: Option<&mut String>,
) -> bool {
    let mut dirty = false;
    let fill = if *checked {
        Color32::from_rgb(24, 27, 32)
    } else {
        Color32::from_rgb(17, 19, 24)
    };
    let stroke = if *checked {
        Color32::from_rgb(76, 70, 56)
    } else {
        BORDER_SUBTLE
    };
    egui::Frame::new()
        .fill(fill)
        .stroke(Stroke::new(1.0, stroke))
        .corner_radius(CornerRadius::same(4))
        .inner_margin(egui::Margin::symmetric(14, 11))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                draw_inline_icon(ui, 18.0, icon, icon_color);
                ui.add_space(8.0);
                ui.vertical(|ui| {
                    ui.set_width((ui.available_width() - 190.0).max(240.0));
                    dirty |= ui
                        .checkbox(checked, RichText::new(title).size(14.5).strong().color(TEXT_BONE))
                        .changed();
                    ui.label(RichText::new(subtitle).size(12.5).color(TEXT_MUTED));
                });
                if let Some(txt) = extra_text {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        dirty |= ui
                            .add_enabled(
                                *checked,
                                egui::TextEdit::singleline(txt)
                                    .font(egui::FontId::proportional(13.5))
                                    .desired_width(156.0),
                            )
                            .changed();
                    });
                }
            });
        });
    dirty
}

fn meta_kv(ui: &mut egui::Ui, key: &str, val: &str, val_color: Color32) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        ui.label(RichText::new(key).size(13.0).color(TEXT_DIM));
        ui.label(RichText::new(val).size(13.0).strong().color(val_color));
    });
}

fn load_applied_patch_cfg(rt_dir: &Path) -> Option<PatchConfig> {
    let raw = fs::read(rt_dir.join("launcher_manifest.json")).ok()?;
    let val: serde_json::Value = serde_json::from_slice(&raw).ok()?;
    let pc = val.get("patch_config")?.clone();
    serde_json::from_value(pc).ok()
}

fn patch_configs_match(a: &PatchConfig, b: &PatchConfig) -> bool {
    a.desktop_mode == b.desktop_mode
        && a.caps.map(f64::to_bits) == b.caps.map(f64::to_bits)
        && a.premium == b.premium
        && a.shop_bypass == b.shop_bypass
        && a.grant_belaz == b.grant_belaz
        && a.unbreakable_belaz == b.unbreakable_belaz
        && a.disable_gpgs == b.disable_gpgs
        && a.word_size_bits == b.word_size_bits
        && a.target == b.target
}

fn tactical_play_button(
    ui: &mut egui::Ui,
    label: &str,
    enabled: bool,
    in_game: bool,
    pending_patches: bool,
    busy: bool,
) -> egui::Response {
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let resp = ui.allocate_response(Vec2::new(272.0, 60.0), sense);
    if enabled && resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let rect = resp.rect;

    let (top_c, bot_c, border_c, text_c) = if in_game {
        (
            Color32::from_rgb(44, 58, 42),
            Color32::from_rgb(32, 44, 30),
            OLIVE_READY,
            TEXT_BONE,
        )
    } else if !enabled {
        (
            Color32::from_rgb(40, 43, 48),
            Color32::from_rgb(30, 32, 36),
            BORDER_STEEL,
            if busy { SAND_BRIGHT } else { TEXT_MUTED },
        )
    } else if resp.is_pointer_button_down_on() {
        (SAND_DARK, Color32::from_rgb(98, 84, 60), SAND_HOVER, BG_OBSIDIAN)
    } else if pending_patches {
        if resp.hovered() {
            (
                Color32::from_rgb(232, 184, 102),
                Color32::from_rgb(176, 128, 52),
                SAND_BRIGHT,
                BG_OBSIDIAN,
            )
        } else {
            (
                Color32::from_rgb(214, 164, 84),
                Color32::from_rgb(154, 108, 42),
                Color32::from_rgb(232, 194, 122),
                BG_OBSIDIAN,
            )
        }
    } else if resp.hovered() {
        (SAND_BRIGHT, SAND_BASE, SAND_BRIGHT, BG_OBSIDIAN)
    } else {
        (SAND_HOVER, SAND_DARK, Color32::from_rgb(198, 178, 140), BG_OBSIDIAN)
    };

    add_quad_gradient(&ui.painter(), rect, top_c, top_c, bot_c, bot_c);
    ui.painter().rect_stroke(
        rect,
        CornerRadius::same(4),
        Stroke::new(1.0, border_c),
        egui::StrokeKind::Inside,
    );

    if enabled && !in_game {
        ui.painter().line_segment(
            [
                Pos2::new(rect.left() + 2.0, rect.top() + 1.0),
                Pos2::new(rect.right() - 2.0, rect.top() + 1.0),
            ],
            Stroke::new(1.0, Color32::from_rgba_unmultiplied(255, 244, 214, 110)),
        );
    }

    let font_size = if label.len() > 10 { 18.5 } else { 21.5 };
    if busy {
        ui.ctx().request_repaint();
        let t_sec = ui.ctx().input(|i| i.time);
        let galley = ui.painter().layout_no_wrap(
            label.to_string(),
            egui::FontId::proportional(font_size),
            text_c,
        );
        let total_w = 20.0 + 10.0 + galley.size().x;
        let start_x = rect.center().x - total_w * 0.5;
        let spin_center = Pos2::new(start_x + 10.0, rect.center().y);
        paint_loading_spinner(ui.painter(), spin_center, 8.5, t_sec, SAND_BRIGHT);
        ui.painter().text(
            Pos2::new(start_x + 28.0, rect.center().y),
            egui::Align2::LEFT_CENTER,
            label,
            egui::FontId::proportional(font_size),
            text_c,
        );
    } else if enabled && !in_game {
        let galley = ui.painter().layout_no_wrap(
            label.to_string(),
            egui::FontId::proportional(font_size),
            text_c,
        );
        let total_w = 20.0 + 10.0 + galley.size().x;
        let start_x = rect.center().x - total_w * 0.5;
        let icon_rect = Rect::from_min_size(
            Pos2::new(start_x, rect.center().y - 10.0),
            Vec2::splat(20.0),
        );
        paint_icon(ui.painter(), icon_rect, UiIcon::Play, text_c);
        ui.painter().text(
            Pos2::new(icon_rect.right() + 10.0, rect.center().y),
            egui::Align2::LEFT_CENTER,
            label,
            egui::FontId::proportional(font_size),
            text_c,
        );
    } else {
        ui.painter().text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            label,
            egui::FontId::proportional(font_size),
            text_c,
        );
    }
    resp
}

fn settings_path_row(
    ui: &mut egui::Ui,
    label: &str,
    value: &mut String,
    hint: Option<&str>,
) -> bool {
    let mut browse_clicked = false;
    ui.horizontal(|ui| {
        ui.allocate_ui_with_layout(
            Vec2::new(185.0, 32.0),
            Layout::left_to_right(Align::Center),
            |ui| {
                ui.label(RichText::new(label).size(13.5).color(TEXT_BONE));
            },
        );
        let input_w = (ui.available_width() - 108.0).max(260.0);
        let mut edit = egui::TextEdit::singleline(value).font(egui::FontId::proportional(13.0));
        if let Some(h) = hint {
            edit = edit.hint_text(h);
        }
        ui.add_sized([input_w, 32.0], edit);
        if ui
            .add_sized(
                [96.0, 32.0],
                egui::Button::new(RichText::new("Browse...").size(13.0)),
            )
            .clicked()
        {
            browse_clicked = true;
        }
    });
    browse_clicked
}

fn main() -> eframe::Result<()> {
    let base_dir = default_base_dir();
    let mut viewport = egui::ViewportBuilder::default()
        .with_decorations(false)
        .with_inner_size([1320.0, 800.0])
        .with_min_inner_size([960.0, 620.0]);
    if let Some(icon) = load_window_icon(&base_dir) {
        viewport = viewport.with_icon(Arc::new(icon));
    }
    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };
    eframe::run_native(
        "Geiger Launcher",
        options,
        Box::new(|cc| Ok(Box::new(LauncherApp::new(cc)))),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn geiger_procedural_art_generators_produce_valid_rgba_buffers() {
        let icon = generate_geiger_emblem_rgba(64);
        assert_eq!(icon.len(), 64 * 64 * 4);
        let center_idx = (32 * 64 + 32) * 4;
        assert_eq!(icon[center_idx + 3], 255);
        assert!(icon[center_idx] > 120);

        let hero = generate_geiger_hero_backdrop_rgba(160, 90);
        assert_eq!(hero.len(), 160 * 90 * 4);

        let thumb = generate_geiger_radar_thumb_rgba(116, 68);
        assert_eq!(thumb.len(), 116 * 68 * 4);
    }

    #[test]
    fn aspect_fill_uv_preserves_normalized_bounds() {
        let tex = Vec2::new(1920.0, 1080.0);
        let uv_eq = aspect_fill_uv(Rect::from_min_size(Pos2::ZERO, Vec2::new(1600.0, 900.0)), tex);
        assert!((uv_eq.min.x - 0.0).abs() < 1e-4);
        assert!((uv_eq.max.x - 1.0).abs() < 1e-4);
        assert!((uv_eq.min.y - 0.0).abs() < 1e-4);
        assert!((uv_eq.max.y - 1.0).abs() < 1e-4);

        let uv_wide = aspect_fill_uv(Rect::from_min_size(Pos2::ZERO, Vec2::new(2560.0, 900.0)), tex);
        assert_eq!(uv_wide.min.x, 0.0);
        assert_eq!(uv_wide.max.x, 1.0);
        assert!(uv_wide.height() < 1.0 && uv_wide.height() > 0.4);
        assert!(uv_wide.min.y >= 0.0 && uv_wide.max.y <= 1.0);

        let uv_tall = aspect_fill_uv(Rect::from_min_size(Pos2::ZERO, Vec2::new(920.0, 660.0)), tex);
        assert_eq!(uv_tall.min.y, 0.0);
        assert_eq!(uv_tall.max.y, 1.0);
        assert!(uv_tall.width() < 1.0 && uv_tall.width() > 0.5);
        assert!(uv_tall.min.x >= 0.0 && uv_tall.max.x <= 1.0);
    }
}

#[cfg(test)]
mod layout_tests {
    use super::*;

    #[test]
    fn split_pane_adapts_across_all_window_sizes() {
        let narrow = compute_split_pane_layout(Vec2::new(600.0, 500.0));
        assert!(narrow.stacked);
        assert!(narrow.list_size.y >= 140.0);
        assert!(narrow.detail_size.y >= 110.0);
        assert!(narrow.list_size.y + narrow.detail_size.y + MODS_SPLIT_GAP <= 500.0 + 0.5);

        let compact = compute_split_pane_layout(Vec2::new(760.0, 540.0));
        assert!(!compact.stacked);
        assert_eq!(compact.list_size.y, 540.0);
        assert_eq!(compact.detail_size.y, 540.0);
        assert!(compact.list_size.x >= 270.0 && compact.detail_size.x >= 260.0);

        let default_win = compute_split_pane_layout(Vec2::new(1100.0, 680.0));
        assert!(!default_win.stacked);
        assert_eq!(default_win.list_size.y, 680.0);
        assert!(default_win.list_size.x >= 270.0 && default_win.list_size.x <= 480.0);

        let fhd = compute_split_pane_layout(Vec2::new(1860.0, 960.0));
        assert!(!fhd.stacked);
        assert_eq!(fhd.list_size.y, 960.0);
        assert!(fhd.list_size.x <= 480.0);
        assert!(fhd.detail_size.x > 1300.0);

        let uhd = compute_split_pane_layout(Vec2::new(3600.0, 2000.0));
        assert!(!uhd.stacked);
        assert_eq!(uhd.list_size.y, 2000.0);
        assert!(uhd.detail_size.x > 3000.0);
    }

    #[test]
    fn topbar_tiers_prevent_overlap_across_window_widths() {
        assert_eq!(select_topbar_tier(960.0, false), TopBarTier::CompactTabs);
        assert_eq!(select_topbar_tier(1120.0, false), TopBarTier::CompactBrand);
        assert_eq!(select_topbar_tier(1320.0, false), TopBarTier::CompactBrand);
        assert_eq!(select_topbar_tier(1360.0, false), TopBarTier::Full);
        assert_eq!(select_topbar_tier(1360.0, true), TopBarTier::CompactBrand);
        assert_eq!(select_topbar_tier(1460.0, true), TopBarTier::Full);
    }
}
