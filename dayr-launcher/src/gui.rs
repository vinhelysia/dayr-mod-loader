#![cfg_attr(all(not(debug_assertions), target_os = "windows"), windows_subsystem = "windows")]

use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Child, Command};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Arc;
use std::thread;
use std::time::Duration;

use eframe::egui::{
    self, Align, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, Id, LayerId,
    Layout, Mesh, Order, Pos2, Rect, ResizeDirection, RichText, Sense, Stroke, TextureHandle,
    Vec2, ViewportCommand,
};
use serde::{Deserialize, Serialize};

use dayr_launcher::bootstrap::{
    delete_mod_entry, discover_mods, import_mod_archive_or_json, write_mod_index, DiscoveredMod,
    ModKind,
};
use dayr_launcher::i18n::{ui_text, Lang};
use dayr_launcher::mod_repo::{
    fetch_github_mod_catalog, fetch_thumbnail_bytes, install_dev_mod_folder, install_remote_mod,
    resolve_install_order, RemoteCatalogResult, RemoteModEntry,
};
use dayr_launcher::patches::{PatchConfig, PatchTarget};
use dayr_launcher::updater::{
    backup_pc_saves, check_github_app_update, check_google_play_version,
    cleanup_stale_updater_files, detect_version_from_source, download_launcher_update,
    export_pc_saves_zip_with_mods, find_newer_local_packages, find_pc_save_dir,
    import_pc_saves_zip, is_allowed_save_file, is_version_newer, launch_windows_self_replace,
    list_pc_save_backups, prepare_pc_runtime, read_installed_version, read_save_zip_meta,
    AppReleaseInfo, AppUpdateCheck, PcSaveBackupEntry, RemoteVersionCheck, SavedModRef,
    APP_VERSION, GITHUB_RELEASES_URL,
};
use dayr_launcher::{android, installer, runtime};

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
    #[serde(default = "default_true")]
    caps_iap: bool,
    grant_belaz: bool,
    unbreakable_belaz: bool,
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
    remote_thumb_tx: Sender<(String, Option<Vec<u8>>)>,
    remote_thumb_rx: Receiver<(String, Option<Vec<u8>>)>,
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
                    .join("DayR_modloader_signed.apk")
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
            .join("DayR_offline_base_signed.apk")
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
        caps_iap: true,
        grant_belaz: true,
        unbreakable_belaz: true,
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

fn draw_mod_thumb(ui: &mut egui::Ui, tex: Option<&TextureHandle>, size: f32, active: bool) {
    let border = if active { SAND_BASE } else { BORDER_STEEL };
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    ui.painter()
        .rect_filled(rect, CornerRadius::same(3), BG_SURFACE);
    ui.painter()
        .rect_stroke(rect, CornerRadius::same(3), Stroke::new(1.0, border), egui::StrokeKind::Inside);

    if let Some(t) = tex {
        let tex_sz = t.size_vec2();
        let inner = rect.shrink(3.0);
        if tex_sz.x > 0.0 && tex_sz.y > 0.0 && inner.width() > 0.0 && inner.height() > 0.0 {
            let scale = (inner.width() / tex_sz.x).min(inner.height() / tex_sz.y);
            let draw_sz = tex_sz * scale;
            let img_rect = Rect::from_center_size(rect.center(), draw_sz);
            ui.painter().image(
                t.id(),
                img_rect,
                Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                Color32::WHITE,
            );
            return;
        }
    }

    let icon_rect = Rect::from_center_size(rect.center(), Vec2::splat((size * 0.48).max(14.0)));
    paint_icon(
        ui.painter(),
        icon_rect,
        UiIcon::Pkg,
        if active { OLIVE_READY } else { TEXT_DIM },
    );
}

fn load_texture_from_candidates(
    ctx: &egui::Context,
    tex_name: &str,
    candidates: &[PathBuf],
    filter: egui::TextureOptions,
) -> Option<TextureHandle> {
    for path in candidates {
        if !path.is_file() {
            continue;
        }
        let Ok(bytes) = fs::read(path) else {
            continue;
        };
        let Ok(img) = image::load_from_memory(&bytes) else {
            continue;
        };
        let rgba = img.to_rgba8();
        let size = [rgba.width() as usize, rgba.height() as usize];
        let color_img = egui::ColorImage::from_rgba_unmultiplied(size, rgba.as_raw());
        return Some(ctx.load_texture(tex_name, color_img, filter));
    }
    None
}

