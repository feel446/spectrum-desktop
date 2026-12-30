use super::*;
use ab_glyph::{Font, FontArc, ScaleFont};
use image::{
    imageops::{self, FilterType},
    DynamicImage, Rgba, RgbaImage,
};
use windows::{
    core::HSTRING,
    Win32::UI::Shell::{IShellItem, SHCreateItemFromParsingName},
};
type Res<T> = std::result::Result<T, Box<dyn std::error::Error>>;
fn files(root: &Path) -> Res<Vec<PathBuf>> {
    let mut list = vec![];
    for dir in std::iter::once(root.to_owned()).chain(packs::NAMES.map(|s| root.join(s))) {
        if !dir.is_dir() || dir.is_symlink() {
            continue;
        }
        for entry in dir.read_dir()? {
            let p = entry?.path();
            if !p.is_symlink() && icon_editor::valid(&p) {
                list.push(p)
            }
        }
    }
    list.sort_by_key(|p| (p.parent() != Some(root), p.file_name().unwrap().to_owned()));
    Ok(list)
}
pub fn cache(dir: &Path, path: &Path) -> PathBuf {
    let hash = path
        .as_os_str()
        .as_encoded_bytes()
        .iter()
        .fold(0xcbf29ce484222325u64, |h, b| {
            (h ^ *b as u64).wrapping_mul(1099511628211)
        });
    dir.join(format!("{hash:016x}"))
}
fn letters(path: &Path) -> String {
    let name = path.file_stem().unwrap().to_string_lossy();
    match name.as_ref() {
        "Counter-Strike 2" => "CS2".into(),
        "Играть в Grand Theft Auto V Enhanced" => "GTA".into(),
        "Grand Theft Auto IV The Complete Edition" => "IV".into(),
        "Euro Truck Simulator 2" => "ETS".into(),
        "American Truck Simulator" => "ATS".into(),
        "City Car Driving 2.0" => "CCD".into(),
        "ChatGPT — ярлык" => "AI".into(),
        "BeamNG.drive" => "BN".into(),
        _ => {
            let mut chars = name
                .split([' ', '-', '.'])
                .filter_map(|s| s.chars().next())
                .filter(|c| c.is_alphanumeric())
                .take(2)
                .collect::<String>();
            if chars.is_empty() {
                chars.push('?')
            }
            chars.to_uppercase()
        }
    }
}
fn local_logo(path: &Path) -> Option<RgbaImage> {
    let program = PathBuf::from(std::env::var_os("ProgramFiles")?);
    let file = match path.file_stem()?.to_str()? {
        "OrcaSlicer" | "OrcaSlicer (2)" => {
            program.join("OrcaSlicer/resources/images/OrcaSlicer_192px_transparent.png")
        }
        "SKlauncher" => PathBuf::from(std::env::var_os("APPDATA")?).join("sklauncher/icon.ico"),
        "Prizrak-Box" => {
            let exe = program.join("Prizrak-Box/Prizrak-Box.exe");
            let img = unsafe {
                let obj: IShellItem =
                    SHCreateItemFromParsingName(&HSTRING::from(exe.as_os_str()), None).ok()?;
                desktop::picture(&obj)?
            };
            return Some(RgbaImage::from_fn(
                img.width() as u32,
                img.height() as u32,
                |x, y| Rgba(img[(x as usize, y as usize)].to_srgba_unmultiplied()),
            ));
        }
        _ if path.extension()?.eq_ignore_ascii_case("url") => {
            let data = fs::read(path).ok()?;
            let text = String::from_utf8_lossy(&data);
            let id = text
                .lines()
                .find_map(|s| {
                    s.strip_prefix("URL=steam://rungameid/")
                        .or_else(|| s.strip_prefix("URL=steam://run/"))
                })?
                .parse::<u32>()
                .ok()?;
            let key = winreg::RegKey::predef(winreg::enums::HKEY_LOCAL_MACHINE)
                .open_subkey(format!(
                    r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\Steam App {id}"
                ))
                .ok()?;
            let icon: String = key.get_value("DisplayIcon").ok()?;
            let p = PathBuf::from(icon.trim_matches('"'));
            if !p.starts_with(&program) && !p.starts_with(std::env::var_os("ProgramFiles(x86)")?) {
                return None;
            }
            p
        }
        _ => return None,
    };
    image::open(file).ok().map(|img| img.into_rgba8())
}
pub fn source(path: &Path, dir: &Path) -> Option<RgbaImage> {
    if let Some(name) = path.file_stem() {
        let png = prefs()
            .join("taskbar-logos")
            .join(name)
            .with_extension("png");
        if let Ok(img) = image::open(png) {
            return Some(img.into_rgba8());
        }
    }
    if dir.join("before").exists() {
        return image::open(dir.join("logo.png"))
            .ok()
            .map(|i| i.into_rgba8())
            .or_else(|| local_logo(path));
    }
    unsafe {
        let obj: IShellItem =
            SHCreateItemFromParsingName(&HSTRING::from(path.as_os_str()), None).ok()?;
        let img = desktop::picture(&obj)?;
        let colorful = img
            .pixels
            .iter()
            .filter(|p| {
                p.a() > 100 && p.r().max(p.g()).max(p.b()) - p.r().min(p.g()).min(p.b()) > 40
            })
            .count();
        let white = img
            .pixels
            .iter()
            .filter(|p| p.r() > 230 && p.g() > 230 && p.b() > 230)
            .count();
        if (white > img.pixels.len() / 4 && colorful < img.pixels.len() / 9)
            || img.pixels.iter().all(|p| p.a() < 40)
        {
            return local_logo(path);
        }
        Some(RgbaImage::from_fn(
            img.width() as u32,
            img.height() as u32,
            |x, y| Rgba(img[(x as usize, y as usize)].to_srgba_unmultiplied()),
        ))
    }
}
fn mix(a: [u8; 3], b: [u8; 3], t: f32) -> [u8; 3] {
    std::array::from_fn(|i| (a[i] as f32 + (b[i] as f32 - a[i] as f32) * t.clamp(0., 1.)) as u8)
}
pub fn render(t: usize, base: Option<&RgbaImage>, text: &str, font: &FontArc) -> RgbaImage {
    let (_, _, dark, mid, bright, _) = themes::THEMES[t];
    let rgb = |v: u32| [(v >> 16) as u8, (v >> 8) as u8, v as u8];
    let (a, b, c) = (rgb(dark), rgb(mid), rgb(bright));
    let mut out = RgbaImage::from_fn(256, 256, |x, y| {
        let (u, v) = (x as f32 / 255., y as f32 / 255.);
        let (dx, dy) = ((u - 0.5).abs(), (v - 0.5).abs());
        let edge = 0.235 - (dx - 0.245).max(0.).hypot((dy - 0.245).max(0.));
        let light = if t == 9 {
            let colors = [0x3efdff, 0x9056ff, 0xff51da, 0xff9733];
            let f = (u + v) * 1.49;
            mix(
                rgb(colors[f as usize]),
                rgb(colors[f as usize + 1]),
                f.fract(),
            )
        } else {
            c
        };
        let mut col = mix(a, b, 0.12 + 0.58 * (1. - v) * (1. - u * 0.68));
        let wave = 0.82 + (u * 5. + t as f32).sin() * 0.055;
        if v > wave {
            col = mix(col, light, 0.23 * (v - wave) * 5.)
        }
        col = mix(col, light, 0.32 * (-edge.max(0.) * 19.).exp());
        if edge < 0.022 {
            col = mix(light, [255; 3], 0.35 * (1. - v))
        }
        Rgba([
            col[0],
            col[1],
            col[2],
            (edge * 255. * 255.).clamp(0., 255.) as u8,
        ])
    });
    let rim = hd(t, 0);
    for (x, y, p) in out.enumerate_pixels_mut() {
        let d = x.min(255 - x).min(y.min(255 - y));
        if d < 25 {
            let q = rim.get_pixel(x, y);
            let w = ((25 - d) as f32 / 9.).min(1.);
            for j in 0..4 {
                p[j] = (q[j] as f32 * w + p[j] as f32 * (1. - w)) as u8;
            }
        }
    }
    if let Some(img) = base {
        let mut mark = imageops::resize(img, 158, 158, FilterType::Lanczos3);
        for p in mark.pixels_mut() {
            let lum = (p[0] as f32 * 0.3 + p[1] as f32 * 0.58 + p[2] as f32 * 0.12) / 255.;
            let tint = if lum < 0.5 {
                mix(a, c, lum * 2.)
            } else {
                mix(c, [255; 3], lum * 2. - 1.)
            };
            let color = mix([p[0], p[1], p[2]], tint, if t == 6 { 1. } else { 0.44 });
            p.0[..3].copy_from_slice(&color);
        }
        imageops::overlay(&mut out, &mark, 49, 47);
    } else {
        let f = font.as_scaled(if text.chars().count() > 2 { 94. } else { 128. });
        let width = text
            .chars()
            .map(|ch| f.h_advance(f.glyph_id(ch)))
            .sum::<f32>();
        let mut x = (256. - width) / 2.;
        for ch in text.chars() {
            let mut g = f.scaled_glyph(ch);
            g.position = ab_glyph::point(x, 126. + f.ascent() * 0.43);
            x += f.h_advance(g.id);
            if let Some(o) = font.outline_glyph(g) {
                let start = o.px_bounds().min;
                o.draw(|x, y, alpha| {
                    let x = x as i32 + start.x as i32;
                    let y = y as i32 + start.y as i32;
                    if (0..256).contains(&x) && (0..256).contains(&y) {
                        let p = out.get_pixel_mut(x as u32, y as u32);
                        let col = mix([p[0], p[1], p[2]], mix(c, [255; 3], 0.8), alpha);
                        p.0[..3].copy_from_slice(&col);
                    }
                })
            }
        }
    }
    out
}
pub fn font() -> Res<FontArc> {
    Ok(FontArc::try_from_vec(fs::read(
        PathBuf::from(std::env::var_os("WINDIR").unwrap()).join("Fonts/seguibl.ttf"),
    )?)?)
}
pub fn hd(t: usize, i: u32) -> RgbaImage {
    static ART: std::sync::OnceLock<RgbaImage> = std::sync::OnceLock::new();
    let atlas = ART.get_or_init(|| {
        image::load_from_memory(include_bytes!("../desktop-art.png"))
            .unwrap()
            .into_rgba8()
    });
    imageops::crop_imm(atlas, i * 256, t as u32 * 256, 256, 256).to_image()
}
pub fn desktop_art(
    t: usize,
    name: &str,
    img: Option<&RgbaImage>,
    letters: &str,
    f: &FontArc,
) -> RgbaImage {
    {
        if let Some(im) = collection(t, name) {
            return im;
        }
    }
    let lower = name.to_lowercase();
    let id = match lower
        .trim_end_matches(" — ярлык")
        .trim_end_matches(" - ярлык")
    {
        "проводник" | "explorer" => 0,
        "google chrome" | "chrome" => 1,
        "prizrak-box" => 2,
        "bongo cat" | "bongocat" => 3,
        "discord" => 4,
        "связь с телефоном" | "phone link" => 5,
        "chatgpt" => 6,
        "спектр" | "spectrum" => 7,
        _ => return render(t, img, letters, f),
    };
    hd(t, id)
}
fn process(path: &Path, cache_root: &Path, t: Option<usize>, font: &FontArc) -> Res<bool> {
    let dir = cache(cache_root, path);
    let before = dir.join("before");
    let after = dir.join("after");
    let raw = fs::read(path)?;
    if before.exists() && raw != fs::read(&before)? && fs::read(&after).ok().as_ref() != Some(&raw)
    {
        return Err("Ярлык изменён отдельно".into());
    }
    let Some(t) = t else {
        if !before.exists() || raw == fs::read(&before)? {
            return Ok(false);
        }
        fs::copy(before, path)?;
        icon_editor::notify(path);
        return Ok(true);
    };
    let logo = source(path, &dir);
    fs::create_dir_all(&dir)?;
    if !before.exists() {
        if let Some(img) = &logo {
            img.save(dir.join("logo.png"))?
        }
        fs::write(&before, &raw)?;
    }
    let ico = dir.join(if t == 0 {
        "ice-v2.ico".to_string()
    } else {
        format!("collection-v3-{t}.ico")
    });
    if !ico.exists() {
        let data = icon_editor::encode(DynamicImage::ImageRgba8(desktop_art(
            t,
            &path.file_stem().unwrap().to_string_lossy(),
            logo.as_ref(),
            &letters(path),
            font,
        )))?;
        fs::write(&ico, data)?
    }
    let update = (|| -> Res<()> {
        icon_editor::write_icon(path, &ico)?;
        fs::copy(path, &after)?;
        Ok(())
    })();
    if let Err(e) = update {
        if fs::read(path).ok().as_ref() != Some(&raw) {
            fs::write(path, raw)?
        }
        return Err(e);
    }
    Ok(true)
}
fn store() -> PathBuf {
    prefs().join("app-icons")
}
fn pins() -> Res<Vec<PathBuf>> {
    let dir = PathBuf::from(std::env::var_os("APPDATA").unwrap())
        .join("Microsoft/Internet Explorer/Quick Launch/User Pinned/TaskBar");
    if !dir.is_dir() {
        return Ok(vec![]);
    }
    Ok(dir
        .read_dir()?
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            !p.is_symlink()
                && p.extension().is_some_and(|s| s.eq_ignore_ascii_case("lnk"))
                && p.is_file()
        })
        .collect())
}
pub fn taskbar(t: Option<usize>) -> String {
    let run = || -> Res<String> {
        let _init = icon_editor::init();
        let list = pins()?;
        let f = font()?;
        let dir = prefs().join("taskbar-icons");
        let mut errors = vec![];
        let mut count = 0;
        for p in list {
            match process(&p, &dir, t, &f) {
                Ok(true) => count += 1,
                Ok(false) => {}
                Err(e) => errors.push(format!(
                    "{} · {e}",
                    p.file_stem().unwrap().to_string_lossy()
                )),
            }
        }
        let mut msg = format!(
            "Панель задач · {}: {count}",
            if t.is_some() {
                "обновлено"
            } else {
                "восстановлено"
            }
        );
        if !errors.is_empty() {
            msg.push_str(&format!(" · {}", errors.join(", ")))
        }
        Ok(msg)
    };
    run().unwrap_or_else(|e| format!("Панель задач · {e}"))
}
#[test]
#[ignore]
fn test_pins() {
    let _init = icon_editor::init();
    let f = font().unwrap();
    let root = std::env::current_dir()
        .unwrap()
        .join("target")
        .join(format!("pin-test-{}", std::process::id()));
    fs::create_dir_all(&root).unwrap();
    for p in pins().unwrap() {
        let copy = root.join(p.file_name().unwrap());
        fs::copy(&p, &copy).unwrap();
        let bytes = fs::read(&copy).unwrap();
        assert!(source(&p, &root).is_some());
        for i in 0..10 {
            assert!(process(&copy, &root, Some(i), &f).unwrap());
        }
        assert!(process(&copy, &root, None, &f).unwrap());
        assert_eq!(fs::read(&copy).unwrap(), bytes);
        println!("{}: 10 themes + restore", p.display());
    }
}
fn batch(t: Option<usize>) -> Res<String> {
    let _init = icon_editor::init();
    let list = files(&packs::root()?)?;
    let f = font()?;
    let mut ok = 0;
    let mut skipped = vec![];
    for p in list {
        match process(&p, &store(), t, &f) {
            Ok(true) => ok += 1,
            Ok(false) => {}
            Err(_) => skipped.push(p.file_stem().unwrap().to_string_lossy().to_string()),
        }
    }
    let mut msg = format!(
        "{} · Изменено: {ok}",
        t.map(|i| themes::THEMES[i].0).unwrap_or("Восстановление")
    );
    if !skipped.is_empty() {
        msg.push_str(&format!(
            " · Пропущено: {} ({})",
            skipped.len(),
            skipped.join(", ")
        ))
    }
    Ok(msg)
}
#[derive(Default)]
pub struct Gallery {
    pub animate: bool,
    motion: icon_motion::Motion,
    pub browse: Option<usize>,
    sheet: Option<(usize, TextureHandle)>,
    items: Vec<(String, Option<RgbaImage>, String)>,
    textures: std::collections::HashMap<(usize, usize), TextureHandle>,
    font: Option<FontArc>,
    selected: Option<usize>,
    message: String,
}
impl Gallery {
    pub fn sync_theme(&mut self, theme: usize) -> String {
        self.browse = Some(theme);
        self.selected = Some(theme);
        self.font = None;
        self.message = batch(Some(theme)).unwrap_or_else(|e| format!("Ошибка смены значков: {e}"));
        self.message.clone()
    }
    fn refresh(&mut self) -> Res<()> {
        let _init = icon_editor::init();
        self.font = Some(font()?);
        self.textures.clear();
        self.items = files(&packs::root()?)?
            .into_iter()
            .map(|p| {
                let name = p.file_stem().unwrap().to_string_lossy().to_string();
                (name, source(&p, &cache(&store(), &p)), letters(&p))
            })
            .collect();
        Ok(())
    }
    pub fn ui(&mut self, ui: &mut Ui, theme: usize, status: &mut String) -> bool {
        let mut changed = false;
        CollapsingHeader::new("Личные ярлыки · выбор и восстановление")
            .default_open(false)
            .show(ui, |ui| {
                if self.font.is_none() {
                    if let Err(e) = self.refresh() {
                        ui.label(e.to_string());
                        return;
                    }
                }
                let mut action = None;
                ui.horizontal_wrapped(|ui| {
                    ui.label(format!("Личные ярлыки: {}", self.items.len()));
                    if ui.button("Применить текущую тему ко всем").clicked()
                    {
                        action = Some(Some(theme))
                    }
                    if ui.button("Вернуть исходные значки").clicked() {
                        action = Some(None)
                    }
                    if ui.button("Обновить список").clicked() {
                        if let Err(e) = self.refresh() {
                            self.message = e.to_string()
                        }
                    }
                });
                ui.small(
                    "Рабочий стол и четыре папки. Общие ярлыки Windows и файлы EXE не меняются.",
                );
                let chosen = self.selected.get_or_insert(theme);
                ui.horizontal_wrapped(|ui| {
                    for (i, def) in themes::THEMES.iter().enumerate() {
                        ui.selectable_value(
                            chosen,
                            i,
                            RichText::new(def.0).color(themes::color(def.4)),
                        );
                    }
                });
                let t = *chosen;
                if let Some(f) = &self.font {
                    ui.horizontal_wrapped(|ui| {
                        for (i, (name, img, letters)) in self.items.iter().enumerate() {
                            let tex = self.textures.entry((t, i)).or_insert_with(|| {
                                let im = desktop_art(t, name, img.as_ref(), letters, f);
                                ui.ctx().load_texture(
                                    format!("app-{t}-{i}"),
                                    ColorImage::from_rgba_unmultiplied([256, 256], im.as_raw()),
                                    TextureOptions::LINEAR,
                                )
                            });
                            ui.image((tex.id(), vec2(42., 42.))).on_hover_text(name);
                        }
                    });
                }
                if ui
                    .add(
                        Button::new(
                            RichText::new(format!(
                                "Применить «{}» ко всем ярлыкам",
                                themes::THEMES[t].0
                            ))
                            .color(BG)
                            .strong(),
                        )
                        .fill(MINT),
                    )
                    .clicked()
                {
                    action = Some(Some(t))
                }
                if let Some(t) = action {
                    match batch(t) {
                        Ok(s) => {
                            self.message = s;
                            changed = true;
                            if let Some(i) = t {
                                self.selected = Some(i)
                            }
                        }
                        Err(e) => self.message = e.to_string(),
                    }
                    *status = self.message.clone();
                }
                if !self.message.is_empty() {
                    ui.label(&self.message);
                }
            });
        changed
    }
}
#[test]
#[ignore]
fn test_copies() {
    let _init = icon_editor::init();
    let root = std::env::current_dir()
        .unwrap()
        .join("target")
        .join(format!("test-links-{}", std::process::id()));
    fs::create_dir_all(&root).unwrap();
    let f = font().unwrap();
    let list = files(&packs::root().unwrap()).unwrap();
    let mut count = 0;
    let mut logos = 0;
    for (i, p) in list.iter().enumerate() {
        let copy = root.join(format!("{i}.{}", p.extension().unwrap().to_string_lossy()));
        fs::copy(p, &copy).unwrap();
        let original = fs::read(&copy).unwrap();
        if source(p, &root).is_some() {
            logos += 1
        }
        match process(&copy, &root, Some(i % 10), &f) {
            Ok(true) => {
                assert_ne!(fs::read(&copy).unwrap(), original);
                assert!(process(&copy, &root, Some((i + 1) % 10), &f).unwrap());
                if p.extension().unwrap().eq_ignore_ascii_case("url") {
                    let url = |bytes: &[u8]| {
                        bytes
                            .split(|&v| v == 10)
                            .find(|line| line.starts_with(b"URL="))
                            .map(|l| l.to_vec())
                    };
                    assert_eq!(url(&original), url(&fs::read(&copy).unwrap()));
                }
                assert!(process(&copy, &root, None, &f).unwrap());
                assert_eq!(original, fs::read(&copy).unwrap());
                count += 1
            }
            e => println!("{} {:?}", p.display(), e),
        }
    }
    println!("Restored {count}/{} · {logos} logos", list.len());
    assert_eq!(count, list.len());
}

