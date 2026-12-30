use super::*;

fn path() -> Result<PathBuf, String> {
    let root =
        PathBuf::from(std::env::var_os("LOCALAPPDATA").ok_or("Нет LOCALAPPDATA")?).join("Packages");
    fs::read_dir(root)
        .map_err(|e| e.to_string())?
        .flatten()
        .filter(|e| {
            e.file_name()
                .to_string_lossy()
                .ends_with(".TranslucentTB_v826wp6bftszj")
        })
        .map(|e| e.path().join("RoamingState/settings.json"))
        .find(|p| p.is_file())
        .ok_or_else(|| "Запусти TranslucentTB для настройки прозрачности".into())
}
fn parse(raw: &str) -> Result<(&str, Value), String> {
    let (header, body) = raw.split_at(raw.find('{').ok_or("Нет настроек TranslucentTB")?);
    Ok((
        header,
        serde_json::from_str(body).map_err(|e| e.to_string())?,
    ))
}
fn channels(s: &Value) -> Option<[u8; 4]> {
    let code = s["desktop_appearance"]["color"]
        .as_str()?
        .strip_prefix('#')?;
    if !code.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let expanded = match code.len() {
        3 | 4 => code.chars().flat_map(|c| [c, c]).collect::<String>(),
        6 | 8 => code.into(),
        _ => return None,
    };
    let mut rgba = [255; 4];
    for (i, p) in expanded.as_bytes().chunks_exact(2).enumerate() {
        rgba[i] = u8::from_str_radix(std::str::from_utf8(p).ok()?, 16).ok()?;
    }
    Some(rgba)
}
fn percent(s: &Value) -> Option<u32> {
    match s["desktop_appearance"]["accent"].as_str()? {
        "opaque" => Some(0),
        "clear" | "blur" | "acrylic" => Some(((255 - channels(s)?[3] as u32) * 100 + 127) / 255),
        _ => None,
    }
}
pub const COLORS: [(&str, u32); 12] = [
    ("Чёрный", 0),
    ("Графит", 0x232733),
    ("Белый", 0xffffff),
    ("Синий", 0x2454ee),
    ("Ледяной", 0x69cdff),
    ("Бирюзовый", 0x10cfc3),
    ("Зелёный", 0x16b871),
    ("Фиолетовый", 0x8744ed),
    ("Розовый", 0xff62bd),
    ("Красный", 0xe02642),
    ("Оранжевый", 0xff7019),
    ("Золотой", 0xffc247),
];
pub const MODES: [(&str, &str, u32); 6] = [
    ("Без размытия", "clear", 0),
    ("Лёгкое", "blur", 6),
    ("Среднее", "blur", 15),
    ("Сильное", "blur", 30),
    ("Максимальное", "blur", 60),
    ("Акрил", "acrylic", 0),
];
pub enum Change {
    Alpha(u32),
    Color(u32),
    Mode(usize),
}
fn rgb(s: &Value) -> Option<u32> {
    let [r, g, b, _] = channels(s)?;
    Some(u32::from_be_bytes([0, r, g, b]))
}
fn mode(s: &Value) -> Option<usize> {
    let a = &s["desktop_appearance"];
    MODES.iter().position(|&(_, key, r)| {
        a["accent"] == key && (r == 0 || a["blur_radius"].as_f64() == Some(r as f64))
    })
}
pub fn current() -> (Option<u32>, Option<u32>, Option<usize>) {
    let raw = path()
        .ok()
        .and_then(|f| fs::read_to_string(f).ok())
        .unwrap_or_default();
    let s = parse(&raw).map(|p| p.1).unwrap_or_default();
    (percent(&s), rgb(&s), mode(&s))
}
fn edit(raw: &str, change: Change) -> Result<String, String> {
    let (head, mut s) = parse(raw)?;
    let mut color = rgb(&s).ok_or("Проверь цвет панели в TranslucentTB")?;
    let mut alpha = channels(&s).unwrap()[3];
    let app = &mut s["desktop_appearance"];
    if app["accent"] == "opaque" {
        alpha = 255
    }
    if !matches!(txt(&app["accent"]), "blur" | "acrylic") {
        app["accent"] = json!("clear");
    }
    match change {
        Change::Alpha(n) if n <= 100 => alpha = (((100 - n) * 255 + 50) / 100) as u8,
        Change::Color(c) if c <= 0xffffff => {
            color = c;
            if alpha == 0 {
                alpha = 77;
            }
        }
        Change::Mode(n) => {
            let &(_, key, r) = MODES.get(n).ok_or("Неизвестный режим")?;
            app["accent"] = json!(key);
            if r > 0 {
                app["blur_radius"] = json!(r as f64);
            }
            if n != 0 && alpha == 255 {
                alpha = 77;
            }
        }
        _ => return Err("Проверь параметры панели".into()),
    }
    app["color"] = json!(format!("#{color:06X}{alpha:02X}"));
    app["show_line"] = json!(false);
    Ok(format!(
        "{}{}\n",
        head,
        serde_json::to_string_pretty(&s).map_err(|e| e.to_string())?
    ))
}
fn choose() -> Result<Option<u32>, String> {
    use windows_sys::Win32::UI::Controls::Dialogs::*;
    let mut custom = [0u32; 16];
    for (slot, (_, c)) in custom.iter_mut().zip(COLORS) {
        *slot = c.swap_bytes() >> 8;
    }
    let mut picker: CHOOSECOLORW = unsafe { std::mem::zeroed() };
    picker.lStructSize = std::mem::size_of_val(&picker) as u32;
    picker.Flags = CC_FULLOPEN | CC_RGBINIT;
    picker.lpCustColors = custom.as_mut_ptr();
    picker.rgbResult = current().1.unwrap_or(0).swap_bytes() >> 8;
    if unsafe { ChooseColorW(&mut picker) } == 0 {
        let code = unsafe { CommDlgExtendedError() };
        if code != 0 {
            return Err(format!("Ошибка выбора цвета {code}"));
        }
        return Ok(None);
    }
    Ok(Some(picker.rgbResult.swap_bytes() >> 8))
}
pub fn palette() -> Option<[u32; 2]> {
    let t = themes::THEMES[themes::index(&load("settings.json"))];
    Some([t.2, t.3])
}
pub fn dispatch(id: u32) -> Result<(), String> {
    let change = match id {
        800..=810 => Change::Alpha((id - 800) * 10),
        820..=831 => Change::Color(COLORS[(id - 820) as usize].1),
        832 | 833 => Change::Color(palette().ok_or("Нет палитры темы")?[(id - 832) as usize]),
        839 => match choose()? {
            Some(c) => Change::Color(c),
            None => return Ok(()),
        },
        840..=845 => Change::Mode((id - 840) as usize),
        _ => return Err("Неизвестная команда".into()),
    };
    set(change)
}
pub fn set(n: Change) -> Result<(), String> {
    let f = path()?;
    let raw = fs::read_to_string(&f).map_err(|e| e.to_string())?;
    let next = edit(&raw, n)?;
    let backup = prefs().join("translucenttb-before-spectrum.json");
    if !backup.exists() {
        fs::write(&backup, &raw).map_err(|e| e.to_string())?;
    }
    let tmp = f.with_extension("spectrum.tmp");
    fs::write(&tmp, next)
        .and_then(|_| fs::rename(tmp, &f))
        .map_err(|e| e.to_string())
}
#[test]
fn levels() {
    let raw="// header\n{\"desktop_appearance\":{\"accent\":\"clear\",\"color\":\"#12345678\"},\"other\":7}";
    for n in (0..=100).step_by(10) {
        let data = edit(raw, Change::Alpha(n)).unwrap();
        let (header, s) = parse(&data).unwrap();
        assert_eq!(header, "// header\n");
        assert_eq!(s["other"], 7);
        assert_eq!(percent(&s), Some(n));
        assert!(txt(&s["desktop_appearance"]["color"]).starts_with("#123456"));
    }
    assert!(edit("{}", Change::Alpha(10)).is_err());
}

#[test]
fn combined() {
    let raw = r##"{"desktop_appearance":{"accent":"clear","color":"#00000000"}}"##;
    for (n, _) in MODES.iter().enumerate() {
        let a = edit(raw, Change::Color(0x123456)).unwrap();
        assert_eq!(percent(&parse(&a).unwrap().1), Some(70));
        let b = edit(&a, Change::Mode(n)).unwrap();
        let c = edit(&b, Change::Alpha(40)).unwrap();
        let s = parse(&c).unwrap().1;
        assert_eq!(
            (rgb(&s), percent(&s), mode(&s)),
            (Some(0x123456), Some(40), Some(n))
        );
    }
}
