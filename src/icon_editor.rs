use super::*;
use windows::{
    core::{w, Interface, HSTRING},
    Win32::{Foundation::HWND, System::Com::*, UI::Shell::*},
};
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
const INFO: &str = "icon-history.json";
pub struct Init(bool);
impl Drop for Init {
    fn drop(&mut self) {
        if self.0 {
            unsafe { CoUninitialize() }
        }
    }
}
pub fn init() -> Init {
    Init(unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok() })
}
pub unsafe fn pick_kind(kind: u8) -> Result<Option<PathBuf>> {
    let dlg: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)?;
    dlg.SetOptions(
        dlg.GetOptions()? | FOS_FORCEFILESYSTEM | FOS_FILEMUSTEXIST | FOS_NODEREFERENCELINKS,
    )?;
    if kind == 4 {
        dlg.SetOptions(dlg.GetOptions()? | FOS_PICKFOLDERS)?;
        dlg.SetTitle(w!("Папка для панели приложений"))?;
    } else {
        let (title, mask) = if kind == 3 {
            (w!("Набор Спектра"), w!("*.spectrum"))
        } else if kind == 2 {
            (w!("Выберите видео"), w!("*.mp4;*.mov;*.mkv;*.webm;*.avi"))
        } else if kind == 1 {
            (w!("Выбери картинку"), w!("*.png;*.jpg;*.jpeg;*.ico"))
        } else {
            (w!("Выбери ярлык Windows или Steam"), w!("*.lnk;*.url"))
        };
        dlg.SetTitle(title)?;
        dlg.SetFileTypes(&[Common::COMDLG_FILTERSPEC {
            pszName: title,
            pszSpec: mask,
        }])?;
    }
    let owner = if kind == 4 {
        "Спектр · Приложения"
    } else {
        "Спектр"
    };
    if let Err(e) = dlg.Show(HWND(system::window("", owner))) {
        if e.code().0 == 0x800704c7u32 as i32 {
            return Ok(None);
        }
        return Err(e.into());
    }
    let p = dlg.GetResult()?.GetDisplayName(SIGDN_FILESYSPATH)?;
    let path = p.to_string();
    CoTaskMemFree(Some(p.0.cast()));
    Ok(Some(PathBuf::from(path?)))
}
fn icon(path: &Path) -> Result<Vec<u8>> {
    if path
        .extension()
        .is_some_and(|s| s.eq_ignore_ascii_case("ico"))
    {
        let bytes = fs::read(path)?;
        if !bytes.starts_with(&[0, 0, 1, 0]) || bytes.len() < 22 {
            return Err("Некорректный ICO".into());
        }
        return Ok(bytes);
    }
    encode(image::open(path)?)
}
pub fn encode(img: image::DynamicImage) -> Result<Vec<u8>> {
    let mut data = vec![0, 0, 1, 0, 7, 0];
    let mut payload = vec![];
    for n in [16u32, 24, 32, 48, 64, 128, 256] {
        let im = img
            .resize(n, n, image::imageops::FilterType::Lanczos3)
            .into_rgba8();
        let mut square = image::RgbaImage::new(n, n);
        image::imageops::overlay(
            &mut square,
            &im,
            ((n - im.width()) / 2) as i64,
            ((n - im.height()) / 2) as i64,
        );
        let mut buf = std::io::Cursor::new(Vec::new());
        square.write_to(&mut buf, image::ImageFormat::Png)?;
        let png = buf.into_inner();
        data.extend([n as u8, n as u8, 0, 0, 1, 0, 32, 0]);
        data.extend((png.len() as u32).to_le_bytes());
        data.extend((118 + payload.len() as u32).to_le_bytes());
        payload.extend(png);
    }
    data.extend(payload);
    Ok(data)
}
fn update_url(src: &str, ico: &str) -> Result<String> {
    let mut out = String::new();
    let mut inside = false;
    let mut found = false;
    for l in src.lines() {
        if l.trim().starts_with('[') {
            inside = l.trim().eq_ignore_ascii_case("[InternetShortcut]");
            if inside {
                found = true;
                out.push_str(&format!("{l}\r\nIconFile={ico}\r\nIconIndex=0\r\n"));
                continue;
            }
        }
        if inside
            && l.split_once('=').is_some_and(|(key, _)| {
                ["IconFile", "IconIndex"]
                    .iter()
                    .any(|k| key.trim().eq_ignore_ascii_case(k))
            })
        {
            continue;
        }
        out.push_str(l);
        out.push_str("\r\n");
    }
    if !found {
        return Err("Неверный формат URL".into());
    }
    Ok(out)
}
pub fn valid(path: &Path) -> bool {
    path.is_file()
        && path
            .extension()
            .is_some_and(|s| s.eq_ignore_ascii_case("lnk") || s.eq_ignore_ascii_case("url"))
}
pub fn notify(path: &Path) {
    let s = HSTRING::from(path.as_os_str());
    unsafe { SHChangeNotify(SHCNE_UPDATEITEM, SHCNF_PATHW, Some(s.as_ptr().cast()), None) }
}
pub fn write_icon(path: &Path, ico: &Path) -> Result<()> {
    if !valid(path) {
        return Err("Выбери файл .lnk или .url".into());
    }
    if path.extension().unwrap().eq_ignore_ascii_case("lnk") {
        unsafe {
            let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
            let file: IPersistFile = link.cast()?;
            let target = HSTRING::from(path.as_os_str());
            file.Load(&target, STGM_READWRITE)?;
            link.SetIconLocation(&HSTRING::from(ico.as_os_str()), 0)?;
            file.Save(&target, true)?;
        }
    } else {
        let bytes = fs::read(path)?;
        let ico = ico.to_string_lossy();
        let out = match std::str::from_utf8(&bytes) {
            Ok(src) => update_url(src, &ico)?.into_bytes(),
            Err(_) if ico.is_ascii() && !bytes.contains(&0) => {
                // Preserve the original single-byte code page outside the two icon fields.
                let src: String = bytes.iter().copied().map(char::from).collect();
                update_url(&src, &ico)?.chars().map(|ch| ch as u8).collect()
            }
            _ => return Err("Неподдерживаемая кодировка ярлыка".into()),
        };
        fs::write(path, out)?;
    }
    notify(path);
    Ok(())
}
fn edit(undo: bool) -> Result<String> {
    let _init = init();
    let mut history = load(INFO);
    if undo {
        let path = PathBuf::from(txt(&history["path"]));
        let dir = prefs().join("custom-icons").join(txt(&history["id"]));
        if !valid(&path) || fs::read(&path)? != fs::read(dir.join("after"))? {
            return Err("Ярлык перемещён или изменился. Возврат отменён.".into());
        }
        fs::copy(dir.join("before"), &path)?;
        notify(&path);
        save(INFO, &json!({}))?;
        return Ok("Прежний значок восстановлен".into());
    }
    let Some(path) = (unsafe { pick_kind(0)? }) else {
        return Ok("Отменено".into());
    };
    if !valid(&path) {
        return Err("Выбери ярлык".into());
    }
    let Some(image) = (unsafe { pick_kind(1)? }) else {
        return Ok("Отменено".into());
    };
    let bytes = icon(&image)?;
    let id = Local::now().format("%Y%m%d-%H%M%S-%f").to_string();
    let dir = prefs().join("custom-icons").join(&id);
    fs::create_dir_all(&dir)?;
    let ico = dir.join("icon.ico");
    fs::write(&ico, bytes)?;
    let backup = dir.join("before");
    fs::copy(&path, &backup)?;
    history = json!({"path":path,"id":id});
    let result = (|| -> Result<()> {
        write_icon(&path, &ico)?;
        fs::copy(&path, dir.join("after"))?;
        save(INFO, &history)?;
        Ok(())
    })();
    if let Err(e) = result {
        if fs::read(&path).ok() != fs::read(&backup).ok() {
            fs::copy(&backup, &path)?;
            notify(&path)
        }
        return Err(e);
    }
    Ok(format!(
        "Значок изменён · {}",
        path.file_stem().unwrap().to_string_lossy()
    ))
}
pub fn tools(ui: &mut Ui, status: &mut String) -> bool {
    let mut changed = false;
    ui.horizontal_wrapped(|ui| {
        let change = ui
            .button("Изменить значок…")
            .on_hover_text("Сначала выбери ярлык .lnk или .url, затем PNG, JPG или ICO")
            .clicked();
        let undo = ui.button("Вернуть последний значок").clicked();
        if change || undo {
            match edit(undo) {
                Ok(s) => {
                    changed = s != "Отменено";
                    *status = s
                }
                Err(e) => *status = e.to_string(),
            }
        }
    });
    changed
}
#[test]
#[ignore]
fn shortcut_copy() {
    let _init = init();
    let root = std::env::current_dir().unwrap();
    let copy = root.join("target/icon-test.lnk");
    let ico = root.join("spectrum.ico");
    write_icon(&copy, &ico).unwrap();
    unsafe {
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).unwrap();
        let file: IPersistFile = link.cast().unwrap();
        file.Load(&HSTRING::from(copy.as_os_str()), STGM_READ)
            .unwrap();
        let mut path = [0u16; 512];
        link.GetIconLocation(&mut path, &mut 0).unwrap();
        assert_eq!(
            String::from_utf16_lossy(&path[..path.iter().position(|v| *v == 0).unwrap()]),
            ico.to_string_lossy()
        );
    }
}
#[test]
fn url_icon() {
    let s = update_url(
        "[InternetShortcut]\nURL=steam://rungameid/1\nIconIndex=4\nIconFile=old",
        "new.ico",
    )
    .unwrap();
    assert!(s.contains("URL=steam://rungameid/1"));
    assert!(!s.contains("old"));
    assert_eq!(s.matches("IconFile=").count(), 1);
    assert!(icon(Path::new("spectrum.png"))
        .unwrap()
        .starts_with(&[0, 0, 1, 0, 7, 0]));
}
