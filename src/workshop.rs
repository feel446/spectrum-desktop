use super::*;
pub fn clean(v: &Value) -> Result<Value, String> {
    let mut out = json!({});
    let idx = v["theme"]
        .as_u64()
        .filter(|x| *x < 10)
        .ok_or("Неизвестная тема")?;
    out["theme"] = json!(idx);
    for key in ["icon_theme", "wall_scene"] {
        out[key] = json!(v[key].as_u64().filter(|n| *n < 10).unwrap_or(idx));
    }
    let cursor = txt(&v["pointer_id"]);
    out["pointer_id"] = json!(
        themes::THEMES
            .iter()
            .find(|t| t.5 == cursor)
            .unwrap_or(&themes::THEMES[idx as usize])
            .5
    );
    for key in [
        "pointer_motion",
        "animate_bar",
        "animate_desktop",
        "widget_left",
        "clock_seconds",
        "mono",
        "island",
        "island_music",
        "island_power",
        "island_volume",
        "island_right",
    ] {
        if let Some(b) = v[key].as_bool() {
            out[key] = json!(b);
        }
    }
    for (k, min, max) in [
        ("fx_speed", 25, 250),
        ("fx_fps", 10, 60),
        ("fx_wind", -180, 180),
        ("fx_density", 10, 500),
        ("parallax", 0, 10),
        ("smoothing", 0, 97),
        ("wall_filter", 0, 6),
        ("widget_style", 0, 3),
        ("widget_scale", 60, 180),
        ("widget_alpha", 0, 255),
        ("glow", 0, 100),
        ("island_time", 1, 10),
    ] {
        if let Some(n) = v[k].as_i64() {
            out[k] = json!(n.clamp(min, max));
        }
    }
    for (id, _) in widgets::ITEMS {
        out["widgets"][id] = json!(v["widgets"][id] == true);
        let pos = &v["widget_positions"][id];
        if let (Some(x), Some(y)) = (pos[0].as_f64(), pos[1].as_f64()) {
            out["widget_positions"][id] = json!([x.clamp(0., 1.), y.clamp(0., 1.)]);
        }
    }
    let mut effects = vec![];
    for name in v["effects"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
    {
        if (tray::EFFECTS.contains(&name) || (0..10).any(|i| name == format!("theme-{i}")))
            && !effects.contains(&name)
        {
            effects.push(name);
        }
    }
    out["effects"] = json!(effects);
    out["live_wall"] = json!(true);
    out["slideshow"] = json!(false);
    Ok(out)
}
fn folder() -> PathBuf {
    prefs().join("Workshop")
}
pub fn store(v: &Value) -> Result<String, String> {
    let d = folder();
    fs::create_dir_all(&d).map_err(|e| e.to_string())?;
    let body = clean(v)?;
    let name = format!(
        "{} {}.spectrum",
        themes::THEMES[themes::index(&body)].0,
        Local::now().format("%Y-%m-%d %H-%M-%S-%3f")
    );
    fs::write(
        d.join(&name),
        serde_json::to_vec_pretty(&json!({"spectrum":1,"look":body})).unwrap(),
    )
    .map_err(|e| e.to_string())?;
    Ok(name)
}
pub fn read(path: &Path) -> Result<Value, String> {
    use std::io::Read;
    let mut data = Vec::new();
    fs::File::open(path)
        .and_then(|f| f.take(65537).read_to_end(&mut data))
        .map_err(|e| e.to_string())?;
    if data.len() > 65536 {
        return Err("Размер набора больше 64 КБ".into());
    }
    let v: Value = serde_json::from_slice(&data).map_err(|_| "Неверный формат набора")?;
    if v["spectrum"] != 1 {
        return Err("Неизвестная версия набора".into());
    }
    clean(&v["look"])
}
fn lockscreen(idx: usize) -> Result<(), String> {
    use windows::{
        core::HSTRING, Storage::StorageFile,
        System::UserProfile::UserProfilePersonalizationSettings as Personal,
    };
    let file = prefs().join(format!("lock-{idx}.png"));
    wall::still(idx, 1920, 1080)
        .save(&file)
        .map_err(|e| e.to_string())?;
    let run = || -> windows::core::Result<bool> {
        let _com = icon_editor::init();
        if !Personal::IsSupported()? {
            return Ok(false);
        }
        let image = StorageFile::GetFileFromPathAsync(&HSTRING::from(file.as_os_str()))?.get()?;
        Personal::Current()?
            .TrySetLockScreenImageAsync(&image)?
            .get()
    };
    if run().map_err(|e| e.to_string())? {
        Ok(())
    } else {
        Err("Windows не разрешила сменить экран блокировки".into())
    }
}
pub fn ui(ui: &mut Ui, s: &Value, status: &mut String) -> Option<Value> {
    let mut apply = None;
    studio::card().show(ui, |ui| {
        ui.set_min_width(ui.available_width());
        ui.heading("Мастерская");
        ui.label("Локальные наборы .spectrum · без заметок, города, путей и личных медиа");
        ui.horizontal_wrapped(|ui| {
            if ui.button("Экспорт оформления").clicked() {
                *status = store(&load("settings.json"))
                    .map(|n| format!("Сохранено · {n}"))
                    .unwrap_or_else(|e| e);
            }
            if ui.button("Импорт файла…").clicked() {
                let _init = icon_editor::init();
                match unsafe { icon_editor::pick_kind(3) } {
                    Ok(Some(p)) => *status = read(&p).and_then(|v| store(&v)).unwrap_or_else(|e| e),
                    Err(e) => *status = e.to_string(),
                    _ => (),
                }
            }
            if ui.button("Открыть папку").clicked() {
                let d = folder();
                let _ = fs::create_dir_all(&d);
                let _ = Command::new("explorer.exe").arg(d).spawn();
            }
        });
        let files = ui.id().with("packs");
        let mut list = ui.data(|d| d.get_temp::<Vec<PathBuf>>(files));
        if ui.button("Обновить список").clicked() || list.is_none() {
            let mut rows: Vec<_> = folder()
                .read_dir()
                .into_iter()
                .flatten()
                .flatten()
                .map(|e| e.path())
                .filter(|p| p.extension().is_some_and(|e| e == "spectrum") && !p.is_symlink())
                .take(200)
                .collect();
            rows.sort();
            ui.data_mut(|d| d.insert_temp(files, rows.clone()));
            list = Some(rows);
        }
        for path in list.unwrap_or_default() {
            ui.horizontal_wrapped(|ui| {
                ui.label(path.file_stem().unwrap_or_default().to_string_lossy());
                if ui.button("Применить набор").clicked() {
                    match read(&path) {
                        Ok(mut v) => {
                            for key in ["match_taskbar_icons", "desktop_live", "cosmic_art"] {
                                v[key] = s[key].clone();
                            }
                            apply = Some(v)
                        }
                        Err(e) => *status = e,
                    }
                }
            });
        }
        ui.separator();
        if ui
            .button("На экран блокировки · картинка текущей сцены")
            .clicked()
        {
            *status = lockscreen(wall::index(s))
                .err()
                .unwrap_or_else(|| "Экран блокировки обновлён".into());
        }
    });
    apply
}
#[test]
fn no_private_data() {
    let x=clean(&json!({"theme":3,"weather_city":"private","note":"private","tray_still":"private","video_path":"private","fx_fps":0,"effects":["snow","private"],"widgets":{"note":true}})).unwrap();
    assert!(!x.to_string().contains("private"));
    assert_eq!(x["fx_fps"], 10);
    assert!(clean(&json!({"theme":11})).is_err());
}
