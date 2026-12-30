use super::*;
use windows::{
    core::{HSTRING, PWSTR},
    Win32::{System::Com::CoTaskMemFree, UI::Shell::*},
};
pub const NAMES: [&str; 4] = [
    "Игры и лаунчеры",
    "Творчество и 3D",
    "Программы и утилиты",
    "Общение и медиа",
];
const FILE: &str = "folder-pack.json";
type Res<T> = std::result::Result<T, Box<dyn std::error::Error>>;
fn mix(a: [u8; 3], b: [u8; 3], t: f32) -> [u8; 3] {
    std::array::from_fn(|i| (a[i] as f32 + (b[i] as f32 - a[i] as f32) * t.clamp(0., 1.)) as u8)
}
fn rgb(n: u32) -> [u8; 3] {
    [(n >> 16) as u8, (n >> 8) as u8, n as u8]
}
fn render(theme: usize, kind: usize) -> image::RgbaImage {
    {
        if let Some(im) = app_icons::collection(theme, NAMES[kind]) {
            return im;
        }
    }
    let (_, _, low, mid, high, _) = themes::THEMES[theme];
    let (low, mid, high) = (rgb(low), rgb(mid), rgb(high));
    let accent = mix(
        high,
        rgb([0x59dfff, 0xb998ff, 0x65ffbf, 0xffb1d5][kind]),
        if theme == 6 {
            0.
        } else if theme == 3 {
            0.64
        } else {
            0.22
        },
    );
    let white = [255; 3];
    let base = app_icons::hd(theme, 0);
    image::RgbaImage::from_fn(256, 256, |u, v| {
        let x = u as f32;
        let y = v as f32;
        let rect = |cx: f32, cy: f32, w: f32, h: f32, r: f32| {
            let a = (x - cx).abs() - w * 0.5 + r;
            let b = (y - cy).abs() - h * 0.5 + r;
            a.max(0.).hypot(b.max(0.)) + a.max(b).min(0.) - r
        };
        let mut p = *base.get_pixel(u, v);
        if (x - 128.).hypot(y - 151.) < 65. {
            let mut col = mix(low, mid, 0.25);
            let dx = x - 128.;
            let dy = y - 151.;
            let ax = dx.abs();
            let ay = dy.abs();
            let dot = |a: f32, b: f32, r: f32| (dx - a).hypot(dy - b) < r;
            let symbol = match kind {
                0 => {
                    let body = rect(128., 146., 107., 59., 27.) < 0.
                        || ((ax - 39. - dy * 0.23).hypot((dy - 11.).clamp(-99., 0.)) < 18.
                            && dy < 22.)
                        || (ax - 44.).hypot(dy - 21.) < 17.;
                    body && !(rect(101., 146., 29., 8., 3.) < 0.
                        || rect(101., 146., 8., 29., 3.) < 0.
                        || dot(21., 0., 6.)
                        || dot(36., -11., 6.))
                }
                1 => {
                    let edge = (ay + ax * 0.55).max(ax * 1.14);
                    edge < 55.
                        && (edge > 45. || (dy + ax * 0.55).abs() < 5. || dx.abs() < 5. && dy > 0.)
                }
                2 => [-28., 0., 28.].iter().enumerate().any(|(i, &b)| {
                    let a = [-20., 22., -6.][i];
                    (rect(128., 151. + b, 101., 8., 4.) < 0. || dot(a, b, 13.)) && !dot(a, b, 5.)
                }),
                _ => {
                    let body = rect(128., 145., 105., 75., 29.) < 0.
                        || (dy > 16. && dy < 46. && dx > -34. && dx < 12. - dy);
                    body && ![-24., 0., 24.].iter().any(|&a| dot(a, -6., 7.))
                }
            };
            if symbol {
                col = mix(white, accent, 0.07 + 0.22 * (dy + 52.) / 105.)
            }
            p = image::Rgba([col[0], col[1], col[2], 255]);
        }
        p
    })
}
pub fn root() -> Res<PathBuf> {
    unsafe {
        let p = SHGetKnownFolderPath(&FOLDERID_Desktop, KF_FLAG_DEFAULT, None)?;
        let s = p.to_string();
        CoTaskMemFree(Some(p.0.cast()));
        Ok(PathBuf::from(s?))
    }
}
fn assign(folder: &Path, icon: Option<&Path>) -> Res<()> {
    let mut path = system::wide(&icon.unwrap_or(Path::new("")).to_string_lossy());
    let mut cfg = SHFOLDERCUSTOMSETTINGS {
        dwSize: std::mem::size_of::<SHFOLDERCUSTOMSETTINGS>() as u32,
        dwMask: FCSM_ICONFILE,
        pszIconFile: if icon.is_some() {
            PWSTR(path.as_mut_ptr())
        } else {
            PWSTR::null()
        },
        cchIconFile: path.len() as u32,
        ..Default::default()
    };
    let folder = HSTRING::from(folder.as_os_str());
    unsafe {
        SHGetSetFolderCustomSettings(&mut cfg, &folder, FCS_FORCEWRITE)?;
        SHChangeNotify(
            SHCNE_UPDATEITEM,
            SHCNF_PATHW,
            Some(folder.as_ptr().cast()),
            None,
        );
    }
    Ok(())
}
fn path(t: usize, k: usize) -> PathBuf {
    prefs().join("folder-icons").join(if t == 0 {
        format!("ice-v2-{k}.ico")
    } else {
        format!("collection-v3-{t}-{k}.ico")
    })
}
fn prepare(t: usize, k: usize) -> Res<PathBuf> {
    let dest = path(t, k);
    if !dest.exists() {
        fs::create_dir_all(dest.parent().unwrap())?;
        let bytes = icon_editor::encode(image::DynamicImage::ImageRgba8(render(t, k)))?;
        fs::write(&dest, bytes)?;
    }
    Ok(dest)
}
fn current() -> Option<usize> {
    load(FILE)["theme"]
        .as_u64()
        .map(|n| n as usize)
        .filter(|n| *n < 10)
}
pub fn apply(next: Option<usize>) -> Res<()> {
    let root = root()?;
    let prev = current();
    let mut jobs = vec![];
    for (i, name) in NAMES.iter().enumerate() {
        let folder = root.join(name);
        if !folder.is_dir() || folder.is_symlink() {
            return Err(format!("Папка «{name}» не найдена").into());
        }
        let ini = folder.join("desktop.ini");
        if ini.exists() {
            let bytes = fs::read(&ini)?;
            let s = String::from_utf16_lossy(
                &bytes
                    .chunks_exact(2)
                    .map(|p| u16::from_le_bytes([p[0], p[1]]))
                    .collect::<Vec<_>>(),
            )
            .to_lowercase();
            let text = format!("{} {}", s, String::from_utf8_lossy(&bytes).to_lowercase());
            if (text.contains("iconresource=") || text.contains("iconfile="))
                && !text.contains("folder-icons")
            {
                return Err(format!("У папки «{name}» уже есть свой значок").into());
            }
        }
        jobs.push((folder, next.map(|t| prepare(t, i)).transpose()?));
    }
    let result = (|| -> Res<()> {
        for (folder, ico) in &jobs {
            assign(folder, ico.as_deref())?;
        }
        save(FILE, &json!({"theme":next,"previous":prev}))?;
        Ok(())
    })();
    if result.is_err() {
        for (i, (folder, _)) in jobs.iter().enumerate() {
            let _ = assign(folder, prev.map(|t| path(t, i)).as_deref());
        }
    }
    result
}
pub fn gallery(
    ui: &mut Ui,
    tex: &mut std::collections::HashMap<String, TextureHandle>,
    theme: usize,
    status: &mut String,
) -> bool {
    let mut changed = false;
    ui.collapsing("Наборы значков для папок · 10 тем",|ui|{
let active=current();
ui.label("Игры и лаунчеры   •   Творчество и 3D   •   Программы и утилиты   •   Общение и медиа");
let mut choice=None;
ui.horizontal_wrapped(|ui|{
if ui.button("Как в текущей теме").clicked(){choice=Some(Some(theme))}
if ui.add_enabled(active.is_some(),Button::new("Стандартные папки")).clicked(){choice=Some(None)}
if let Some(prev)=load(FILE)["previous"].as_u64().filter(|n|*n<10){
if ui.button("Вернуть прошлый набор").clicked(){choice=Some(Some(prev as usize))}
}
});
for (t,def) in themes::THEMES.iter().enumerate(){
ui.horizontal(|ui|{
ui.add_sized([170.,44.],Label::new(RichText::new(def.0).color(themes::color(def.4))));
for (i,name) in NAMES.iter().enumerate(){
let img=tex.entry(format!("pack-{t}-{i}")).or_insert_with(||{
let data=render(t,i);ui.ctx().load_texture(format!("pack-{t}-{i}"),ColorImage::from_rgba_unmultiplied([256,256],data.as_raw()),TextureOptions::LINEAR)});
ui.image((img.id(),vec2(48.,48.))).on_hover_text(*name);
}
if ui.button(if active==Some(t){"Применён"}else{"Применить"}).clicked(){choice=Some(Some(t))}
});
}
if let Some(t)=choice{
match apply(t){Ok(())=>{*status="Значки четырёх папок обновлены".into();changed=true},Err(e)=>*status=e.to_string()}
}
});
    changed
}
#[test]
fn all_icons() {
    for i in 0..10 {
        for k in 0..4 {
            let img = render(i, k);
            assert_eq!(img.get_pixel(0, 0)[3], 0);
            assert_eq!(img.get_pixel(128, 128)[3], 255);
        }
    }
}
#[test]
#[ignore]
fn test_folder() {
    let dir = std::env::current_dir()
        .unwrap()
        .join("target/folder-preview");
    fs::create_dir_all(&dir).unwrap();
    let mut sheet = image::RgbaImage::new(1024, 256);
    for i in 0..4 {
        image::imageops::overlay(&mut sheet, &render(3, i), i as i64 * 256, 0);
    }
    sheet.save("target/folders.png").unwrap();
    let ico = prepare(3, 0).unwrap();
    assign(&dir, Some(&ico)).unwrap();
    assign(&dir, None).unwrap();
}