#[derive(Default)]
pub struct Links(std::collections::HashMap<String, (PathBuf, PathBuf)>);
impl Links {
    pub fn scan() -> Self {
        use windows::Win32::UI::Shell::{IShellItem2, PropertiesSystem::*};
        let mut map = Self::default();
        let mut keys = [PROPERTYKEY::default(); 2];
        for (k, n) in keys
            .iter_mut()
            .zip(["System.AppUserModel.ID", "System.Link.TargetParsingPath"])
        {
            unsafe {
                let _ = PSGetPropertyKeyFromName(&HSTRING::from(n), k);
            }
        }
        for (paths, dir) in [
            (packs::root().and_then(|r| files(&r)), store()),
            (pins(), prefs().join("taskbar-icons")),
        ] {
            for p in paths.unwrap_or_default() {
                let mut aliases = vec![p.file_stem().unwrap().to_string_lossy().to_string()];
                if p.extension().unwrap().eq_ignore_ascii_case("url") {
                    if let Ok(txt) = fs::read_to_string(&p) {
                        for line in txt.lines() {
                            if let Some(n) = line
                                .strip_prefix("URL=steam://rungameid/")
                                .filter(|n| !n.is_empty() && n.bytes().all(|c| c.is_ascii_digit()))
                            {
                                aliases.push(format!("steam.app.{n}"));
                            }
                        }
                    }
                } else {
                    unsafe {
                        if let Ok(item) = SHCreateItemFromParsingName::<_, _, IShellItem2>(
                            &HSTRING::from(p.as_os_str()),
                            None,
                        ) {
                            for k in &keys {
                                if let Ok(s) = item.GetString(k) {
                                    if let Ok(v) = s.to_string() {
                                        aliases.push(v);
                                    }
                                    windows::Win32::System::Com::CoTaskMemFree(Some(s.0.cast()));
                                }
                            }
                        }
                    }
                }
                for a in aliases {
                    if !a.is_empty() {
                        map.0
                            .entry(a.to_lowercase())
                            .or_insert_with(|| (p.clone(), cache(&dir, &p)));
                    }
                }
            }
        }
        map
    }
    pub fn get(&self, id: &str) -> Option<(String, RgbaImage)> {
        let (p, d) = self.0.get(&id.to_lowercase())?;
        Some((p.file_stem()?.to_string_lossy().into_owned(), source(p, d)?))
    }
}