fn load_window_icon(base_dir: &Path) -> Option<egui::IconData> {
    let rt_dir = base_dir.join("pc-runtime");
    let res_dir = runtime::resource_dir_for(&rt_dir);
    let candidates = [
        res_dir.join("image/interface/logo/logo_premium.png"),
        res_dir.join("Icon-xxxhdpi.png"),
        res_dir.join("Icon-xxhdpi.png"),
        rt_dir.join("Icon-xxxhdpi.png"),
    ];
    for path in candidates {
        if let Ok(bytes) = fs::read(&path) {
            if let Ok(img) = image::load_from_memory(&bytes) {
                let rgba = img.to_rgba8();
                let (width, height) = rgba.dimensions();
                return Some(egui::IconData {
                    rgba: rgba.into_raw(),
                    width,
                    height,
                });
            }
        }
    }
    None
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

    let sharp = CornerRadius::same(1);
    visuals.window_corner_radius = sharp;
    visuals.menu_corner_radius = sharp;

    visuals.widgets.noninteractive.bg_fill = BG_SURFACE;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, BORDER_STEEL);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0, TEXT_BONE);
    visuals.widgets.noninteractive.corner_radius = sharp;

    visuals.widgets.inactive.bg_fill = Color32::from_rgb(24, 27, 33);
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, BORDER_STEEL);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0, TEXT_BONE);
    visuals.widgets.inactive.corner_radius = sharp;

    visuals.widgets.hovered.bg_fill = Color32::from_rgb(35, 39, 46);
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, SAND_BASE);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0, TEXT_BONE);
    visuals.widgets.hovered.corner_radius = sharp;

    visuals.widgets.active.bg_fill = Color32::from_rgb(44, 48, 56);
    visuals.widgets.active.bg_stroke = Stroke::new(1.0, SAND_BRIGHT);
    visuals.widgets.active.fg_stroke = Stroke::new(1.0, TEXT_BONE);
    visuals.widgets.active.corner_radius = sharp;

    visuals.selection.bg_fill = Color32::from_rgba_unmultiplied(184, 162, 122, 72);
    visuals.selection.stroke = Stroke::new(1.0, SAND_HOVER);

    ctx.set_visuals(visuals);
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

        let (remote_thumb_tx, remote_thumb_rx) = mpsc::channel();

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
            remote_thumb_tx,
            remote_thumb_rx,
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

    fn load_textures(&mut self, ctx: &egui::Context, rt_dir: &Path, res_dir: &Path) {
        if self.textures_loaded {
            return;
        }
        self.hero_tex = load_texture_from_candidates(
            ctx,
            "hero_bg",
            &[
                res_dir.join("image/interface/new_game/new_game_bg.jpg"),
                res_dir.join("image/loading_screen/loading_screen_10.jpg"),
                rt_dir.join("image/interface/new_game/new_game_bg.jpg"),
            ],
            egui::TextureOptions::LINEAR,
        );
        self.map_thumb_tex = load_texture_from_candidates(
            ctx,
            "map_thumb",
            &[
                res_dir.join("image/loading_screen/loading_screen_10.jpg"),
                rt_dir.join("image/loading_screen/loading_screen_10.jpg"),
            ],
            egui::TextureOptions::LINEAR,
        );
        self.wordmark_tex = load_texture_from_candidates(
            ctx,
            "dayr_wordmark",
            &[
                res_dir.join("image/interface/logo/dayr_menu.png"),
                rt_dir.join("image/interface/logo/dayr_menu.png"),
            ],
            egui::TextureOptions::LINEAR,
        );
        self.icon_tex = load_texture_from_candidates(
            ctx,
            "dayr_icon",
            &[
                res_dir.join("image/interface/logo/logo_premium.png"),
                res_dir.join("Icon-xxxhdpi.png"),
                res_dir.join("Icon-xxhdpi.png"),
                rt_dir.join("Icon-xxxhdpi.png"),
            ],
            egui::TextureOptions::LINEAR,
        );
        self.textures_loaded =
            self.hero_tex.is_some() || self.wordmark_tex.is_some() || self.icon_tex.is_some();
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

    fn start_fetch_github_mods(&mut self) {
        if self.remote_mods_loading {
            return;
        }
        self.remote_mods_loading = true;
        self.remote_mods_loaded_once = true;
        self.remote_mods_error = None;
        let (tx, rx) = mpsc::channel();
        self.remote_mods_rx = Some(rx);
        thread::spawn(move || {
            let res = fetch_github_mod_catalog().map_err(|e| format!("{e:#}"));
            let _ = tx.send(res);
        });
    }

    fn spawn_remote_thumb_loader(&self, entries: &[RemoteModEntry]) {
        let jobs: Vec<(String, String)> = entries
            .iter()
            .filter_map(|m| {
                m.icon_url
                    .as_ref()
                    .filter(|url| !self.mod_thumbs.contains_key(*url))
                    .map(|url| (m.id.clone(), url.clone()))
            })
            .collect();
        if jobs.is_empty() {
            return;
        }
        let cache_dir = self.thumb_cache_dir();
        let tx = self.remote_thumb_tx.clone();
        thread::spawn(move || {
            for (mod_id, url) in jobs {
                let bytes = fetch_thumbnail_bytes(&url, &cache_dir, &mod_id).ok();
                if tx.send((url, bytes)).is_err() {
                    break;
                }
            }
        });
    }

    fn start_install_remote_mod(&mut self, target_idx: usize) {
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

        self.busy = true;
        self.progress = 0.0;
        let (tx, rx) = mpsc::channel();
        self.worker_rx = Some(rx);

        thread::spawn(move || {
            let total_mods = plan.len().max(1);
            let mut installed_names = Vec::new();
            for (idx, entry) in plan.iter().enumerate() {
                let base_p = (idx as f32) / (total_mods as f32);
                let span = 1.0 / (total_mods as f32);
                match install_remote_mod(entry, &mods_dir, |p, msg| {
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
            caps_iap: self.cfg.caps_iap,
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
            self.log("Select a valid Day R .xapk or .apk in Settings first.");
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
            self.log("Select a valid Day R .xapk or .apk in Settings first.");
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
        self.log("Checking local packages and Google Play for Day R updates...");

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
            self.log("Select or drop a valid Day R .xapk or .apk first.");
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
            self.log("No PC saves found in %APPDATA%\\DayR\\Documents yet.");
            return;
        };
        let bdir = self.backup_root();
        let _ = fs::create_dir_all(&bdir);
        let default_name = format!("dayr_pc_save_{}.zip", self.installed_version);
        if let Some(out_zip) = rfd::FileDialog::new()
            .add_filter("Day R Save Archive", &["zip"])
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
            .add_filter("Day R Save Archive", &["zip"])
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
            self.log("Unable to locate Day R Documents save folder.");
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
            self.log("Unable to locate Day R Documents save folder.");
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
            .add_filter("Day R Mod (.zip, .json)", &["zip", "json"])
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
                self.log("No PC saves exist in %APPDATA%\\DayR\\Documents yet.");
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
                    self.log(format!("DayR session ended (PID {pid}, status {status})."));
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
        self.save_config();

        if self.cfg.solar2d_override.trim().is_empty() {
            if let Some(native_exe) = runtime::find_native_game_exe(&rt_dir) {
                match runtime::spawn_native_game(&native_exe, &rt_dir) {
                    Ok(child) => {
                        let pid = child.id();
                        self.running_pid = Some(pid);
                        self.running_child = Some(child);
                        self.log(format!("Running Day R Survival Native PC (PID {pid})."));
                    }
                    Err(e) => self.log(format!("Launch failed: {e:#}")),
                }
                return;
            }
        }

        let Some(bin) = self.detected_solar2d.clone() else {
            self.log("Neither DayR.exe nor Solar2D runtime was found — prepare or install first.");
            return;
        };
        match runtime::spawn_solar2d(&bin, &rt_dir, self.cfg.no_console) {
            Ok(child) => {
                let pid = child.id();
                self.running_pid = Some(pid);
                self.running_child = Some(child);
                self.log(format!("Running Day R Survival via Solar2D (PID {pid})."));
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
            .exact_height(42.0)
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

                ui.horizontal_centered(|ui| {
                    ui.add_space(12.0);
                    if let Some(tex) = &self.icon_tex {
                        ui.add(egui::Image::new((tex.id(), Vec2::splat(20.0))));
                        ui.add_space(7.0);
                    }
                    ui.label(
                        RichText::new("DAY R LAUNCHER")
                            .size(11.5)
                            .strong()
                            .color(TEXT_MUTED),
                    );
                    ui.add_space(6.0);
                    ui.label(
                        RichText::new(format!("v{APP_VERSION}"))
                            .size(10.5)
                            .color(TEXT_DIM),
                    );
                    ui.add_space(12.0);

                    let t = ui_text(self.cfg.language);
                    for (tab, icon, label) in [
                        (NavTab::Game, UiIcon::Play, t.nav_game),
                        (NavTab::Mods, UiIcon::Pkg, t.nav_mods),
                        (NavTab::Saves, UiIcon::Folder, t.nav_saves),
                        (NavTab::Patches, UiIcon::Sliders, t.nav_patches),
                        (NavTab::Android, UiIcon::Phone, t.nav_android),
                        (NavTab::Settings, UiIcon::Gear, t.nav_settings),
                    ] {
                        if nav_tab_button(ui, bar_rect.bottom(), icon, label, self.active_tab == tab) {
                            self.active_tab = tab;
                            if tab == NavTab::Saves {
                                self.refresh_save_backups();
                            }
                        }
                        ui.add_space(2.0);
                    }

                    let pending_update_ver = match &self.app_update {
                        Some(AppUpdateCheck::UpdateAvailable { release, .. }) => {
                            Some(release.version.clone())
                        }
                        _ => None,
                    };
                    let right_reserve = if pending_update_ver.is_some() { 415.0 } else { 320.0 };
                    let rem_w = (ui.available_width() - right_reserve).max(0.0);
                    let (_drag_rect, drag_resp) =
                        ui.allocate_exact_size(Vec2::new(rem_w, 40.0), Sense::click_and_drag());
                    if drag_resp.drag_started() {
                        ctx.send_viewport_cmd(ViewportCommand::StartDrag);
                    }
                    if drag_resp.double_clicked() {
                        let is_max = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
                        ctx.send_viewport_cmd(ViewportCommand::Maximized(!is_max));
                    }

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let close_btn = ui.allocate_response(Vec2::new(36.0, 42.0), Sense::click());
                        let close_bg = if close_btn.hovered() {
                            Color32::from_rgb(168, 52, 42)
                        } else {
                            Color32::TRANSPARENT
                        };
                        ui.painter().rect_filled(close_btn.rect, 0.0, close_bg);
                        ui.painter().text(
                            close_btn.rect.center(),
                            egui::Align2::CENTER_CENTER,
                            "✕",
                            egui::FontId::proportional(13.0),
                            if close_btn.hovered() {
                                Color32::WHITE
                            } else {
                                TEXT_MUTED
                            },
                        );
                        if close_btn.clicked() {
                            ctx.send_viewport_cmd(ViewportCommand::Close);
                        }

                        let min_btn = ui.allocate_response(Vec2::new(34.0, 42.0), Sense::click());
                        if min_btn.hovered() {
                            ui.painter()
                                .rect_filled(min_btn.rect, 0.0, Color32::from_rgb(30, 34, 40));
                        }
                        ui.painter().text(
                            min_btn.rect.center(),
                            egui::Align2::CENTER_CENTER,
                            "—",
                            egui::FontId::proportional(12.0),
                            if min_btn.hovered() {
                                TEXT_BONE
                            } else {
                                TEXT_MUTED
                            },
                        );
                        if min_btn.clicked() {
                            ctx.send_viewport_cmd(ViewportCommand::Minimized(true));
                        }

                        let lang_label = match self.cfg.language {
                            Lang::En => "EN | VI",
                            Lang::Vi => "VI | EN",
                        };
                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new(lang_label).size(10.5).strong().color(SAND_BRIGHT),
                                )
                                .fill(Color32::from_rgb(26, 28, 34))
                                .stroke(Stroke::new(1.0, BORDER_STEEL))
                                .min_size(Vec2::new(52.0, 24.0)),
                            )
                            .clicked()
                        {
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
                            "LOGS",
                            "Toggle activity & crash logs",
                            self.show_logs,
                        )
                        .clicked()
                        {
                            self.show_logs = !self.show_logs;
                        }

                        ui.add_space(6.0);
                        let t = ui_text(self.cfg.language);
                        let (ed_icon, ed_text, ed_col) = if self.cfg.premium {
                            (UiIcon::Crown, t.offline_premium, SAND_BRIGHT)
                        } else {
                            (UiIcon::ShieldCheck, t.offline_standard, TEXT_MUTED)
                        };
                        egui::Frame::new()
                            .fill(Color32::from_rgb(22, 24, 29))
                            .stroke(Stroke::new(1.0, BORDER_STEEL))
                            .corner_radius(CornerRadius::same(2))
                            .inner_margin(egui::Margin::symmetric(8, 3))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 5.0;
                                    draw_inline_icon(ui, 13.0, ed_icon, ed_col);
                                    ui.label(RichText::new(ed_text).size(10.0).strong().color(ed_col));
                                });
                            });

                        if let Some(upd_ver) = pending_update_ver {
                            ui.add_space(6.0);
                            if ui
                                .add(
                                    egui::Button::new(
                                        RichText::new(format!("UPDATE v{upd_ver}"))
                                            .size(10.0)
                                            .strong()
                                            .color(SAND_BRIGHT),
                                    )
                                    .fill(Color32::from_rgb(44, 34, 18))
                                    .stroke(Stroke::new(1.0, SAND_HOVER))
                                    .min_size(Vec2::new(82.0, 24.0)),
                                )
                                .clicked()
                            {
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
            .exact_height(88.0)
            .frame(
                egui::Frame::new()
                    .fill(BG_DOCK)
                    .stroke(Stroke::NONE)
                    .inner_margin(egui::Margin::symmetric(18, 12)),
            )
            .show(ctx, |ui| {
                let dock_rect = ui.max_rect().expand2(Vec2::new(18.0, 12.0));
                ui.painter().line_segment(
                    [
                        Pos2::new(dock_rect.left(), dock_rect.top()),
                        Pos2::new(dock_rect.right(), dock_rect.top()),
                    ],
                    Stroke::new(1.0, BORDER_STEEL),
                );
                if self.busy {
                    let w = dock_rect.width() * self.progress.clamp(0.02, 1.0);
                    ui.painter().rect_filled(
                        Rect::from_min_size(dock_rect.left_top(), Vec2::new(w, 3.0)),
                        0.0,
                        SAND_HOVER,
                    );
                }

                let pending_patches = self.has_pending_patch_changes();
                let t = ui_text(self.cfg.language);

                ui.horizontal_centered(|ui| {
                    ui.vertical(|ui| {
                        ui.set_width((ui.available_width() - 390.0).max(260.0));
                        ui.add_space(4.0);

                        ui.horizontal(|ui| {
                            meta_kv(ui, "VER:", &self.installed_version, TEXT_BONE);
                            ui.add_space(16.0);
                            let (rt_text, rt_col) = if self.native_exe.is_some() {
                                ("Native Win32", OLIVE_READY)
                            } else if self.detected_solar2d.is_some() {
                                ("Solar2D Desktop", SAND_BRIGHT)
                            } else {
                                ("Engine Missing", RUST_WARN)
                            };
                            meta_kv(ui, "RUNTIME:", rt_text, rt_col);

                            if pending_patches {
                                ui.add_space(14.0);
                                egui::Frame::new()
                                    .fill(Color32::from_rgba_unmultiplied(88, 56, 20, 210))
                                    .stroke(Stroke::new(1.0, SAND_HOVER))
                                    .corner_radius(CornerRadius::same(2))
                                    .inner_margin(egui::Margin::symmetric(7, 2))
                                    .show(ui, |ui| {
                                        ui.label(
                                            RichText::new(t.dirty_patch_badge)
                                                .size(10.0)
                                                .strong()
                                                .color(SAND_BRIGHT),
                                        );
                                    });
                            }
                        });

                        ui.add_space(8.0);
                        ui.add(
                            egui::Label::new(
                                RichText::new(&self.status_line)
                                    .size(11.5)
                                    .color(if self.status_line.starts_with("ERROR:") {
                                        RUST_WARN
                                    } else {
                                        TEXT_MUTED
                                    }),
                            )
                            .truncate(),
                        );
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

                        if tactical_play_button(ui, cta_text, cta_enabled, in_game, pending_patches)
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

                        ui.add_space(10.0);
                        if icon_outline_button(
                            ui,
                            Vec2::new(124.0, 38.0),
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
                ui.set_max_width(430.0);

                if let Some(tex) = &self.wordmark_tex {
                    let size = tex.size_vec2();
                    let target_w = 340.0;
                    let target_h = if size.x > 0.0 {
                        target_w * (size.y / size.x)
                    } else {
                        54.0
                    };
                    ui.add(egui::Image::new((tex.id(), Vec2::new(target_w, target_h))));
                } else {
                    ui.label(
                        RichText::new("DAY R SURVIVAL")
                            .size(34.0)
                            .strong()
                            .color(TEXT_BONE),
                    );
                }

                ui.add_space(4.0);
                ui.label(
                    RichText::new(format!(
                        "BUILD {}   •   {}   •   MODLOADER V2",
                        self.installed_version,
                        if self.native_exe.is_some() {
                            "WIN32 NATIVE"
                        } else {
                            "SOLAR2D DESKTOP"
                        }
                    ))
                    .size(11.5)
                    .strong()
                    .color(SAND_HOVER),
                );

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
                            ui.horizontal(|ui| {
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
                    .corner_radius(CornerRadius::same(1))
                    .inner_margin(egui::Margin::same(14))
                    .show(ui, |ui| {
                        ui.set_width(396.0);
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(t.briefing_title)
                                    .size(12.0)
                                    .strong()
                                    .color(SAND_BRIGHT),
                            );
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                ui.label(
                                    RichText::new(if self.game_ready { t.status_ready } else { t.status_setup_needed })
                                        .size(10.5)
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
                        ui.add_space(10.0);

                        ui.horizontal(|ui| {
                            if let Some(thumb) = &self.map_thumb_tex {
                                ui.add(
                                    egui::Image::new((thumb.id(), Vec2::new(104.0, 62.0)))
                                        .corner_radius(CornerRadius::same(1)),
                                );
                                ui.add_space(10.0);
                            }
                            ui.vertical(|ui| {
                                ui.label(
                                    RichText::new(t.briefing_subtitle_title)
                                        .size(13.5)
                                        .strong()
                                        .color(TEXT_BONE),
                                );
                                ui.label(
                                    RichText::new(t.briefing_subtitle_body)
                                        .size(11.5)
                                        .color(TEXT_MUTED),
                                );
                            });
                        });

                        ui.add_space(12.0);
                        ui.separator();
                        ui.add_space(8.0);

                        let enabled_mods = self.mods.iter().filter(|m| m.enabled).count();
                        let active_chips: Vec<(UiIcon, String)> = {
                            let mut v = Vec::new();
                            if self.cfg.desktop_mode {
                                v.push((UiIcon::Sliders, "Desktop".to_string()));
                            }
                            if self.cfg.enable_caps {
                                v.push((UiIcon::Coins, format!("Caps {}", self.cfg.caps_value)));
                            }
                            if self.cfg.premium {
                                v.push((UiIcon::Crown, "Premium + Extra".to_string()));
                            }
                            if self.cfg.shop_bypass {
                                v.push((UiIcon::ShieldCheck, "Shop Bypass".to_string()));
                            }
                            if self.cfg.caps_iap {
                                v.push((UiIcon::Coins, "IAP → Caps".to_string()));
                            }
                            if self.cfg.grant_belaz {
                                v.push((UiIcon::Wrench, "BelAZ".to_string()));
                            }
                            if self.cfg.unbreakable_belaz {
                                v.push((UiIcon::Wrench, "No-Wear BelAZ".to_string()));
                            }
                            v
                        };

                        ui.label(
                            RichText::new(t.active_cfg_label)
                                .size(11.0)
                                .strong()
                                .color(SAND_BASE),
                        );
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

                        ui.add_space(8.0);
                        ui.horizontal(|ui| {
                            icon_chip(
                                ui,
                                UiIcon::Pkg,
                                &format!("Mods: {enabled_mods}"),
                                if enabled_mods > 0 { OLIVE_READY } else { TEXT_MUTED },
                            );
                            icon_chip(
                                ui,
                                UiIcon::Folder,
                                if self.save_dir_present {
                                    "Saves: Found"
                                } else {
                                    "Saves: New"
                                },
                                if self.save_dir_present { OLIVE_READY } else { TEXT_MUTED },
                            );
                            icon_chip(
                                ui,
                                UiIcon::ShieldCheck,
                                if self.modloader_ready { "ModLoader v2" } else { "Rebuild" },
                                if self.modloader_ready { OLIVE_READY } else { RUST_WARN },
                            );
                        });

                        ui.add_space(10.0);
                        ui.horizontal(|ui| {
                            if ui
                                .add_enabled(
                                    !self.checking_updates && !self.busy,
                                    egui::Button::new(
                                        RichText::new(if self.checking_updates {
                                            t.dock_checking_updates
                                        } else {
                                            t.dock_check_updates
                                        })
                                        .size(11.0),
                                    ),
                                )
                                .clicked()
                            {
                                self.start_update_check();
                            }
                            if ui
                                .button(RichText::new(t.dock_open_game_dir).size(11.0))
                                .clicked()
                            {
                                open_folder(&PathBuf::from(&self.cfg.runtime_dir));
                            }
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if ui
                                    .add(
                                        egui::Button::new(
                                            RichText::new("Android >")
                                                .size(11.5)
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
                    self.ui_log_drawer(ui, 396.0, 115.0);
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
        egui::Frame::new()
            .fill(BG_PANEL_GLASS)
            .stroke(Stroke::new(1.0, BORDER_STEEL))
            .corner_radius(CornerRadius::same(2))
            .inner_margin(egui::Margin::same(18))
            .show(ui, |ui| {
                ui.set_width((ui.available_width() - 28.0).max(520.0));
                ui.horizontal(|ui| {
                    draw_inline_icon(ui, 16.0, UiIcon::Sliders, SAND_BRIGHT);
                    ui.add_space(6.0);
                    ui.label(
                        RichText::new(t.patches_header)
                            .size(13.0)
                            .strong()
                            .color(SAND_BRIGHT),
                    );
                });
                ui.add_space(6.0);
                ui.separator();
                ui.add_space(10.0);

                let mut dirty = false;
                ui.horizontal(|ui| {
                    draw_inline_icon(ui, 15.0, UiIcon::Sliders, TEXT_MUTED);
                    dirty |= ui.checkbox(&mut self.cfg.desktop_mode, t.patch_desktop).changed();
                });
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    draw_inline_icon(ui, 15.0, UiIcon::Coins, SAND_BRIGHT);
                    dirty |= ui.checkbox(&mut self.cfg.enable_caps, t.patch_caps).changed();
                    dirty |= ui
                        .add_enabled(
                            self.cfg.enable_caps,
                            egui::TextEdit::singleline(&mut self.cfg.caps_value).desired_width(140.0),
                        )
                        .changed();
                });
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    draw_inline_icon(ui, 15.0, UiIcon::Crown, SAND_BRIGHT);
                    dirty |= ui.checkbox(&mut self.cfg.premium, t.patch_premium).changed();
                });
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    draw_inline_icon(ui, 15.0, UiIcon::ShieldCheck, OLIVE_READY);
                    dirty |= ui.checkbox(&mut self.cfg.shop_bypass, t.patch_shop_bypass).changed();
                });
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    draw_inline_icon(ui, 15.0, UiIcon::Coins, SAND_BRIGHT);
                    dirty |= ui.checkbox(&mut self.cfg.caps_iap, t.patch_caps_iap).changed();
                });
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    draw_inline_icon(ui, 15.0, UiIcon::Wrench, TEXT_MUTED);
                    dirty |= ui.checkbox(&mut self.cfg.grant_belaz, t.patch_grant_belaz).changed();
                });
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    draw_inline_icon(ui, 15.0, UiIcon::Wrench, TEXT_MUTED);
                    dirty |= ui
                        .checkbox(&mut self.cfg.unbreakable_belaz, t.patch_unbreakable_belaz)
                        .changed();
                });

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
                                    .strong()
                                    .color(SAND_BRIGHT),
                            )
                            .min_size(Vec2::new(185.0, 34.0)),
                        )
                        .clicked()
                    {
                        self.start_prepare_worker(None, true);
                    }
                    ui.add_space(10.0);
                    if ui
                        .add_enabled(
                            !self.busy,
                            egui::Button::new(t.btn_full_reextract)
                                .min_size(Vec2::new(195.0, 34.0)),
                        )
                        .clicked()
                    {
                        self.start_prepare_worker(None, false);
                    }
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

        if self.mods_sub_tab == ModsSubTab::BrowseGitHub
            && !self.remote_mods_loaded_once
            && !self.remote_mods_loading
        {
            self.start_fetch_github_mods();
        }

        ui.add_space(10.0);
        let outer_avail = ui.available_size();
        let inner_w = (outer_avail.x - 38.0).max(300.0);
        let inner_h = (outer_avail.y - 38.0).max(240.0);
        egui::Frame::new()
            .fill(BG_PANEL_GLASS)
            .stroke(Stroke::new(1.0, BORDER_STEEL))
            .corner_radius(CornerRadius::same(2))
            .inner_margin(egui::Margin::same(18))
            .show(ui, |ui| {
                ui.set_min_size(Vec2::new(inner_w, inner_h));
                ui.set_max_size(Vec2::new(inner_w, inner_h));
                ui.horizontal(|ui| {
                    draw_inline_icon(ui, 16.0, UiIcon::Pkg, SAND_BRIGHT);
                    ui.add_space(6.0);
                    ui.label(
                        RichText::new(t.mods_header)
                            .size(13.0)
                            .strong()
                            .color(SAND_BRIGHT),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        match self.mods_sub_tab {
                            ModsSubTab::Installed => {
                                if ui.button(t.btn_open_mods_dir).clicked() {
                                    let rt = PathBuf::from(&self.cfg.runtime_dir);
                                    open_folder(&runtime::resource_dir_for(&rt).join("mods"));
                                }
                                if ui.button(t.btn_refresh_index).clicked() {
                                    let rt = PathBuf::from(&self.cfg.runtime_dir);
                                    let mdir = runtime::resource_dir_for(&rt).join("mods");
                                    let _ = write_mod_index(&mdir);
                                    self.refresh_mods();
                                    self.log("Regenerated mods/mod_index.json.");
                                }
                                if ui
                                    .button(RichText::new(t.btn_import_mod).color(SAND_BRIGHT))
                                    .clicked()
                                {
                                    self.import_mod_dialog();
                                }
                            }
                            ModsSubTab::BrowseGitHub => {
                                let refresh_lbl = if self.remote_mods_loading {
                                    t.btn_working
                                } else {
                                    t.mods_github_refresh
                                };
                                if ui
                                    .add_enabled(
                                        !self.remote_mods_loading,
                                        egui::Button::new(
                                            RichText::new(refresh_lbl).color(SAND_BRIGHT),
                                        ),
                                    )
                                    .clicked()
                                {
                                    self.start_fetch_github_mods();
                                }
                                if ui.button(t.btn_open_github).clicked() {
                                    open_url_in_browser(
                                        "https://github.com/vinhelysia/dayr-mod-loader/tree/main/mods",
                                    );
                                }
                            }
                            ModsSubTab::DevMods => {
                                if ui.button(t.btn_open_dev_mods_dir).clicked() {
                                    open_folder(&self.base_dir.join("dev_mods"));
                                }
                                if ui.button(t.mods_github_refresh).clicked() {
                                    self.refresh_mods();
                                }
                            }
                        }
                    });
                });

                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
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
                            Color32::from_rgb(36, 32, 24)
                        } else {
                            BG_SURFACE
                        };
                        let stroke = if active { SAND_BASE } else { BORDER_STEEL };
                        let fg = if active { SAND_BRIGHT } else { TEXT_MUTED };
                        let resp = egui::Frame::new()
                            .fill(fill)
                            .stroke(Stroke::new(1.0, stroke))
                            .corner_radius(CornerRadius::same(2))
                            .inner_margin(egui::Margin::symmetric(10, 5))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 5.0;
                                    draw_inline_icon(ui, 13.0, icon, fg);
                                    ui.label(RichText::new(&lbl).size(11.5).strong().color(fg));
                                });
                            })
                            .response
                            .interact(Sense::click());
                        if resp.clicked() {
                            self.mods_sub_tab = sub;
                        }
                    }
                });

                ui.add_space(6.0);
                ui.separator();
                ui.add_space(8.0);

                match self.mods_sub_tab {
                    ModsSubTab::Installed => self.ui_mods_installed(ui, ctx),
                    ModsSubTab::BrowseGitHub => self.ui_mods_github(ui),
                    ModsSubTab::DevMods => self.ui_mods_dev(ui, ctx),
                }
            });
    }

    fn ui_mods_installed(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let t = ui_text(self.cfg.language);
        if self.mods.is_empty() {
            ui.label(RichText::new(t.mods_empty).color(TEXT_MUTED));
            return;
        }

        let icon_paths: Vec<Option<PathBuf>> =
            self.mods.iter().map(|m| m.icon_path.clone()).collect();
        let thumbs: Vec<Option<TextureHandle>> = icon_paths
            .iter()
            .map(|opt| opt.as_deref().and_then(|p| self.get_or_load_local_thumb(ctx, p)))
            .collect();

        let layout = compute_split_pane_layout(ui.available_size());
        let mut toggle_idx: Option<usize> = None;
        let mut delete_entry: Option<String> = None;

        show_responsive_split(
            ui,
            layout,
            self,
            |app, ui| {
                ui.label(RichText::new(t.mods_discovered).size(11.0).color(SAND_BASE));
                ui.add_space(6.0);
                let list_h = ui.available_height().max(110.0);
                egui::ScrollArea::vertical()
                    .id_salt("mods_list_scroll")
                    .max_height(list_h)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        let card_inner_w = (ui.available_width() - 28.0).max(150.0);
                        for (idx, m) in app.mods.iter().enumerate() {
                            let selected = app.selected_mod_idx == Some(idx);
                            let kind_tag = match m.kind {
                                ModKind::FolderLua => "LUA",
                                ModKind::FlatJson => "JSON",
                            };
                            let card_bg = if selected {
                                Color32::from_rgb(28, 32, 38)
                            } else {
                                Color32::from_rgb(17, 19, 24)
                            };
                            let card_stroke = if selected { SAND_BASE } else { BORDER_STEEL };
                            egui::Frame::new()
                                .fill(card_bg)
                                .stroke(Stroke::new(1.0, card_stroke))
                                .corner_radius(CornerRadius::same(2))
                                .inner_margin(egui::Margin::symmetric(10, 7))
                                .show(ui, |ui| {
                                    ui.set_min_width(card_inner_w);
                                    ui.horizontal(|ui| {
                                        let mut checked = m.enabled;
                                        if ui.checkbox(&mut checked, "").changed() {
                                            toggle_idx = Some(idx);
                                        }
                                        draw_mod_thumb(
                                            ui,
                                            thumbs.get(idx).and_then(|o| o.as_ref()),
                                            34.0,
                                            m.enabled,
                                        );
                                        ui.vertical(|ui| {
                                            ui.spacing_mut().item_spacing.y = 1.0;
                                            if ui
                                                .selectable_label(
                                                    selected,
                                                    RichText::new(&m.name)
                                                        .strong()
                                                        .color(if m.enabled {
                                                            TEXT_BONE
                                                        } else {
                                                            TEXT_MUTED
                                                        }),
                                                )
                                                .clicked()
                                            {
                                                app.selected_mod_idx = Some(idx);
                                                app.confirm_delete_entry = None;
                                            }
                                            ui.label(
                                                RichText::new(format!("v{}  ·  {kind_tag}", m.version))
                                                    .monospace()
                                                    .size(10.0)
                                                    .color(if m.enabled {
                                                        SAND_HOVER
                                                    } else {
                                                        TEXT_DIM
                                                    }),
                                            );
                                        });
                                    });
                                });
                            ui.add_space(4.0);
                        }
                    });
            },
            |app, ui| {
                let detail_h = ui.available_height().max(110.0);
                egui::ScrollArea::vertical()
                    .id_salt("mods_installed_detail_scroll")
                    .max_height(detail_h)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        if let Some(sel_idx) = app.selected_mod_idx {
                            if let Some(m) = app.mods.get(sel_idx) {
                                let sel_thumb = thumbs.get(sel_idx).and_then(|o| o.as_ref());
                                ui.horizontal(|ui| {
                                    draw_mod_thumb(ui, sel_thumb, 52.0, m.enabled);
                                    ui.add_space(6.0);
                                    ui.vertical(|ui| {
                                        ui.label(
                                            RichText::new(format!("{}   •   v{}", m.name, m.version))
                                                .size(13.0)
                                                .strong()
                                                .color(SAND_BRIGHT),
                                        );
                                        ui.horizontal(|ui| {
                                            for (tab, label) in [
                                                (ModDetailTab::Overview, t.mod_tab_overview),
                                                (ModDetailTab::Source, t.mod_tab_source),
                                            ] {
                                                let active = app.mod_detail_tab == tab;
                                                if ui
                                                    .selectable_label(
                                                        active,
                                                        RichText::new(label).size(11.5).color(if active {
                                                            SAND_BRIGHT
                                                        } else {
                                                            TEXT_MUTED
                                                        }),
                                                    )
                                                    .clicked()
                                                {
                                                    app.mod_detail_tab = tab;
                                                }
                                            }
                                            ui.add_space(10.0);
                                            let is_confirming = app
                                                .confirm_delete_entry
                                                .as_deref()
                                                == Some(m.entry_name.as_str());
                                            let del_label = if is_confirming {
                                                "Confirm Delete?"
                                            } else {
                                                t.btn_delete_mod
                                            };
                                            if ui
                                                .button(
                                                    RichText::new(del_label)
                                                        .size(11.0)
                                                        .color(if is_confirming {
                                                            Color32::from_rgb(244, 179, 168)
                                                        } else {
                                                            RUST_WARN
                                                        }),
                                                )
                                                .clicked()
                                            {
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
                                ui.add_space(6.0);
                                ui.separator();
                                ui.add_space(6.0);

                                match app.mod_detail_tab {
                                    ModDetailTab::Overview => {
                                        egui::Grid::new("mod_meta_grid")
                                            .num_columns(2)
                                            .spacing([18.0, 6.0])
                                            .show(ui, |ui| {
                                                ui.label(
                                                    RichText::new("ID").size(11.0).color(TEXT_DIM),
                                                );
                                                ui.label(
                                                    RichText::new(&m.id)
                                                        .monospace()
                                                        .size(11.5)
                                                        .color(TEXT_BONE),
                                                );
                                                ui.end_row();

                                                ui.label(
                                                    RichText::new("Version")
                                                        .size(11.0)
                                                        .color(TEXT_DIM),
                                                );
                                                ui.label(
                                                    RichText::new(&m.version)
                                                        .size(11.5)
                                                        .color(TEXT_BONE),
                                                );
                                                ui.end_row();

                                                ui.label(
                                                    RichText::new("Author")
                                                        .size(11.0)
                                                        .color(TEXT_DIM),
                                                );
                                                ui.label(
                                                    RichText::new(&m.author)
                                                        .size(11.5)
                                                        .color(TEXT_BONE),
                                                );
                                                ui.end_row();

                                                ui.label(
                                                    RichText::new("Status")
                                                        .size(11.0)
                                                        .color(TEXT_DIM),
                                                );
                                                ui.label(
                                                    RichText::new(if m.enabled {
                                                        "Enabled"
                                                    } else {
                                                        "Disabled"
                                                    })
                                                    .size(11.5)
                                                    .strong()
                                                    .color(if m.enabled {
                                                        OLIVE_READY
                                                    } else {
                                                        TEXT_MUTED
                                                    }),
                                                );
                                                ui.end_row();
                                            });
                                        ui.add_space(10.0);
                                        ui.label(
                                            RichText::new(if m.description.is_empty() {
                                                "No description provided."
                                            } else {
                                                m.description.as_str()
                                            })
                                            .size(12.0)
                                            .color(TEXT_MUTED),
                                        );
                                    }
                                    ModDetailTab::Source => {
                                        let preview_h = ui.available_height().max(110.0);
                                        egui::ScrollArea::vertical()
                                            .id_salt("mods_preview_scroll")
                                            .max_height(preview_h)
                                            .auto_shrink([false, false])
                                            .show(ui, |ui| {
                                                ui.label(
                                                    RichText::new(&m.preview)
                                                        .monospace()
                                                        .size(11.0)
                                                        .color(TEXT_MUTED),
                                                );
                                            });
                                    }
                                }
                            }
                        } else {
                            ui.label(RichText::new(t.mods_select_hint).color(TEXT_MUTED));
                        }
                    });
            },
        );

        if let Some(idx) = toggle_idx {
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
        let search_w = (ui.available_width() * 0.35).clamp(160.0, 320.0);
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("Search:").size(11.5).color(TEXT_MUTED));
            ui.add(
                egui::TextEdit::singleline(&mut self.remote_search_query)
                    .hint_text(t.mods_github_search_hint)
                    .desired_width(search_w),
            );
            if let Some(note) = &self.remote_mods_status {
                ui.label(RichText::new(note).size(11.0).color(TEXT_DIM));
            }
        });
        ui.add_space(6.0);

        if self.remote_mods_loading {
            ui.label(RichText::new(t.mods_github_loading).color(SAND_BRIGHT));
            return;
        }
        if let Some(err) = &self.remote_mods_error {
            egui::Frame::new()
                .fill(Color32::from_rgb(44, 22, 20))
                .stroke(Stroke::new(1.0, RUST_WARN))
                .corner_radius(CornerRadius::same(2))
                .inner_margin(egui::Margin::same(10))
                .show(ui, |ui| {
                    ui.label(
                        RichText::new(format!("{} ({err})", t.mods_github_offline))
                            .size(11.5)
                            .color(Color32::from_rgb(244, 179, 168)),
                    );
                });
            if self.remote_mods.is_empty() {
                return;
            }
            ui.add_space(6.0);
        }
        if self.remote_mods.is_empty() {
            ui.label(RichText::new(t.mods_github_empty).color(TEXT_MUTED));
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

        let layout = compute_split_pane_layout(ui.available_size());
        let mut install_idx: Option<usize> = None;
        let mut toggle_installed_idx: Option<usize> = None;

        show_responsive_split(
            ui,
            layout,
            self,
            |app, ui| {
                let list_h = ui.available_height().max(110.0);
                egui::ScrollArea::vertical()
                    .id_salt("github_mods_list_scroll")
                    .max_height(list_h)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        let card_inner_w = (ui.available_width() - 28.0).max(150.0);
                        for &idx in &filtered_indices {
                            let m = &app.remote_mods[idx];
                            let selected = app.selected_remote_mod_idx == Some(idx);
                            let installed = installed_by_id.get(&m.id);
                            let has_update = installed
                                .map(|(cur_ver, _, _)| is_version_newer(&m.version, cur_ver))
                                .unwrap_or(false);
                            let thumb = m
                                .icon_url
                                .as_ref()
                                .and_then(|u| app.mod_thumbs.get(u))
                                .and_then(|o| o.as_ref());

                            let card_bg = if selected {
                                Color32::from_rgb(28, 32, 38)
                            } else {
                                Color32::from_rgb(17, 19, 24)
                            };
                            let card_stroke = if selected { SAND_BASE } else { BORDER_STEEL };

                            egui::Frame::new()
                                .fill(card_bg)
                                .stroke(Stroke::new(1.0, card_stroke))
                                .corner_radius(CornerRadius::same(2))
                                .inner_margin(egui::Margin::symmetric(10, 7))
                                .show(ui, |ui| {
                                    ui.set_min_width(card_inner_w);
                                    ui.horizontal(|ui| {
                                        draw_mod_thumb(ui, thumb, 36.0, installed.is_some());
                                        ui.vertical(|ui| {
                                            ui.spacing_mut().item_spacing.y = 1.0;
                                            if ui
                                                .selectable_label(
                                                    selected,
                                                    RichText::new(&m.name)
                                                        .strong()
                                                        .color(TEXT_BONE),
                                                )
                                                .clicked()
                                            {
                                                app.selected_remote_mod_idx = Some(idx);
                                            }
                                            ui.horizontal(|ui| {
                                                let kb = (m.total_bytes as f64 / 1024.0).max(0.1);
                                                ui.label(
                                                    RichText::new(format!(
                                                        "v{}  ·  {:.0} KB",
                                                        m.version, kb
                                                    ))
                                                    .monospace()
                                                    .size(10.0)
                                                    .color(TEXT_MUTED),
                                                );
                                                if has_update {
                                                    ui.label(
                                                        RichText::new(t.mods_badge_update)
                                                            .monospace()
                                                            .size(10.0)
                                                            .strong()
                                                            .color(SAND_BRIGHT),
                                                    );
                                                } else if installed.is_some() {
                                                    ui.label(
                                                        RichText::new(t.mods_badge_installed)
                                                            .monospace()
                                                            .size(10.0)
                                                            .strong()
                                                            .color(OLIVE_READY),
                                                    );
                                                }
                                            });
                                        });
                                    });
                                });
                            ui.add_space(4.0);
                        }
                    });
            },
            |app, ui| {
                let detail_h = ui.available_height().max(110.0);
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
                                    .and_then(|u| app.mod_thumbs.get(u))
                                    .and_then(|o| o.as_ref());
                                let installed = installed_by_id.get(&m.id);
                                let has_update = installed
                                    .map(|(cur_ver, _, _)| is_version_newer(&m.version, cur_ver))
                                    .unwrap_or(false);

                                ui.horizontal(|ui| {
                                    draw_mod_thumb(ui, thumb, 64.0, installed.is_some());
                                    ui.add_space(8.0);
                                    ui.vertical(|ui| {
                                        ui.label(
                                            RichText::new(format!("{}   •   v{}", m.name, m.version))
                                                .size(13.5)
                                                .strong()
                                                .color(SAND_BRIGHT),
                                        );
                                        ui.label(
                                            RichText::new(format!("{}  ·  ID: {}", m.author, m.id))
                                                .size(11.0)
                                                .color(TEXT_MUTED),
                                        );
                                        if let Some(gv) = &m.game_version {
                                            ui.label(
                                                RichText::new(format!(
                                                    "Day R: {gv}  ·  {} files ({:.1} KB)",
                                                    m.files.len(),
                                                    m.total_bytes as f64 / 1024.0
                                                ))
                                                .size(10.5)
                                                .color(TEXT_DIM),
                                            );
                                        } else {
                                            ui.label(
                                                RichText::new(format!(
                                                    "{} files ({:.1} KB)",
                                                    m.files.len(),
                                                    m.total_bytes as f64 / 1024.0
                                                ))
                                                .size(10.5)
                                                .color(TEXT_DIM),
                                            );
                                        }
                                    });
                                });

                                ui.add_space(8.0);
                                ui.separator();
                                ui.add_space(6.0);

                                ui.label(
                                    RichText::new(if m.description.is_empty() {
                                        "No description provided."
                                    } else {
                                        m.description.as_str()
                                    })
                                    .size(12.0)
                                    .color(TEXT_BONE),
                                );

                                if !m.dependencies.is_empty() {
                                    ui.add_space(8.0);
                                    ui.label(
                                        RichText::new(t.mods_deps_label)
                                            .size(11.0)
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
                                            .size(11.0)
                                            .color(if dep_ok { OLIVE_READY } else { SAND_HOVER }),
                                        );
                                    }
                                }

                                ui.add_space(12.0);
                                ui.horizontal_wrapped(|ui| {
                                    let btn_text = if has_update {
                                        format!("{} (v{})", t.btn_update_mod, m.version)
                                    } else if installed.is_some() {
                                        t.btn_reinstall_mod.to_string()
                                    } else {
                                        t.btn_install_mod.to_string()
                                    };
                                    if ui
                                        .add_enabled(
                                            !app.busy,
                                            egui::Button::new(
                                                RichText::new(btn_text)
                                                    .strong()
                                                    .color(SAND_BRIGHT),
                                            ),
                                        )
                                        .clicked()
                                    {
                                        install_idx = Some(sel_idx);
                                    }

                                    if let Some((_, is_enabled, local_idx)) = installed {
                                        let toggle_lbl = if *is_enabled { "Disable" } else { "Enable" };
                                        if ui.button(toggle_lbl).clicked() {
                                            toggle_installed_idx = Some(*local_idx);
                                        }
                                    }

                                    if ui.button(t.btn_open_github).clicked() {
                                        open_url_in_browser(&m.github_url);
                                    }
                                });
                            }
                        } else {
                            ui.label(RichText::new(t.mods_select_hint).color(TEXT_MUTED));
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
        ui.label(RichText::new(t.mods_dev_hint).size(11.5).color(TEXT_MUTED));
        ui.add_space(6.0);

        if self.dev_mods.is_empty() {
            ui.label(RichText::new(t.mods_dev_empty).color(TEXT_MUTED));
            return;
        }

        let icon_paths: Vec<Option<PathBuf>> =
            self.dev_mods.iter().map(|m| m.icon_path.clone()).collect();
        let thumbs: Vec<Option<TextureHandle>> = icon_paths
            .iter()
            .map(|opt| opt.as_deref().and_then(|p| self.get_or_load_local_thumb(ctx, p)))
            .collect();

        let layout = compute_split_pane_layout(ui.available_size());
        let mut load_idx: Option<usize> = None;

        show_responsive_split(
            ui,
            layout,
            self,
            |app, ui| {
                let list_h = ui.available_height().max(110.0);
                egui::ScrollArea::vertical()
                    .id_salt("dev_mods_list_scroll")
                    .max_height(list_h)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        let card_inner_w = (ui.available_width() - 28.0).max(150.0);
                        for (idx, m) in app.dev_mods.iter().enumerate() {
                            let selected = app.selected_dev_mod_idx == Some(idx);
                            let card_bg = if selected {
                                Color32::from_rgb(28, 32, 38)
                            } else {
                                Color32::from_rgb(17, 19, 24)
                            };
                            let card_stroke = if selected { SAND_BASE } else { BORDER_STEEL };
                            egui::Frame::new()
                                .fill(card_bg)
                                .stroke(Stroke::new(1.0, card_stroke))
                                .corner_radius(CornerRadius::same(2))
                                .inner_margin(egui::Margin::symmetric(10, 7))
                                .show(ui, |ui| {
                                    ui.set_min_width(card_inner_w);
                                    ui.horizontal(|ui| {
                                        draw_mod_thumb(
                                            ui,
                                            thumbs.get(idx).and_then(|o| o.as_ref()),
                                            34.0,
                                            true,
                                        );
                                        ui.vertical(|ui| {
                                            ui.spacing_mut().item_spacing.y = 1.0;
                                            if ui
                                                .selectable_label(
                                                    selected,
                                                    RichText::new(&m.name)
                                                        .strong()
                                                        .color(TEXT_BONE),
                                                )
                                                .clicked()
                                            {
                                                app.selected_dev_mod_idx = Some(idx);
                                            }
                                            ui.label(
                                                RichText::new(format!("{}  ·  v{}", m.id, m.version))
                                                    .monospace()
                                                    .size(10.0)
                                                    .color(SAND_HOVER),
                                            );
                                        });
                                    });
                                });
                            ui.add_space(4.0);
                        }
                    });
            },
            |app, ui| {
                let detail_h = ui.available_height().max(110.0);
                egui::ScrollArea::vertical()
                    .id_salt("dev_mods_detail_scroll")
                    .max_height(detail_h)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        if let Some(sel_idx) = app.selected_dev_mod_idx {
                            if let Some(m) = app.dev_mods.get(sel_idx) {
                                let sel_thumb = thumbs.get(sel_idx).and_then(|o| o.as_ref());
                                ui.horizontal(|ui| {
                                    draw_mod_thumb(ui, sel_thumb, 54.0, true);
                                    ui.add_space(8.0);
                                    ui.vertical(|ui| {
                                        ui.label(
                                            RichText::new(format!("{}   •   v{}", m.name, m.version))
                                                .size(13.0)
                                                .strong()
                                                .color(SAND_BRIGHT),
                                        );
                                        ui.label(
                                            RichText::new(format!("ID: {}  ·  {}", m.id, m.author))
                                                .size(11.0)
                                                .color(TEXT_MUTED),
                                        );
                                    });
                                });
                                ui.add_space(8.0);
                                ui.label(
                                    RichText::new(if m.description.is_empty() {
                                        "No description provided."
                                    } else {
                                        m.description.as_str()
                                    })
                                    .size(12.0)
                                    .color(TEXT_BONE),
                                );
                                ui.add_space(10.0);
                                if ui
                                    .button(
                                        RichText::new(t.btn_load_dev_mod)
                                            .strong()
                                            .color(SAND_BRIGHT),
                                    )
                                    .clicked()
                                {
                                    load_idx = Some(sel_idx);
                                }
                            }
                        } else {
                            ui.label(RichText::new(t.mods_select_hint).color(TEXT_MUTED));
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
            .corner_radius(CornerRadius::same(2))
            .inner_margin(egui::Margin::same(18))
            .show(ui, |ui| {
                ui.set_min_size(Vec2::new(inner_w, inner_h));
                ui.set_max_size(Vec2::new(inner_w, inner_h));
                ui.horizontal(|ui| {
                    draw_inline_icon(ui, 16.0, UiIcon::Folder, SAND_BRIGHT);
                    ui.add_space(6.0);
                    ui.label(
                        RichText::new(t.saves_header)
                            .size(13.0)
                            .strong()
                            .color(SAND_BRIGHT),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.button(t.dock_open_game_dir).clicked() {
                            if let Some(save_dir) = find_pc_save_dir() {
                                open_folder(&save_dir);
                            } else {
                                open_folder(&self.backup_root());
                            }
                        }
                        if ui
                            .add_enabled(!self.busy, egui::Button::new(t.dock_import_save))
                            .clicked()
                        {
                            self.import_saves_zip_dialog();
                        }
                        if ui
                            .add_enabled(!self.busy, egui::Button::new(t.dock_export_save))
                            .clicked()
                        {
                            self.export_saves_zip_dialog();
                        }
                        if ui
                            .add_enabled(
                                !self.busy,
                                egui::Button::new(
                                    RichText::new(t.dock_backup_saves).color(SAND_BRIGHT),
                                ),
                            )
                            .clicked()
                        {
                            self.backup_saves_now();
                        }
                    });
                });
                ui.add_space(4.0);
                ui.label(RichText::new(t.saves_sub).size(11.5).color(TEXT_MUTED));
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
                                                        .size(12.5)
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
                                                    .size(10.0)
                                                    .color(SAND_BASE),
                                                );
                                                ui.label(
                                                    RichText::new(format!(
                                                        "{} file(s) • {} KB",
                                                        entry.file_count, kb
                                                    ))
                                                    .size(11.0)
                                                    .color(TEXT_MUTED),
                                                );
                                            });
                                            if let Some(mods) = &entry.saved_mods {
                                                let mod_ok =
                                                    disabled_ids.is_empty() && missing_count == 0;
                                                ui.horizontal(|ui| {
                                                    draw_inline_icon(
                                                        ui,
                                                        13.0,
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
                                                        RichText::new(summary).size(11.0).color(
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
                                                            RichText::new("Restore")
                                                                .color(SAND_BRIGHT),
                                                        ),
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
                                                    && ui.button("Enable Mods").clicked()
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
            .corner_radius(CornerRadius::same(1))
            .inner_margin(egui::Margin::same(18))
            .show(ui, |ui| {
                ui.set_width((ui.available_width() - 28.0).max(520.0));
                ui.horizontal(|ui| {
                    draw_inline_icon(ui, 16.0, UiIcon::Phone, SAND_BRIGHT);
                    ui.add_space(6.0);
                    ui.label(
                        RichText::new(t.android_header)
                            .size(13.0)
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
                                icon_chip(ui, UiIcon::Pkg, "ModLoader v2", OLIVE_READY);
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

                ui.add_space(14.0);
                ui.horizontal(|ui| {
                    let can_build = !self.busy
                        && Path::new(self.cfg.source_path.trim()).is_file()
                        && (!self.cfg.android_modloader || self.luac_detected.is_some());
                    if ui
                        .add_enabled(
                            can_build,
                            egui::Button::new(
                                RichText::new(t.btn_build_android_apk)
                                    .strong()
                                    .color(SAND_BRIGHT),
                            )
                            .min_size(Vec2::new(190.0, 34.0)),
                        )
                        .clicked()
                    {
                        self.start_android_build_worker();
                    }
                    ui.add_space(10.0);
                    if ui.button(t.btn_open_apk_dir).clicked() {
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
                    .corner_radius(CornerRadius::same(1))
                    .inner_margin(egui::Margin::same(18))
                    .show(ui, |ui| {
                        ui.set_width((ui.available_width() - 28.0).max(520.0));
                        ui.label(
                            RichText::new(t.settings_header)
                                .size(13.0)
                                .strong()
                                .color(SAND_BRIGHT),
                        );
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
                            Some("Blank = prefer standalone DayR.exe (auto-fallback to Solar2D)"),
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

                        ui.add_space(14.0);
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
                    .corner_radius(CornerRadius::same(1))
                    .inner_margin(egui::Margin::same(18))
                    .show(ui, |ui| {
                        ui.set_width((ui.available_width() - 28.0).max(520.0));
                        ui.label(
                            RichText::new(t.app_update_section_title)
                                .size(13.0)
                                .strong()
                                .color(SAND_BRIGHT),
                        );
                        ui.add_space(6.0);
                        ui.separator();
                        ui.add_space(8.0);

                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(format!("Day R Launcher v{APP_VERSION}"))
                                    .size(12.0)
                                    .strong()
                                    .color(TEXT_BONE),
                            );
                            ui.add_space(12.0);
                            ui.label(
                                RichText::new(t.app_update_license_label)
                                    .size(11.5)
                                    .color(TEXT_MUTED),
                            );
                        });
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
                            let check_label = if self.checking_app_update {
                                t.btn_checking_launcher_update
                            } else {
                                t.btn_check_launcher_update
                            };
                            if ui
                                .add_enabled(
                                    !self.checking_app_update && !self.busy,
                                    egui::Button::new(check_label),
                                )
                                .clicked()
                            {
                                self.start_app_update_check(true);
                            }
                            ui.add_space(8.0);
                            if ui.button(t.app_update_open_releases).clicked() {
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
                        self.remote_mods_status = Some(cat.source_note.clone());
                        self.remote_mods_error = None;
                        self.remote_mods = cat.mods;
                        self.selected_remote_mod_idx = if self.remote_mods.is_empty() {
                            None
                        } else {
                            Some(0)
                        };
                        self.spawn_remote_thumb_loader(&self.remote_mods);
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
        while let Ok((url, bytes_opt)) = self.remote_thumb_rx.try_recv() {
            let tex = bytes_opt.and_then(|b| decode_thumbnail_texture(ctx, &url, &b));
            self.mod_thumbs.insert(url, tex);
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
        .corner_radius(CornerRadius::same(2))
        .inner_margin(egui::Margin::symmetric(8, 4))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 5.0;
                draw_inline_icon(ui, 13.0, icon, color);
                ui.label(RichText::new(label).size(11.0).color(color));
            });
        });
}

fn nav_tab_button(
    ui: &mut egui::Ui,
    bar_bottom_y: f32,
    icon: UiIcon,
    label: &str,
    selected: bool,
) -> bool {
    let galley = ui.painter().layout_no_wrap(
        label.to_string(),
        egui::FontId::proportional(12.0),
        TEXT_BONE,
    );
    let w = (galley.size().x + 36.0).max(74.0);
    let resp = ui.allocate_response(Vec2::new(w, 40.0), Sense::click());
    let color = if selected {
        TEXT_BONE
    } else if resp.hovered() {
        SAND_BRIGHT
    } else {
        TEXT_MUTED
    };

    if resp.hovered() && !selected {
        ui.painter()
            .rect_filled(resp.rect.shrink2(Vec2::new(2.0, 6.0)), 2.0, Color32::from_rgb(22, 25, 30));
    }

    let icon_rect = Rect::from_min_size(
        Pos2::new(resp.rect.left() + 9.0, resp.rect.center().y - 7.0),
        Vec2::splat(14.0),
    );
    paint_icon(ui.painter(), icon_rect, icon, if selected { SAND_BRIGHT } else { color });
    ui.painter().text(
        Pos2::new(icon_rect.right() + 6.0, resp.rect.center().y),
        egui::Align2::LEFT_CENTER,
        label,
        egui::FontId::proportional(12.0),
        color,
    );

    if selected {
        let y = bar_bottom_y - 1.5;
        ui.painter().line_segment(
            [
                Pos2::new(resp.rect.left() + 6.0, y),
                Pos2::new(resp.rect.right() - 6.0, y),
            ],
            Stroke::new(2.0, SAND_HOVER),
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
    let resp = ui.allocate_response(Vec2::new(62.0, 24.0), Sense::click());
    let bg = if active {
        Color32::from_rgb(34, 38, 46)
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
        CornerRadius::same(2),
        bg,
        Stroke::new(1.0, border),
        egui::StrokeKind::Inside,
    );
    let icon_rect = Rect::from_min_size(
        Pos2::new(resp.rect.left() + 7.0, resp.rect.center().y - 6.5),
        Vec2::splat(13.0),
    );
    paint_icon(ui.painter(), icon_rect, icon, fg);
    ui.painter().text(
        Pos2::new(icon_rect.right() + 5.0, resp.rect.center().y),
        egui::Align2::LEFT_CENTER,
        label,
        egui::FontId::proportional(10.5),
        fg,
    );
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
        CornerRadius::same(2),
        bg,
        Stroke::new(1.0, border),
        egui::StrokeKind::Inside,
    );
    let icon_rect = Rect::from_min_size(
        Pos2::new(resp.rect.left() + 10.0, resp.rect.center().y - 7.0),
        Vec2::splat(14.0),
    );
    paint_icon(ui.painter(), icon_rect, icon, fg);
    ui.painter().text(
        Pos2::new(icon_rect.right() + 7.0, resp.rect.center().y),
        egui::Align2::LEFT_CENTER,
        label,
        egui::FontId::proportional(12.0),
        fg,
    );
    resp
}

fn meta_kv(ui: &mut egui::Ui, key: &str, val: &str, val_color: Color32) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 5.0;
        ui.label(RichText::new(key).size(11.5).color(TEXT_DIM));
        ui.label(RichText::new(val).size(11.5).strong().color(val_color));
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
        && a.caps_iap == b.caps_iap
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
) -> egui::Response {
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let resp = ui.allocate_response(Vec2::new(238.0, 54.0), sense);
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
            TEXT_MUTED,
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
        CornerRadius::same(2),
        Stroke::new(1.0, border_c),
        egui::StrokeKind::Inside,
    );

    if enabled && !in_game {
        ui.painter().line_segment(
            [
                Pos2::new(rect.left() + 1.0, rect.top() + 1.0),
                Pos2::new(rect.right() - 1.0, rect.top() + 1.0),
            ],
            Stroke::new(1.0, Color32::from_rgba_unmultiplied(255, 244, 214, 110)),
        );
    }

    let font_size = if label.len() > 10 { 17.5 } else { 20.5 };
    if enabled && !in_game {
        let galley = ui.painter().layout_no_wrap(
            label.to_string(),
            egui::FontId::proportional(font_size),
            text_c,
        );
        let total_w = 18.0 + 10.0 + galley.size().x;
        let start_x = rect.center().x - total_w * 0.5;
        let icon_rect = Rect::from_min_size(
            Pos2::new(start_x, rect.center().y - 9.0),
            Vec2::splat(18.0),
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
            Vec2::new(165.0, 24.0),
            Layout::left_to_right(Align::Center),
            |ui| {
                ui.label(RichText::new(label).color(TEXT_BONE));
            },
        );
        let input_w = (ui.available_width() - 92.0).max(260.0);
        let mut edit = egui::TextEdit::singleline(value);
        if let Some(h) = hint {
            edit = edit.hint_text(h);
        }
        ui.add_sized([input_w, 24.0], edit);
        if ui
            .add_sized([82.0, 24.0], egui::Button::new("Browse..."))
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
        .with_inner_size([1100.0, 680.0])
        .with_min_inner_size([720.0, 520.0]);
    if let Some(icon) = load_window_icon(&base_dir) {
        viewport = viewport.with_icon(Arc::new(icon));
    }
    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };
    eframe::run_native(
        "Day R Launcher",
        options,
        Box::new(|cc| Ok(Box::new(LauncherApp::new(cc)))),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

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
}
