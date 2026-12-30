#![windows_subsystem = "windows"]
use chrono::{Datelike, Local};
use eframe::egui::*;
use serde_json::{json, Value};
use std::{
    fs,
    path::{Path, PathBuf},
    process::{Child, Command},
    time::{Duration, Instant},
};
mod app_icons;
mod art;
mod bar;
mod desktop;
mod displays;
mod icon_editor;
mod icon_motion;
mod island;
mod launch;
mod media;
mod online;
mod packs;
mod rgb;
mod steam;
mod studio;
mod system;
mod themes;
mod transparency;
mod tray;
mod video;
mod wall;
mod weather;
mod widgets;
mod workshop;
mod workspace;
const MINT: Color32 = Color32::from_rgb(125, 233, 212);
const VIOLET: Color32 = Color32::from_rgb(197, 175, 255);
const BG: Color32 = Color32::from_rgb(14, 16, 27);
const CARD: Color32 = Color32::from_rgb(26, 30, 48);
fn txt(v: &Value) -> &str {
    v.as_str().unwrap_or("")
}
fn hex(s: &str) -> Vec<u8> {
    s.as_bytes()
        .chunks_exact(2)
        .filter_map(|b| u8::from_str_radix(std::str::from_utf8(b).ok()?, 16).ok())
        .collect()
}
fn base() -> PathBuf {
    std::env::current_exe()
        .unwrap()
        .parent()
        .unwrap()
        .to_path_buf()
}
fn prefs() -> PathBuf {
    PathBuf::from(std::env::var_os("APPDATA").unwrap()).join("SpectrumDesktop")
}
fn load(name: &str) -> Value {
    fs::read_to_string(prefs().join(name))
        .ok()
        .and_then(|s| serde_json::from_str(s.trim_start_matches('\u{feff}')).ok())
        .unwrap_or_else(|| json!({}))
}
fn save(name: &str, data: &Value) -> Result<(), String> {
    let path = prefs().join(name);
    let temp = path.with_extension(format!("{}.tmp", std::process::id()));
    fs::create_dir_all(prefs())
        .and_then(|_| fs::write(&temp, serde_json::to_vec_pretty(data)?))
        .and_then(|_| fs::rename(temp, path))
        .map_err(|e| e.to_string())
}
fn image_file(ctx: &Context, file: &Path) -> Option<TextureHandle> {
    let img = image::open(file).ok()?.into_rgba8();
    Some(ctx.load_texture(
        file.to_string_lossy(),
        ColorImage::from_rgba_unmultiplied([img.width() as usize, img.height() as usize], &img),
        TextureOptions::LINEAR,
    ))
}
fn main() {
    if let Err(e) = run() {
        let _ = fs::write(prefs().join("rust-error.txt"), e);
    }
}
fn run() -> Result<(), String> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let arg = args.first().map(String::as_str).unwrap_or("");
    if arg == "--tray" {
        return tray::run();
    }
    if arg == "--autostart"
        || !matches!(
            arg,
            "--wallpaper" | "--overlay" | "--screen" | "--card" | "--test"
        )
    {
        if let Err(e) = tray::ensure() {
            let _ = fs::write(prefs().join("tray-error.txt"), e);
        }
    }
    if arg == "--autostart" {
        if !system::window("", "Спектр").is_null() {
            return Ok(());
        }
        let settings = load("settings.json");
        if !settings.is_object() {
            return Err("Не удалось прочитать настройки".into());
        }
        if settings["rgb_sync"] == true {
            let _ = rgb::sync(&settings, true);
        }
        let walls = wall::sync(&settings, false);
        let effects = art::start_background(&settings);
        let cursors = studio::restore_pointer(&settings);
        return walls.and(effects).and(cursors);
    }
    if arg == "--wallpaper" {
        return wall::run_background().map_err(|e| e.to_string());
    }
    let overlay = arg == "--overlay";
    let _icon_lock = if overlay {
        let Some(lock) = art::acquire(args.get(2).map(String::as_str).unwrap_or(""))
            .map_err(|e| e.to_string())?
        else {
            return Ok(());
        };
        Some(lock)
    } else {
        None
    };
    let full = matches!(arg, "--card" | "--screen");
    let parent = args.get(1).and_then(|v| v.parse().ok()).unwrap_or(0);
    let name = if arg == "--launch" {
        "Спектр · Приложения"
    } else if overlay {
        "Spectrum Overlay"
    } else if full {
        "Спектр — Заставка"
    } else if arg == "--test" {
        "Проверка Rust"
    } else {
        "Спектр"
    };
    let mut viewport = ViewportBuilder::default()
        .with_title(name)
        .with_inner_size([1130., 790.])
        .with_min_inner_size([760., 520.]);
    if overlay || full {
        let (w, h, _) = system::screen();
        viewport = ViewportBuilder::default()
            .with_title(name)
            .with_position([0., 0.])
            .with_inner_size([w as f32, h as f32])
            .with_decorations(false)
            .with_always_on_top()
            .with_taskbar(false)
            .with_transparent(overlay)
            .with_mouse_passthrough(overlay)
            .with_active(!overlay)
            .with_fullscreen(full);
    } else {
        let running = system::window("", name);
        if !running.is_null() && arg != "--test" {
            unsafe {
                windows_sys::Win32::UI::WindowsAndMessaging::ShowWindow(running, 9);
                windows_sys::Win32::UI::WindowsAndMessaging::SetForegroundWindow(running);
            }
            return Ok(());
        }
        if let Ok(img) = image::load_from_memory(include_bytes!("../spectrum.png")) {
            let img = img.into_rgba8();
            viewport = viewport.with_icon(IconData {
                width: img.width(),
                height: img.height(),
                rgba: img.into_raw(),
            })
        }
    }
    let opts = eframe::NativeOptions {
        viewport,
        persist_window: !overlay && !full && arg != "--test",
        ..Default::default()
    };
    eframe::run_native(
        name,
        opts,
        Box::new(move |cc| {
            let ctx = &cc.egui_ctx;
            let mut fonts = FontDefinitions::default();
            if let Ok(bytes) = fs::read(r"C:\Windows\Fonts\segoeui.ttf") {
                fonts
                    .font_data
                    .insert("segoe".into(), FontData::from_owned(bytes).into());
                fonts
                    .families
                    .get_mut(&FontFamily::Proportional)
                    .unwrap()
                    .insert(0, "segoe".into());
            }
            ctx.set_fonts(fonts);
            ctx.style_mut(|s| {
                s.visuals = Visuals::dark();
                s.visuals.panel_fill = BG;
                s.visuals.window_fill = CARD;
                s.visuals.widgets.inactive.bg_fill = Color32::from_rgb(45, 50, 78);
                s.visuals.widgets.hovered.bg_fill = Color32::from_rgb(69, 63, 105);
                s.visuals.widgets.inactive.weak_bg_fill = Color32::from_rgb(42, 48, 72);
                s.visuals.widgets.hovered.weak_bg_fill = Color32::from_rgb(67, 63, 104);
                s.visuals.widgets.active.weak_bg_fill = Color32::from_rgb(83, 75, 136);
                s.visuals.extreme_bg_color = Color32::from_rgb(14, 17, 31);
                for widget in [
                    &mut s.visuals.widgets.inactive,
                    &mut s.visuals.widgets.active,
                    &mut s.visuals.widgets.hovered,
                ] {
                    widget.corner_radius = CornerRadius::same(9);
                }
                s.visuals.selection.bg_fill = Color32::from_rgb(78, 61, 126);
                s.visuals.override_text_color = Some(Color32::from_rgb(236, 239, 255));
                s.spacing.item_spacing = vec2(10., 10.);
                s.spacing.button_padding = vec2(13., 8.);
                for style in [TextStyle::Button, TextStyle::Body] {
                    s.text_styles.insert(style, FontId::proportional(16.));
                }
            });
            if arg == "--launch" {
                Ok(Box::new(launch::Panel::default()) as Box<dyn eframe::App>)
            } else if overlay || full {
                Ok(Box::new(art::Show::new(ctx, arg, parent)) as Box<dyn eframe::App>)
            } else {
                Ok(Box::new(studio::Studio::new(ctx, arg)))
            }
        }),
    )
    .map_err(|e| e.to_string())
}
