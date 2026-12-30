use super::*;
use std::collections::HashMap;
use windows::{
    core::{HSTRING, VARIANT},
    Win32::{
        Foundation::{HWND, RECT},
        Graphics::Gdi::DeleteObject,
        System::Com::*,
        UI::{
            Accessibility::*,
            Shell::{ExtractIconExW, IShellItem, SHCreateItemFromParsingName},
            WindowsAndMessaging::{DestroyIcon, GetIconInfo, HICON, ICONINFO},
        },
    },
};
type Slot = (String, RECT);
unsafe fn buttons(u: &IUIAutomation) -> windows::core::Result<Vec<Slot>> {
    let hwnd = HWND(system::window("Shell_TrayWnd", ""));
    if hwnd.0.is_null() {
        return Ok(vec![]);
    }
    let root = u.ElementFromHandle(hwnd)?;
    let condition = u.CreatePropertyCondition(
        UIA_ControlTypePropertyId,
        &VARIANT::from(UIA_ButtonControlTypeId.0),
    )?;
    let list = root.FindAll(TreeScope_Descendants, &condition)?;
    let mut slots = vec![];
    for i in 0..list.Length()? {
        let Ok(el) = list.GetElement(i) else { continue };
        if !el
            .CurrentClassName()
            .unwrap_or_default()
            .to_string()
            .contains("TaskListButton")
            || el.CurrentIsOffscreen().unwrap_or_default().as_bool()
        {
            continue;
        }
        let id = el.CurrentAutomationId().unwrap_or_default().to_string();
        let Some(id) = id.strip_prefix("Appid: ") else {
            continue;
        };
        if let Ok(r) = el.CurrentBoundingRectangle() {
            slots.push((id.to_owned(), r))
        }
    }
    Ok(slots)
}
fn exe_path(id: &str) -> Option<PathBuf> {
    let p = if let Some((prefix, rel)) = id.split_once("}\\") {
        let env = match prefix.to_ascii_uppercase().as_str() {
            "{6D809377-6AF0-444B-8957-A3773F02200E" => "ProgramFiles",
            "{7C5A40EF-A0FB-4BFC-874A-C0F2E0B9FA8E" => "ProgramFiles(x86)",
            "{F1B32785-6FBA-4FCF-9D55-7B8E7F157091" => "LOCALAPPDATA",
            "{3EB685DB-65F9-4CF6-A03A-E3EF65729F3D" => "APPDATA",
            "{F38BF404-1D43-42F2-9305-67DE0B28FC23" => "WINDIR",
            _ => return None,
        };
        PathBuf::from(std::env::var_os(env)?).join(rel)
    } else {
        PathBuf::from(id)
    };
    if !p.is_absolute()
        || p.to_string_lossy().as_bytes().get(1) != Some(&b':')
        || !p.extension()?.eq_ignore_ascii_case("exe")
        || !p.is_file()
    {
        return None;
    }
    Some(p)
}
unsafe fn shell_icon(id: &str) -> Option<ColorImage> {
    if let Some(path) = exe_path(id) {
        let mut icon = HICON::default();
        if ExtractIconExW(
            &HSTRING::from(path.as_os_str()),
            0,
            Some(&mut icon),
            None,
            1,
        ) == 1
        {
            let mut info = ICONINFO::default();
            let ok = GetIconInfo(icon, &mut info);
            let _ = DestroyIcon(icon);
            if ok.is_ok() {
                let _ = DeleteObject(info.hbmMask);
                if !info.hbmColor.is_invalid() {
                    let img = desktop::take_bitmap(info.hbmColor);
                    if img
                        .as_ref()
                        .is_some_and(|im| im.pixels.iter().any(|c| c.a() > 50))
                    {
                        return img;
                    }
                }
            }
        }
        let item: IShellItem =
            SHCreateItemFromParsingName(&HSTRING::from(path.as_os_str()), None).ok()?;
        return desktop::picture(&item);
    }
    if !id
        .chars()
        .all(|c| c.is_alphanumeric() || ".!_- ".contains(c))
    {
        return None;
    }
    let item: IShellItem =
        SHCreateItemFromParsingName(&HSTRING::from(format!("shell:AppsFolder\\{id}")), None)
            .ok()?;
    desktop::picture(&item)
}
fn logo(id: &str) -> Option<image::RgbaImage> {
    let key = id.to_ascii_lowercase();
    let saved = match key.as_str() {
        "microsoft.windows.explorer" => Some("File Explorer"),
        "chrome" => Some("Google Chrome"),
        _ => None,
    };
    if let Some(name) = saved {
        if let Ok(im) = image::open(prefs().join("taskbar-logos").join(format!("{name}.png"))) {
            return Some(im.into_rgba8());
        }
    }
    if key.ends_with("\\spectrum.exe") {
        return Some(
            image::load_from_memory(include_bytes!("../spectrum.png"))
                .ok()?
                .into_rgba8(),
        );
    }
    let alias = match key.as_str() {
        "com.squirrel.discord.discord" => "Discord",
        "telegramdesktop" => "Telegram",
        "valve.steam.client" => "Steam",
        s if s.starts_with("openai.codex_") => "ChatGPT — ярлык",
        s if s.ends_with("\\prizrak-box.exe") => "Prizrak-Box",
        _ => "",
    };
    if !alias.is_empty() {
        if let Ok(root) = packs::root() {
            let path = root.join(format!("{alias}.lnk"));
            if let Ok(img) =
                image::open(app_icons::cache(&prefs().join("app-icons"), &path).join("logo.png"))
            {
                return Some(img.into_rgba8());
            }
        }
    }
    let img = unsafe { shell_icon(id) }?;
    if !img.pixels.iter().any(|p| p.a() > 40) {
        return None;
    }
    Some(image::RgbaImage::from_fn(
        img.width() as u32,
        img.height() as u32,
        |x, y| image::Rgba(img[(x as usize, y as usize)].to_srgba_unmultiplied()),
    ))
}
fn art_id(id: &str) -> Option<usize> {
    Some(match id.to_ascii_lowercase().as_str() {
        "microsoft.windows.explorer" => 0,
        "chrome" => 1,
        s if s.ends_with("\\prizrak-box.exe") => 2,
        s if s.ends_with("\\bongocat.exe") => 3,
        "com.squirrel.discord.discord" => 4,
        s if s.starts_with("microsoft.yourphone_") => 5,
        s if s.starts_with("openai.codex_") || s.starts_with("openai.chatgpt_") => 6,
        s if s.ends_with("\\spectrum.exe") => 7,
        _ => return None,
    })
}
const APPS: [&str; 8] = [
    "Explorer",
    "Chrome",
    "Prizrak-Box",
    "BongoCat",
    "Discord",
    "Phone-Link",
    "ChatGPT",
    "Spectrum",
];
fn atlas() -> &'static image::RgbaImage {
    static DATA: std::sync::OnceLock<image::RgbaImage> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        image::load_from_memory(include_bytes!("../taskbar-icons.png"))
            .unwrap()
            .into_rgba8()
    })
}
fn tile(t: usize, i: usize) -> image::RgbaImage {
    image::imageops::crop_imm(atlas(), i as u32 * 64, t as u32 * 64, 64, 64).to_image()
}
pub fn gallery(ui: &mut Ui, tex: &mut HashMap<String, TextureHandle>, theme: usize) {
    ui.collapsing(
        "Все авторские наборы · 80 значков",
        |ui| {
            let sheet = tex.entry("bar-art-atlas".into()).or_insert_with(|| {
                let img = atlas();
                ui.ctx().load_texture(
                    "taskbar-gallery",
                    ColorImage::from_rgba_unmultiplied([512, 640], img.as_raw()),
                    TextureOptions::LINEAR,
                )
            });
            let side = ((ui.available_width() - 175.) / 8.).clamp(23., 54.);
            for (i, def) in themes::THEMES.iter().enumerate() {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 0.;
                    ui.add_sized(
                        [162., side],
                        Label::new(RichText::new(def.0).color(if i == theme {
                            MINT
                        } else {
                            Color32::WHITE
                        })),
                    );
                    for (j, name) in APPS.iter().enumerate() {
                        let uv = Rect::from_min_size(
                            pos2(j as f32 / 8., i as f32 / 10.),
                            vec2(0.125, 0.1),
                        );
                        ui.add(Image::new((sheet.id(), Vec2::splat(side))).uv(uv))
                            .on_hover_text(*name);
                    }
                });
            }
        },
    );
}
#[test]
#[ignore]
fn export_themes() {
    let mut sheet = image::RgbaImage::new(512, 640);
    let mut hd = image::RgbaImage::new(2048, 2560);
    for (t, def) in themes::THEMES.iter().enumerate() {
        let src = if t == 4 {
            "cosmic-icons.png".to_owned()
        } else {
            format!("icon-art/{t}.png")
        };
        let img = image::open(src).unwrap().into_rgba8();
        let dir = Path::new("target/taskbar-packs").join(format!("{:02} - {}", t + 1, def.0));
        fs::create_dir_all(&dir).unwrap();
        let (w, h) = (img.width() / 4, img.height() / 2);
        println!("{}: {w}x{h}", def.0);
        for (i, name) in APPS.iter().enumerate() {
            let icon =
                image::imageops::crop_imm(&img, (i % 4) as u32 * w, (i / 4) as u32 * h, w, h)
                    .to_image();
            let tile =
                image::imageops::resize(&icon, 64, 64, image::imageops::FilterType::Lanczos3);
            image::imageops::overlay(&mut sheet, &tile, i as i64 * 64, t as i64 * 64);
            image::imageops::overlay(
                &mut hd,
                &image::imageops::resize(&icon, 256, 256, image::imageops::FilterType::Lanczos3),
                i as i64 * 256,
                t as i64 * 256,
            );
            icon.save(dir.join(format!("{name}.png"))).unwrap();
            let ico = icon_editor::encode(image::DynamicImage::ImageRgba8(icon)).unwrap();
            assert!(image::load_from_memory(&ico).is_ok());
            fs::write(dir.join(format!("{name}.ico")), ico).unwrap();
        }
    }
    hd.save("desktop-art.png").unwrap();
    sheet.save("taskbar-icons.png").unwrap();
}
#[test]
fn check_art() {
    assert_eq!(atlas().dimensions(), (512, 640));
    let mut seen = std::collections::HashSet::new();
    for t in 0..10 {
        for i in 0..8 {
            let img = tile(t, i);
            assert!(img.get_pixel(32, 32)[3] > 220);
            assert!(seen.insert(img.into_raw()));
        }
    }
}
fn themed(
    links: &app_icons::Links,
    id: &str,
    t: usize,
    font: &ab_glyph::FontArc,
    custom: bool,
) -> Option<image::RgbaImage> {
    if custom && t < 10 {
        if let Some(i) = art_id(id) {
            return Some(tile(t, i));
        }
    }
    if custom {
        let key = id.to_ascii_lowercase();
        let name = match key.as_str() {
            "telegramdesktop" => "Telegram",
            "valve.steam.client" => "Steam",
            "msedge" => "Microsoft Edge",
            s if s.starts_with("308046b0af4a39cb") => "Firefox",
            _ => Path::new(id).file_stem()?.to_str()?,
        };
        if let Some(im) = app_icons::collection(t, name) {
            return Some(im);
        }
    }
    let matched = links
        .get(id)
        .or_else(|| links.get(&exe_path(id)?.to_string_lossy()));
    let img = if let Some((name, src)) = matched.filter(|_| custom) {
        app_icons::desktop_art(t, &name, Some(&src), "", font)
    } else {
        app_icons::render(t, Some(&logo(id)?), "", font)
    };
    Some(image::imageops::resize(
        &img,
        64,
        64,
        image::imageops::FilterType::Lanczos3,
    ))
}
pub struct Bar(std::sync::Arc<std::sync::atomic::AtomicBool>);
impl Drop for Bar {
    fn drop(&mut self) {
        self.0.store(true, std::sync::atomic::Ordering::Release)
    }
}
impl Bar {
    pub fn start(theme: usize, cosmic: bool, animated: bool) -> Self {
        let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let quit = stop.clone();
        std::thread::spawn(move || unsafe {
            let _init = icon_editor::init();
            let Ok(font) = app_icons::font() else { return };
            let Ok(u) =
                CoCreateInstance::<_, IUIAutomation>(&CUIAutomation, None, CLSCTX_INPROC_SERVER)
            else {
                return;
            };
            let mut icons = HashMap::<String, Option<image::RgbaImage>>::new();
            let mut layer = native::Layer::new();
            let mut last = vec![];
            let fx = animated.then(|| icon_motion::frames(theme));
            let start = Instant::now();
            let mut poll = Duration::ZERO;
            let mut links = app_icons::Links::default();
            let mut check = std::time::Instant::now();
            while !quit.load(std::sync::atomic::Ordering::Acquire) {
                layer.pump();
                let time = start.elapsed();
                let visible = system::visibility().1;
                if !visible || time >= poll {
                    poll = time + Duration::from_millis(260);
                    let slots = if visible {
                        buttons(&u).unwrap_or_default()
                    } else {
                        vec![]
                    };
                    let retry = check.elapsed() >= Duration::from_secs(8);
                    if retry {
                        check = std::time::Instant::now();
                    }
                    if slots != last || (retry && icons.values().any(Option::is_none)) {
                        if retry {
                            icons.retain(|_, v| v.is_some());
                        }
                        if slots.iter().any(|(id, _)| !icons.contains_key(id)) {
                            links = app_icons::Links::scan();
                        }
                        icons.retain(|key, _| slots.iter().any(|(s, _)| s == key));
                        for (id, _) in &slots {
                            icons
                                .entry(id.clone())
                                .or_insert_with(|| themed(&links, id, theme, &font, cosmic));
                        }
                        if !animated || slots.is_empty() {
                            layer.paint(&slots, &icons, None, 0);
                        }
                        last = slots;
                    }
                }
                if animated && !last.is_empty() {
                    layer.paint(
                        &last,
                        &icons,
                        fx.as_deref(),
                        icon_motion::phase(time.as_secs_f32(), 0),
                    );
                }
                layer.raise();
                std::thread::sleep(Duration::from_millis(if animated && !last.is_empty() {
                    48
                } else {
                    280
                }));
            }
        });
        Self(stop)
    }
}
mod native {
    use super::{system, HashMap, Slot};
    use std::ptr::{null, null_mut};
    use windows_sys::Win32::{
        Foundation::{HWND, POINT, RECT, SIZE},
        Graphics::Gdi::*,
        UI::WindowsAndMessaging::*,
    };
    pub struct Layer {
        wnd: HWND,
        visible: bool,
    }
    impl Layer {
        pub unsafe fn new() -> Self {
            let wnd = CreateWindowExW(
                WS_EX_LAYERED
                    | WS_EX_TRANSPARENT
                    | WS_EX_TOOLWINDOW
                    | WS_EX_NOACTIVATE
                    | WS_EX_TOPMOST,
                system::wide("STATIC").as_ptr(),
                system::wide("Spectrum Task Icons").as_ptr(),
                WS_POPUP,
                0,
                0,
                1,
                1,
                null_mut(),
                null_mut(),
                null_mut(),
                null(),
            );
            Self {
                wnd,
                visible: false,
            }
        }
        pub unsafe fn pump(&self) {
            let mut msg: MSG = std::mem::zeroed();
            while PeekMessageW(&mut msg, null_mut(), 0, 0, PM_REMOVE) != 0 {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
        pub unsafe fn raise(&self) {
            if self.visible && !self.wnd.is_null() {
                SetWindowPos(
                    self.wnd,
                    HWND_TOPMOST,
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW,
                );
            }
        }
        pub unsafe fn paint(
            &mut self,
            slots: &[Slot],
            icons: &HashMap<String, Option<image::RgbaImage>>,
            fx: Option<&[image::RgbaImage]>,
            frame: usize,
        ) {
            if self.wnd.is_null() {
                return;
            }
            let mut bar: RECT = std::mem::zeroed();
            let hwnd = system::window("Shell_TrayWnd", "");
            let (sw, sh, _) = system::screen();
            self.visible = false;
            if slots.is_empty()
                || GetWindowRect(hwnd, &mut bar) == 0
                || bar.bottom > sh + 4
                || bar.bottom - bar.top > 180
                || bar.top < 0
                || sw <= 0
                || bar.bottom <= bar.top
            {
                ShowWindow(self.wnd, SW_HIDE);
                return;
            }
            let height = bar.bottom - bar.top;
            let mut surface = image::RgbaImage::new(sw as u32, height as u32);
            for (i, (id, b)) in slots.iter().enumerate() {
                let Some(Some(img)) = icons.get(id) else {
                    continue;
                };
                let h = b.bottom - b.top;
                let w = b.right - b.left;
                if w < 20
                    || h < 20
                    || w > h * 2
                    || h > height + 4
                    || b.top < bar.top - 2
                    || b.bottom > bar.bottom + 2
                {
                    continue;
                }
                let side = ((h * 71 / 100).min(w - 3)).max(1);
                let cx = (b.left + b.right) / 2;
                let cy = (b.top + b.bottom) / 2 - bar.top - h / 40;
                let mut resized = image::imageops::resize(
                    img,
                    side as u32,
                    side as u32,
                    image::imageops::FilterType::Lanczos3,
                );
                if let Some(fx) = fx {
                    let light = image::imageops::resize(
                        &fx[(frame + i * 7) % fx.len()],
                        side as u32,
                        side as u32,
                        image::imageops::FilterType::Triangle,
                    );
                    image::imageops::overlay(&mut resized, &light, 0, 0);
                }
                image::imageops::overlay(
                    &mut surface,
                    &resized,
                    (cx - side / 2) as i64,
                    (cy - side / 2) as i64,
                );
            }
            let mut bmp: BITMAPINFO = std::mem::zeroed();
            bmp.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
            bmp.bmiHeader.biWidth = sw;
            bmp.bmiHeader.biHeight = -height;
            bmp.bmiHeader.biPlanes = 1;
            bmp.bmiHeader.biBitCount = 32;
            let dc = CreateCompatibleDC(null_mut());
            if dc.is_null() {
                return;
            }
            let mut data = null_mut();
            let dib = CreateDIBSection(dc, &bmp, DIB_RGB_COLORS, &mut data, null_mut(), 0);
            if !dib.is_null() {
                for px in surface.pixels_mut() {
                    px.0.swap(0, 2);
                    let a = px[3] as u16;
                    for k in 0..3 {
                        px[k] = (px[k] as u16 * a / 255) as u8
                    }
                }
                std::ptr::copy_nonoverlapping(
                    surface.as_raw().as_ptr(),
                    data.cast(),
                    surface.as_raw().len(),
                );
                let old = SelectObject(dc, dib);
                let blend = BLENDFUNCTION {
                    BlendOp: 0,
                    BlendFlags: 0,
                    SourceConstantAlpha: 255,
                    AlphaFormat: 1,
                };
                self.visible = UpdateLayeredWindow(
                    self.wnd,
                    null_mut(),
                    &POINT { x: 0, y: bar.top },
                    &SIZE { cx: sw, cy: height },
                    dc,
                    &POINT { x: 0, y: 0 },
                    0,
                    &blend,
                    ULW_ALPHA,
                ) != 0;
                SelectObject(dc, old);
                DeleteObject(dib);
            }
            DeleteDC(dc);
        }
    }
    impl Drop for Layer {
        fn drop(&mut self) {
            unsafe {
                if !self.wnd.is_null() {
                    DestroyWindow(self.wnd);
                }
            }
        }
    }
}
#[test]
#[ignore]
fn detect_bar() {
    let _init = icon_editor::init();
    let font = app_icons::font().unwrap();
    let v = unsafe {
        let u: IUIAutomation =
            CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER).unwrap();
        buttons(&u).unwrap()
    };
    assert!(!v.is_empty());
    let mut sheet = image::RgbaImage::new(64 * v.len() as u32, 64);
    let mut count = 0;
    for (i, (key, _)) in v.iter().enumerate() {
        if let Some(img) = themed(&app_icons::Links::scan(), key, 4, &font, true) {
            image::imageops::overlay(&mut sheet, &img, (i * 64) as i64, 0);
            count += 1
        } else {
            println!("Missing {key}")
        }
    }
    sheet.save("target/bar-preview.png").unwrap();
    println!("{count}/{}", v.len());
    assert_eq!(count, v.len())
}