const PACK_NAMES: [&str; 64] = [
    "Counter-Strike 2",
    "Geometry Dash",
    "LegionSpace",
    "Roblox Player",
    "RustDesk",
    "Steam",
    "Telegram",
    "Vealo - Clean Desktop",
    "Wallpaper Engine",
    "Firefox",
    "Launcher",
    "really_launcher",
    "@hardware",
    "@device",
    "Microsoft Edge",
    "Корзина",
    "Играть в Grand Theft Auto V Enhanced",
    "American Truck Simulator",
    "BeamNG.drive",
    "City Car Driving 2.0",
    "Euro Truck Simulator 2",
    "Find The Needle Demo",
    "Grand Theft Auto IV The Complete Edition",
    "Grapples Galore",
    "Hydra",
    "MECCHA CHAMELEON",
    "Millida Launcher",
    "Modrinth App",
    "Prism Launcher",
    "Red Dead Redemption 2",
    "Rockstar Games Launcher",
    "Sill Sticks - Будни человечка из палочек",
    "SKlauncher",
    "TLauncher",
    "TruckersMP",
    "Gemini",
    "Medal",
    "Myinstants App",
    "Voicemod V3",
    "YouTube Music",
    "Antigravity",
    "CrystalDiskInfo",
    "Logi Options+",
    "NuPhyIO",
    "NVIDIA App",
    "OpenCode",
    "StrangeView",
    "@input",
    "Bambu Connect",
    "Bambu Studio",
    "Blender",
    "OrcaSlicer",
    "Roblox Studio",
    "TRIK Studio 2026.2",
    "@pdf",
    "@image",
    "Игры и лаунчеры",
    "Творчество и 3D",
    "Программы и утилиты",
    "Общение и медиа",
    "робототехника",
    "@tools",
    "@doc",
    "@file",
];
pub fn icon_theme(settings: &Value) -> usize {
    settings["icon_theme"]
        .as_u64()
        .filter(|x| *x < 10)
        .map(|x| x as usize)
        .unwrap_or_else(|| themes::index(settings))
}
pub fn collection(t: usize, name: &str) -> Option<RgbaImage> {
    let l = name.to_lowercase();
    let clean = l.trim_end_matches(" (2)").trim_end_matches(" — ярлык");
    let i = PACK_NAMES.iter().position(|v| v.to_lowercase() == clean)? as u32;
    static CACHE: [std::sync::OnceLock<RgbaImage>; 10] = [const { std::sync::OnceLock::new() }; 10];
    let src = CACHE[t].get_or_init(|| {
        let data: [&[u8]; 10] = [
            include_bytes!("../sheets/theme-0.png"),
            include_bytes!("../sheets/theme-1.png"),
            include_bytes!("../sheets/theme-2.png"),
            include_bytes!("../sheets/theme-3.png"),
            include_bytes!("../sheets/theme-4.png"),
            include_bytes!("../sheets/theme-5.png"),
            include_bytes!("../sheets/theme-6.png"),
            include_bytes!("../sheets/theme-7.png"),
            include_bytes!("../sheets/theme-8.png"),
            include_bytes!("../sheets/theme-9.png"),
        ];
        image::load_from_memory(data[t]).unwrap().into_rgba8()
    });
    let tile = imageops::crop_imm(src, i % 8 * 192, i / 8 * 192, 192, 192).to_image();
    let mut tile = imageops::resize(&tile, 256, 256, FilterType::Lanczos3);
    if t == 5 && (56..64).contains(&i) {
        let mut backing = hd(t, 0);
        for (x, y, p) in backing.enumerate_pixels_mut() {
            if x.min(255 - x).min(y.min(255 - y)) > 20 {
                *p = Rgba([14, 12, 32, 255]);
            }
        }
        imageops::overlay(&mut backing, &tile, 0, 0);
        tile = backing;
    }
    for (x, y, p) in tile.enumerate_pixels_mut() {
        let dx = 52. - x.min(255 - x) as f32;
        let dy = 52. - y.min(255 - y) as f32;
        let a = (53. - dx.max(0.).hypot(dy.max(0.))).clamp(0., 1.);
        if dx.max(0.).hypot(dy.max(0.)) < 36. && x.min(255 - x).min(y.min(255 - y)) > 14 {
            p[3] = 255;
        }
        p[3] = (p[3] as f32 * a) as u8;
    }
    Some(tile)
}
const EXTRAS: [&str; 8] = [
    "Explorer",
    "Google Chrome",
    "Prizrak-Box",
    "Bongo Cat",
    "Discord",
    "Phone Link",
    "ChatGPT",
    "Спектр",
];
fn title(name: &str) -> &str {
    match name {
        "@pdf" => "PDF",
        "@image" => "Изображение",
        "@doc" => "Документ",
        "@file" => "Файл",
        "Explorer" => "Проводник",
        "Phone Link" => "Связь с телефоном",
        _ => name,
    }
}
impl Gallery {
    pub fn catalogue(&mut self, ui: &mut Ui, active: usize) -> Option<usize> {
        let choice = self.browse.get_or_insert(active);
        let mut apply = None;
        ui.horizontal_wrapped(|ui| {
            for (i, def) in themes::THEMES.iter().enumerate() {
                ui.selectable_value(choice, i, RichText::new(def.0).color(themes::color(def.4)));
            }
        });
        let t = *choice;
        ui.add_space(6.);
        ui.horizontal_wrapped(|ui| {
            if ui
                .add(
                    Button::new(
                        RichText::new(format!(
                            "Применить «{}» ко всем значкам",
                            themes::THEMES[t].0
                        ))
                        .strong()
                        .color(BG),
                    )
                    .fill(MINT),
                )
                .clicked()
            {
                apply = Some(t)
            }
            ui.label(format!(
                "Сейчас · {}     72 значка × 10 тем",
                themes::THEMES[active].0
            ));
        });
        ui.add_space(7.);
        let gap = 6.;
        let cols = ((ui.available_width() + gap) / 55.).floor().clamp(4., 12.) as usize;
        let side = ((ui.available_width() + gap) / cols as f32 - gap).min(68.);
        if self.sheet.as_ref().is_none_or(|(id, _)| *id != t) {
            let mut atlas = RgbaImage::new(12 * 96, 6 * 96);
            for (i, name) in PACK_NAMES.iter().chain(EXTRAS.iter()).enumerate() {
                let im = if i < 64 {
                    collection(t, name).unwrap()
                } else {
                    hd(t, (i - 64) as u32)
                };
                imageops::overlay(
                    &mut atlas,
                    &imageops::resize(&im, 96, 96, FilterType::Lanczos3),
                    (i % 12 * 96) as i64,
                    (i / 12 * 96) as i64,
                );
            }
            self.sheet = Some((
                t,
                ui.ctx().load_texture(
                    "collection",
                    ColorImage::from_rgba_unmultiplied([1152, 576], atlas.as_raw()),
                    TextureOptions::LINEAR,
                ),
            ));
        }
        let tex = &self.sheet.as_ref().unwrap().1;
        ui.scope(|ui| {
            ui.spacing_mut().item_spacing = vec2(gap, gap);
            let (rect, _) = ui.allocate_exact_size(
                vec2(
                    (side + gap) * cols as f32 - gap,
                    (side + gap) * 72usize.div_ceil(cols) as f32 - gap,
                ),
                Sense::hover(),
            );
            for (i, name) in PACK_NAMES.iter().chain(EXTRAS.iter()).enumerate() {
                let uv = Rect::from_min_size(
                    pos2((i % 12) as f32 / 12., (i / 12) as f32 / 6.),
                    vec2(1. / 12., 1. / 6.),
                );
                let r = Rect::from_min_size(
                    rect.min + vec2((i % cols) as f32, (i / cols) as f32) * (side + gap),
                    Vec2::splat(side),
                );
                ui.painter().image(tex.id(), r, uv, Color32::WHITE);
                if self.animate && ui.is_rect_visible(r) {
                    self.motion.draw(
                        ui.painter(),
                        r,
                        t,
                        icon_motion::phase(ui.input(|s| s.time as f32), i),
                    );
                }
                ui.interact(r, ui.id().with(i), Sense::hover())
                    .on_hover_ui(|ui| {
                        ui.add(Image::new((tex.id(), Vec2::splat(88.))).uv(uv));
                        ui.label(title(name));
                    });
            }
        });
        ui.separator();
        apply
    }
}
#[test]
#[ignore]
fn export_collection() {
    let mut seen = std::collections::HashSet::new();
    let mut overview = RgbaImage::new(24 * 48, 30 * 48);
    for (t, def) in themes::THEMES.iter().enumerate() {
        let dir = Path::new("target/AllIcons").join(format!("{:02} - {}", t + 1, def.0));
        fs::create_dir_all(&dir).unwrap();
        for (i, name) in PACK_NAMES.iter().chain(EXTRAS.iter()).enumerate() {
            let im = if i < 64 {
                collection(t, name).unwrap()
            } else {
                hd(t, (i - 64) as u32)
            };
            assert_eq!(im.dimensions(), (256, 256));
            assert!(im.get_pixel(128, 128)[3] > 220);
            let tiny = imageops::resize(&im, 46, 46, FilterType::Lanczos3);
            assert!(seen.insert(tiny.as_raw().clone()), "duplicate {t} {name}");
            imageops::overlay(
                &mut overview,
                &tiny,
                ((t % 2 * 12 + i % 12) * 48) as i64,
                ((t / 2 * 6 + i / 12) * 48) as i64,
            );
            let ico = icon_editor::encode(DynamicImage::ImageRgba8(im)).unwrap();
            assert!(image::load_from_memory(&ico).is_ok());
            fs::write(dir.join(format!("{}.ico", title(name))), ico).unwrap();
        }
        println!("{}", def.0);
    }
    overview.save("../Spectrum-720.png").unwrap();
    assert_eq!(seen.len(), 720)
}
