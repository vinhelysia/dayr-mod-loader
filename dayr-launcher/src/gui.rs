#![cfg_attr(all(not(debug_assertions), target_os = "windows"), windows_subsystem = "windows")]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Child, Command};
use std::sync::mpsc::{self, Receiver};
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
    discover_mods, import_mod_archive_or_json, write_mod_index, DiscoveredMod, ModKind,
};
use dayr_launcher::i18n::{ui_text, Lang};
use dayr_launcher::patches::{PatchConfig, PatchTarget};
use dayr_launcher::updater::{
    backup_pc_saves, check_google_play_version, detect_version_from_source,
    export_pc_saves_zip_with_mods, find_newer_local_packages, find_pc_save_dir,
    import_pc_saves_zip, prepare_pc_runtime, read_installed_version, read_save_zip_meta,
    RemoteVersionCheck, SavedModRef,
};
use dayr_launcher::{android, installer, runtime};

const BG_OBSIDIAN: Color32 = Color32::from_rgb(10, 11, 13);
const BG_BAR: Color32 = Color32::from_rgba_premultiplied(9, 10, 12, 242);
const BG_RAIL: Color32 = Color32::from_rgba_premultiplied(9, 10, 12, 236);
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
    Patches,
    Mods,
    Android,
    Settings,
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
    show_logs: bool,

    installed_version: String,
    source_version: Option<String>,
    save_dir_present: bool,
    modloader_ready: bool,
    luac_detected: Option<PathBuf>,
    update_status: Option<UpdateStatusSummary>,
    update_rx: Option<Receiver<UpdateStatusSummary>>,
    checking_updates: bool,

    worker_rx: Option<Receiver<WorkerEvent>>,
    busy: bool,
    auto_launch_after_worker: bool,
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
            show_logs: false,
            installed_version: "unknown".to_string(),
            source_version: None,
            save_dir_present: false,
            modloader_ready: false,
            luac_detected: None,
            update_status: None,
            update_rx: None,
            checking_updates: false,
            worker_rx: None,
            busy: false,
            auto_launch_after_worker: false,
            progress: 0.0,
            status_line: "Ready for deployment.".to_string(),
            logs: Vec::new(),
            detected_solar2d: None,
            native_exe: None,
            game_ready: false,
            running_child: None,
            running_pid: None,
        };
        app.refresh_state(&cc.egui_ctx);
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
        self.refresh_mods();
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
        let default_name = format!("dayr_pc_save_{}.zip", self.installed_version);
        if let Some(out_zip) = rfd::FileDialog::new()
            .add_filter("Day R Save Archive", &["zip"])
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
                Ok(n) => self.log(format!(
                    "Exported {n} PC save file(s) ({} active mod tag(s)) -> {}",
                    active_mods.len(),
                    out_zip.display()
                )),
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
        if let Ok(Some(req_mods)) = read_save_zip_meta(&in_zip) {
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
        let rt_dir = PathBuf::from(&self.cfg.runtime_dir);
        let backup_root = rt_dir
            .parent()
            .map(|p| p.to_path_buf())
            .unwrap_or_else(|| self.base_dir.clone())
            .join("save-backups");
        match import_pc_saves_zip(&in_zip, &save_dir, &backup_root) {
            Ok((n, bdir)) => {
                self.save_dir_present = true;
                let bk_msg = bdir
                    .map(|p| format!(" (previous save backed up to {})", p.display()))
                    .unwrap_or_default();
                self.log(format!("Imported {n} save file(s) from {}{bk_msg}.", in_zip.display()));
            }
            Err(e) => self.log(format!("ERROR importing save zip: {e:#}")),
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
        let rt_dir = PathBuf::from(&self.cfg.runtime_dir);
        let backup_root = rt_dir
            .parent()
            .map(|p| p.to_path_buf())
            .unwrap_or_else(|| self.base_dir.clone())
            .join("save-backups");
        match backup_pc_saves(&backup_root, &self.installed_version) {
            Ok(Some((dir, n))) => {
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
            .exact_height(38.0)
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
                    ui.add_space(14.0);
                    if let Some(tex) = &self.icon_tex {
                        ui.add(egui::Image::new((tex.id(), Vec2::splat(20.0))));
                        ui.add_space(8.0);
                    }
                    ui.label(
                        RichText::new("DAY R LAUNCHER")
                            .size(11.5)
                            .strong()
                            .color(TEXT_MUTED),
                    );
                    ui.add_space(22.0);

                    let t = ui_text(self.cfg.language);
                    for (tab, label) in [
                        (NavTab::Game, t.nav_game),
                        (NavTab::Patches, t.nav_patches),
                        (NavTab::Mods, t.nav_mods),
                        (NavTab::Android, t.nav_android),
                        (NavTab::Settings, t.nav_settings),
                    ] {
                        let selected = self.active_tab == tab;
                        let resp = ui.add_sized(
                            [82.0, 36.0],
                            egui::Button::new(
                                RichText::new(label)
                                    .size(12.5)
                                    .strong()
                                    .color(if selected {
                                        TEXT_BONE
                                    } else {
                                        TEXT_MUTED
                                    }),
                            )
                            .fill(Color32::TRANSPARENT)
                            .stroke(Stroke::NONE),
                        );
                        if resp.hovered() && !selected {
                            ui.painter().text(
                                resp.rect.center(),
                                egui::Align2::CENTER_CENTER,
                                label,
                                egui::FontId::proportional(12.5),
                                SAND_BRIGHT,
                            );
                        }
                        if selected {
                            let y = bar_rect.bottom() - 1.5;
                            ui.painter().line_segment(
                                [
                                    Pos2::new(resp.rect.left() + 8.0, y),
                                    Pos2::new(resp.rect.right() - 8.0, y),
                                ],
                                Stroke::new(2.0, SAND_HOVER),
                            );
                        }
                        if resp.clicked() {
                            self.active_tab = tab;
                        }
                        ui.add_space(2.0);
                    }

                    let rem_w = (ui.available_width() - 210.0).max(0.0);
                    let (_drag_rect, drag_resp) =
                        ui.allocate_exact_size(Vec2::new(rem_w, 36.0), Sense::click_and_drag());
                    if drag_resp.drag_started() {
                        ctx.send_viewport_cmd(ViewportCommand::StartDrag);
                    }
                    if drag_resp.double_clicked() {
                        let is_max = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
                        ctx.send_viewport_cmd(ViewportCommand::Maximized(!is_max));
                    }

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let close_btn = ui.allocate_response(Vec2::new(38.0, 38.0), Sense::click());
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

                        let min_btn = ui.allocate_response(Vec2::new(36.0, 38.0), Sense::click());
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
                                .min_size(Vec2::new(56.0, 22.0)),
                            )
                            .clicked()
                        {
                            self.cfg.language = match self.cfg.language {
                                Lang::En => Lang::Vi,
                                Lang::Vi => Lang::En,
                            };
                            self.save_config();
                        }

                        ui.add_space(10.0);
                        let t = ui_text(self.cfg.language);
                        ui.label(
                            RichText::new(if self.cfg.premium {
                                t.offline_premium
                            } else {
                                t.offline_standard
                            })
                            .size(10.5)
                            .color(SAND_BASE),
                        );
                    });
                });
            });
    }

    fn draw_left_rail(&mut self, ctx: &egui::Context) {
        egui::SidePanel::left("game_rail")
            .exact_width(64.0)
            .resizable(false)
            .frame(
                egui::Frame::new()
                    .fill(BG_RAIL)
                    .stroke(Stroke::NONE)
                    .inner_margin(egui::Margin::symmetric(10, 12)),
            )
            .show(ctx, |ui| {
                let rail_rect = ui.max_rect();
                ui.painter().line_segment(
                    [
                        Pos2::new(rail_rect.right(), rail_rect.top()),
                        Pos2::new(rail_rect.right(), rail_rect.bottom()),
                    ],
                    Stroke::new(1.0, BORDER_SUBTLE),
                );

                ui.vertical_centered(|ui| {
                    let tile_resp = ui.allocate_response(Vec2::splat(44.0), Sense::click());
                    let active_bg = if self.active_tab == NavTab::Game {
                        Color32::from_rgb(30, 33, 38)
                    } else {
                        Color32::from_rgb(20, 22, 26)
                    };
                    ui.painter().rect(
                        tile_resp.rect,
                        CornerRadius::same(2),
                        active_bg,
                        Stroke::new(
                            1.0,
                            if tile_resp.hovered() || self.active_tab == NavTab::Game {
                                SAND_BASE
                            } else {
                                BORDER_STEEL
                            },
                        ),
                        egui::StrokeKind::Inside,
                    );
                    if let Some(tex) = &self.icon_tex {
                        ui.painter().image(
                            tex.id(),
                            tile_resp.rect.shrink(4.0),
                            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                            Color32::WHITE,
                        );
                    }
                    if self.active_tab == NavTab::Game {
                        ui.painter().rect_filled(
                            Rect::from_min_max(
                                Pos2::new(rail_rect.left(), tile_resp.rect.top() + 4.0),
                                Pos2::new(rail_rect.left() + 3.0, tile_resp.rect.bottom() - 4.0),
                            ),
                            0.0,
                            SAND_HOVER,
                        );
                    }
                    if tile_resp
                        .on_hover_text("Day R Survival (PC Standalone)")
                        .clicked()
                    {
                        self.active_tab = NavTab::Game;
                    }

                    ui.add_space(10.0);
                    if rail_util_button(
                        ui,
                        "APK",
                        "Android APK Builder & ModPack",
                        self.active_tab == NavTab::Android,
                    )
                    .clicked()
                    {
                        self.active_tab = NavTab::Android;
                    }

                    ui.add_space(10.0);
                    ui.separator();

                    let bottom_pad = (ui.available_height() - 126.0).max(12.0);
                    ui.add_space(bottom_pad);

                    if rail_util_button(ui, "DIR", "Open pc-runtime folder", false).clicked() {
                        open_folder(&PathBuf::from(&self.cfg.runtime_dir));
                    }
                    ui.add_space(6.0);
                    if rail_util_button(ui, "MOD", "Open Resources/mods folder", false).clicked() {
                        let rt = PathBuf::from(&self.cfg.runtime_dir);
                        open_folder(&runtime::resource_dir_for(&rt).join("mods"));
                    }
                    ui.add_space(6.0);
                    if rail_util_button(
                        ui,
                        "LOG",
                        "Toggle activity & crash log viewer",
                        self.show_logs,
                    )
                    .clicked()
                    {
                        self.show_logs = !self.show_logs;
                    }
                });
            });
    }

    fn draw_bottom_dock(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::bottom("action_dock")
            .exact_height(96.0)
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

                ui.horizontal_centered(|ui| {
                    ui.vertical(|ui| {
                        ui.set_width((ui.available_width() - 252.0).max(320.0));
                        ui.add_space(3.0);

                        ui.horizontal(|ui| {
                            meta_kv(
                                ui,
                                "EDITION:",
                                if self.cfg.premium {
                                    "Offline Premium + Extra"
                                } else {
                                    "Offline Standard"
                                },
                                TEXT_BONE,
                            );
                            ui.add_space(16.0);
                            meta_kv(ui, "VERSION:", &self.installed_version, TEXT_BONE);
                            ui.add_space(16.0);
                            let (rt_text, rt_col) = if self.native_exe.is_some() {
                                ("Native Win32 (DayR.exe)", OLIVE_READY)
                            } else if self.detected_solar2d.is_some() {
                                ("Solar2D Desktop", SAND_BRIGHT)
                            } else {
                                ("Engine Missing", RUST_WARN)
                            };
                            meta_kv(ui, "RUNTIME:", rt_text, rt_col);
                        });

                        ui.add_space(8.0);

                        let t = ui_text(self.cfg.language);
                        ui.horizontal(|ui| {
                            if dock_action_link(
                                ui,
                                if self.checking_updates {
                                    t.dock_checking_updates
                                } else {
                                    t.dock_check_updates
                                },
                                !self.checking_updates && !self.busy,
                            ) {
                                self.start_update_check();
                            }
                            dock_sep(ui);
                            if dock_action_link(ui, t.dock_update_verify, !self.busy) {
                                self.start_prepare_worker(None, false);
                            }
                            dock_sep(ui);
                            if dock_action_link(ui, t.dock_backup_saves, !self.busy) {
                                self.backup_saves_now();
                            }
                            dock_sep(ui);
                            if dock_action_link(ui, t.dock_export_save, !self.busy) {
                                self.export_saves_zip_dialog();
                            }
                            dock_sep(ui);
                            if dock_action_link(ui, t.dock_import_save, !self.busy) {
                                self.import_saves_zip_dialog();
                            }
                            dock_sep(ui);
                            if dock_action_link(ui, t.dock_open_game_dir, true) {
                                open_folder(&PathBuf::from(&self.cfg.runtime_dir));
                            }
                            if self.detected_solar2d.is_none() && self.native_exe.is_none() {
                                dock_sep(ui);
                                if dock_action_link(
                                    ui,
                                    &format!("{} {}", t.dock_install_solar2d, installer::SOLAR2D_VERSION),
                                    !self.busy,
                                ) {
                                    self.start_solar2d_install_worker();
                                }
                            }
                        });

                        ui.add_space(6.0);
                        ui.label(
                            RichText::new(&self.status_line)
                                .size(11.5)
                                .color(if self.status_line.starts_with("ERROR:") {
                                    RUST_WARN
                                } else {
                                    TEXT_MUTED
                                }),
                        );
                    });

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let t = ui_text(self.cfg.language);
                        let in_game = self.is_in_game();
                        let has_engine =
                            self.native_exe.is_some() || self.detected_solar2d.is_some();
                        let has_source = Path::new(self.cfg.source_path.trim()).is_file();
                        let can_install_play = !self.busy && !self.game_ready && has_source;

                        let (cta_text, cta_enabled, action_mode) = if self.busy {
                            (t.btn_working, false, 0u8)
                        } else if in_game {
                            (t.btn_in_game, false, 0u8)
                        } else if self.game_ready && has_engine {
                            (t.btn_play, true, 1u8)
                        } else if can_install_play {
                            (t.btn_install_and_play, true, 2u8)
                        } else {
                            (t.btn_setup, false, 0u8)
                        };

                        if tactical_play_button(ui, cta_text, cta_enabled, in_game).clicked()
                            && cta_enabled
                        {
                            match action_mode {
                                1 => self.launch_game(),
                                2 => self.start_one_click_setup_worker(),
                                _ => {}
                            }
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
                        let mut active_items = Vec::new();
                        if self.cfg.desktop_mode {
                            active_items.push("Desktop Controls".to_string());
                        }
                        if self.cfg.enable_caps {
                            active_items.push(format!("Caps {}", self.cfg.caps_value));
                        }
                        if self.cfg.premium {
                            active_items.push("Premium + Extra".to_string());
                        }
                        if self.cfg.grant_belaz {
                            active_items.push("BelAZ".to_string());
                        }
                        if self.cfg.unbreakable_belaz {
                            active_items.push("No-Wear BelAZ".to_string());
                        }
                        let patch_summary = if active_items.is_empty() {
                            t.vanilla_label.to_string()
                        } else {
                            active_items.join("  •  ")
                        };

                        ui.label(
                            RichText::new(t.active_cfg_label)
                                .size(11.0)
                                .strong()
                                .color(SAND_BASE),
                        );
                        ui.add_space(3.0);
                        ui.label(RichText::new(patch_summary).size(11.5).color(TEXT_BONE));
                        ui.add_space(4.0);
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(format!(
                                    "Mods: {enabled_mods} active   •   ModLoader: {}   •   Saves: {}",
                                    if self.modloader_ready { "v2" } else { "rebuild" },
                                    if self.save_dir_present { "Found" } else { "New" }
                                ))
                                .size(11.5)
                                .color(TEXT_MUTED),
                            );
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
        ui.add_space(14.0);
        egui::Frame::new()
            .fill(BG_PANEL_GLASS)
            .stroke(Stroke::new(1.0, BORDER_STEEL))
            .corner_radius(CornerRadius::same(1))
            .inner_margin(egui::Margin::same(18))
            .show(ui, |ui| {
                ui.set_width((ui.available_width() - 28.0).max(520.0));
                ui.label(
                    RichText::new(t.patches_header)
                        .size(13.0)
                        .strong()
                        .color(SAND_BRIGHT),
                );
                ui.add_space(6.0);
                ui.separator();
                ui.add_space(10.0);

                ui.checkbox(&mut self.cfg.desktop_mode, t.patch_desktop);
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    ui.checkbox(&mut self.cfg.enable_caps, t.patch_caps);
                    ui.add_enabled(
                        self.cfg.enable_caps,
                        egui::TextEdit::singleline(&mut self.cfg.caps_value).desired_width(140.0),
                    );
                });
                ui.add_space(4.0);
                ui.checkbox(&mut self.cfg.premium, t.patch_premium);
                ui.add_space(4.0);
                ui.checkbox(&mut self.cfg.shop_bypass, t.patch_shop_bypass);
                ui.add_space(4.0);
                ui.checkbox(&mut self.cfg.grant_belaz, t.patch_grant_belaz);
                ui.add_space(4.0);
                ui.checkbox(&mut self.cfg.unbreakable_belaz, t.patch_unbreakable_belaz);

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
                            .min_size(Vec2::new(185.0, 32.0)),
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
                                .min_size(Vec2::new(195.0, 32.0)),
                        )
                        .clicked()
                    {
                        self.start_prepare_worker(None, false);
                    }
                });
            });
    }

    fn ui_mods_tab(&mut self, ui: &mut egui::Ui) {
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
                    ui.label(
                        RichText::new(t.mods_header)
                            .size(13.0)
                            .strong()
                            .color(SAND_BRIGHT),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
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
                    });
                });
                ui.add_space(6.0);
                ui.separator();
                ui.add_space(10.0);

                if self.mods.is_empty() {
                    ui.label(RichText::new(t.mods_empty).color(TEXT_MUTED));
                    return;
                }

                let avail_w = ui.available_width();
                let left_w = (avail_w * 0.45).clamp(260.0, 390.0);
                let mut toggle_idx: Option<usize> = None;

                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.set_width(left_w);
                        ui.label(RichText::new(t.mods_discovered).size(11.0).color(SAND_BASE));
                        ui.add_space(4.0);
                        egui::ScrollArea::vertical()
                            .id_salt("mods_list_scroll")
                            .max_height(320.0)
                            .show(ui, |ui| {
                                for (idx, m) in self.mods.iter().enumerate() {
                                    let selected = self.selected_mod_idx == Some(idx);
                                    let kind_tag = match m.kind {
                                        ModKind::FolderLua => "[LUA]",
                                        ModKind::FlatJson => "[JSON]",
                                    };
                                    ui.horizontal(|ui| {
                                        let mut checked = m.enabled;
                                        if ui.checkbox(&mut checked, "").changed() {
                                            toggle_idx = Some(idx);
                                        }
                                        ui.label(
                                            RichText::new(kind_tag)
                                                .monospace()
                                                .size(10.5)
                                                .color(if m.enabled { SAND_HOVER } else { TEXT_DIM }),
                                        );
                                        if ui
                                            .selectable_label(
                                                selected,
                                                RichText::new(&m.name).color(if m.enabled {
                                                    TEXT_BONE
                                                } else {
                                                    TEXT_MUTED
                                                }),
                                            )
                                            .clicked()
                                        {
                                            self.selected_mod_idx = Some(idx);
                                        }
                                    });
                                }
                            });
                    });

                    ui.separator();

                    ui.vertical(|ui| {
                        if let Some(m) = self.selected_mod_idx.and_then(|i| self.mods.get(i)) {
                            ui.label(
                                RichText::new(format!(
                                    "{}   •   v{}   •   by {}",
                                    m.name, m.version, m.author
                                ))
                                .size(11.5)
                                .strong()
                                .color(SAND_BRIGHT),
                            );
                            if !m.description.is_empty() {
                                ui.label(RichText::new(&m.description).size(11.0).color(TEXT_MUTED));
                            }
                            ui.add_space(4.0);
                            egui::ScrollArea::vertical()
                                .id_salt("mods_preview_scroll")
                                .max_height(290.0)
                                .show(ui, |ui| {
                                    ui.label(
                                        RichText::new(&m.preview)
                                            .monospace()
                                            .size(11.0)
                                            .color(TEXT_MUTED),
                                    );
                                });
                        } else {
                            ui.label(RichText::new(t.mods_select_hint).color(TEXT_MUTED));
                        }
                    });
                });

                if let Some(idx) = toggle_idx {
                    self.toggle_mod(idx);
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
                ui.label(
                    RichText::new(t.android_header)
                        .size(13.0)
                        .strong()
                        .color(SAND_BRIGHT),
                );
                ui.add_space(6.0);
                ui.separator();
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

                if settings_path_row(ui, t.settings_src_pkg, &mut self.cfg.source_path, None) {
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

                if settings_path_row(ui, t.settings_runtime_dir, &mut self.cfg.runtime_dir, None) {
                    if let Some(p) = rfd::FileDialog::new().pick_folder() {
                        self.cfg.runtime_dir = p.display().to_string();
                        self.textures_loaded = false;
                        self.save_config();
                        self.refresh_state(ctx);
                    }
                }
                ui.add_space(8.0);

                if settings_path_row(ui, t.settings_solar2d_dir, &mut self.cfg.solar2d_dir, None) {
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
                if ui.checkbox(&mut self.cfg.no_console, t.settings_no_console).changed() {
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
                match res {
                    Ok(ok_msg) => {
                        self.progress = 1.0;
                        self.log(ok_msg);
                        self.refresh_state(ctx);
                        if auto_launch {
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
        self.draw_left_rail(ctx);
        self.draw_bottom_dock(ctx);

        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(Color32::TRANSPARENT)
                    .inner_margin(egui::Margin::symmetric(18, 12)),
            )
            .show(ctx, |ui| match self.active_tab {
                NavTab::Game => self.ui_game_tab(ui, ctx),
                NavTab::Patches => self.ui_patches_tab(ui),
                NavTab::Mods => self.ui_mods_tab(ui),
                NavTab::Android => self.ui_android_tab(ui),
                NavTab::Settings => self.ui_settings_tab(ui, ctx),
            });
    }
}

fn meta_kv(ui: &mut egui::Ui, key: &str, val: &str, val_color: Color32) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 5.0;
        ui.label(RichText::new(key).size(11.5).color(TEXT_DIM));
        ui.label(RichText::new(val).size(11.5).strong().color(val_color));
    });
}

fn dock_sep(ui: &mut egui::Ui) {
    ui.add_space(5.0);
    ui.label(RichText::new("|").size(11.5).color(BORDER_STEEL));
    ui.add_space(5.0);
}

fn dock_action_link(ui: &mut egui::Ui, label: &str, enabled: bool) -> bool {
    let resp = ui.add_enabled(
        enabled,
        egui::Button::new(
            RichText::new(label)
                .size(12.0)
                .color(if enabled { SAND_BASE } else { TEXT_DIM }),
        )
        .fill(Color32::TRANSPARENT)
        .stroke(Stroke::NONE)
        .frame(false),
    );
    if enabled && resp.hovered() {
        ui.painter().text(
            resp.rect.center(),
            egui::Align2::CENTER_CENTER,
            label,
            egui::FontId::proportional(12.0),
            SAND_BRIGHT,
        );
    }
    resp.clicked()
}

fn rail_util_button(
    ui: &mut egui::Ui,
    tag: &str,
    tooltip: &str,
    active: bool,
) -> egui::Response {
    let resp = ui.allocate_response(Vec2::new(42.0, 32.0), Sense::click());
    let bg = if active {
        Color32::from_rgb(34, 38, 44)
    } else if resp.hovered() {
        Color32::from_rgb(28, 31, 37)
    } else {
        Color32::from_rgb(18, 20, 24)
    };
    let border = if active || resp.hovered() {
        SAND_BASE
    } else {
        BORDER_STEEL
    };
    ui.painter().rect(
        resp.rect,
        CornerRadius::same(1),
        bg,
        Stroke::new(1.0, border),
        egui::StrokeKind::Inside,
    );
    ui.painter().text(
        resp.rect.center(),
        egui::Align2::CENTER_CENTER,
        tag,
        egui::FontId::proportional(11.0),
        if active || resp.hovered() {
            SAND_BRIGHT
        } else {
            TEXT_MUTED
        },
    );
    resp.on_hover_text(tooltip)
}

fn tactical_play_button(
    ui: &mut egui::Ui,
    label: &str,
    enabled: bool,
    in_game: bool,
) -> egui::Response {
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let resp = ui.allocate_response(Vec2::new(224.0, 54.0), sense);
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
    } else if resp.hovered() {
        (SAND_BRIGHT, SAND_BASE, SAND_BRIGHT, BG_OBSIDIAN)
    } else {
        (SAND_HOVER, SAND_DARK, Color32::from_rgb(198, 178, 140), BG_OBSIDIAN)
    };

    add_quad_gradient(&ui.painter(), rect, top_c, top_c, bot_c, bot_c);
    ui.painter().rect_stroke(
        rect,
        CornerRadius::same(1),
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

    ui.painter().text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        label,
        egui::FontId::proportional(21.0),
        text_c,
    );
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
        .with_inner_size([1080.0, 660.0])
        .with_min_inner_size([920.0, 580.0]);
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
