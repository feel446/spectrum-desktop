use super::*;
use std::collections::HashMap;
const TABS: [&str; 13] = [
    "Темы и сцены",
    "Обои",
    "Курсоры",
    "Иконки",
    "Панель задач",
    "Эффекты",
    "Заставка",
    "Снежный шар",
    "Музыка",
    "Открытка",
    "Студия рабочего стола",
    "Steam Workshop",
    "Онлайн-мастерская",
];
pub fn card() -> Frame {
    Frame::new()
        .fill(CARD)
        .corner_radius(14)
        .inner_margin(16)
        .stroke(Stroke::new(1.0_f32, Color32::from_rgb(50, 56, 81)))
}
pub fn button(ui: &mut Ui, label: &str) -> bool {
    ui.add(
        Button::new(RichText::new(label).color(BG).strong())
            .fill(MINT)
            .corner_radius(9),
    )
    .clicked()
}
fn apply_pointer(item: &Value, motion: bool) -> std::io::Result<()> {
    let dir = base().join(txt(&item["dir"]));
    let mut files = item["files"].clone();
    if motion && txt(&item["id"]).starts_with("spectrum-") {
        for v in files
            .as_object_mut()
            .ok_or(std::io::ErrorKind::InvalidData)?
            .values_mut()
        {
            *v = json!(Path::new(txt(v)).with_extension("ani"));
        }
        return system::cursors(&dir, &files, &format!("{} · Анимация", txt(&item["title"])));
    }
    system::cursors(&dir, &files, txt(&item["title"]))
}
fn animated_selection(settings: &Value) -> Option<&str> {
    settings["pointer_id"]
        .as_str()
        .filter(|id| id.starts_with("spectrum-") && settings["pointer_motion"] != false)
}
pub fn restore_pointer(settings: &Value) -> Result<(), String> {
    let Some(id) = animated_selection(settings) else {
        return Ok(());
    };
    let catalog: Value =
        serde_json::from_str(include_str!("../catalog.json")).map_err(|e| e.to_string())?;
    let item = catalog["cursors"]
        .as_array()
        .and_then(|list| list.iter().find(|item| item["id"] == id))
        .ok_or_else(|| format!("Набор курсоров {id} не найден"))?;
    apply_pointer(item, true).map_err(|e| format!("Курсоры: {e}"))
}
#[test]
fn startup_pointer_selection() {
    let settings = json!({"pointer_id":"spectrum-4","pointer_motion":true,"theme":0});
    assert_eq!(animated_selection(&settings), Some("spectrum-4"));
    for c in [
        json!({"pointer_id":null}),
        json!({"pointer_id":"spectrum-4","pointer_motion":false}),
        json!({"pointer_id":"custom"}),
    ] {
        assert_eq!(animated_selection(&c), None);
    }
}
pub struct Studio {
    app_icons: app_icons::Gallery,
    desktop: desktop::Preview,
    options: [bool; 3],
    settings: Value,
    catalog: Value,
    tab: usize,
    prev: usize,
    status: String,
    textures: HashMap<String, TextureHandle>,

    show: Option<Child>,
    pause: bool,
    undo: Option<Value>,
    shake: f64,
    heart: f64,
    track: String,
    auto: bool,
    full: bool,

    testing: bool,
    steam: steam::Browser,
    online: online::Browser,
    draft: Value,
    tray_poll: Instant,
    headless: bool,
    slide: Instant,
    wall_tick: Option<usize>,
    slide_index: usize,
}
fn child(kind: &str) -> std::io::Result<Child> {
    Command::new(std::env::current_exe()?)
        .args([kind, &std::process::id().to_string()])
        .spawn()
}
fn stop(proc: &mut Option<Child>) {
    if let Some(mut item) = proc.take() {
        let _ = item.kill();
        let _ = item.wait();
    }
}
pub fn tray_action(id: u32) -> Result<(), String> {
    let mut app = Studio::new(&Context::default(), "--tray");
    if !app.settings["effects"].is_array() && !app.settings["theme"].is_number() {
        return Err("Проверь настройки Спектра".into());
    }
    app.settings["tray_revision"] = json!(std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_micros() as u64);
    if (100..110).contains(&id) {
        app.set_theme((id - 100) as usize);
    } else if (900..=905).contains(&id) || matches!(id, 910 | 911) {
        let s = &mut app.settings;
        if id == 911 {
            s["island"] = json!(s["island"] != true);
        } else if id == 910 {
            s["widget_left"] = json!(s["widget_left"] != true);
            s["widget_positions"] = json!({});
        } else {
            let key = widgets::ITEMS[(id - 900) as usize].0;
            s["widgets"][key] = json!(s["widgets"][key] != true);
        }
        save("settings.json", s)?;
        art::start_background(s)?;
    } else if id >= 300 {
        let s = &mut app.settings;
        match id {
            300..=309 | 320..=329 | 600..=605 => {
                let live = id < 310;
                if id >= 600 {
                    let file = txt(&app.catalog["WALLPAPERS"][(id - 600) as usize]["file"]);
                    system::wallpaper(&base().join("wallpapers").join(file))
                        .map_err(|e| e.to_string())?;
                    s["tray_still"] = json!(file);
                } else {
                    let i = (id % 10) as usize;
                    let (w, h, _) = system::screen();
                    let file = prefs().join(format!("theme-{i}.png"));
                    wall::still(i, w.clamp(320, 7680) as u32, h.clamp(240, 4320) as u32)
                        .save(&file)
                        .map_err(|e| e.to_string())?;
                    system::wallpaper(&file).map_err(|e| e.to_string())?;
                    s["tray_still"] = json!(i);
                    s["wall_scene"] = json!(i);
                }
                s["live_wall"] = json!(live);
                s["photo_on"] = json!(false);
                s["video_on"] = json!(false);
                s["slideshow"] = json!(false);
                save("settings.json", s)?;
                wall::sync(s, false)?;
            }
            400..=409 | 420..=429 | 700..=799 => {
                let items = app.catalog["cursors"].as_array().unwrap();
                let item = if id >= 700 {
                    items.get((id - 700) as usize)
                } else {
                    items
                        .iter()
                        .find(|x| x["id"] == themes::THEMES[(id % 10) as usize].5)
                }
                .ok_or("Набор не найден")?;
                let animated = id < 410;
                apply_pointer(item, animated).map_err(|e| e.to_string())?;
                s["pointer_id"] = item["id"].clone();
                if id < 700 {
                    s["pointer_motion"] = json!(animated);
                }
                save("settings.json", s)?;
            }
            450 => {
                let dir = PathBuf::from(std::env::var_os("WINDIR").ok_or("Нет папки Windows")?)
                    .join("Cursors");
                system::cursors(&dir, &app.catalog["defaults"], "Windows")
                    .map_err(|e| e.to_string())?;
                s["pointer_id"] = Value::Null;
                save("settings.json", s)?;
            }
            500..=509 => {
                let i = (id - 500) as usize;
                let report = app.app_icons.sync_theme(i);
                if report.starts_with("Ошибка") {
                    return Err(report);
                }
                let folders = packs::apply(Some(i));
                let bar = app_icons::taskbar(Some(i));
                s["icon_theme"] = json!(i);
                for key in ["desktop_live", "match_taskbar_icons", "cosmic_art"] {
                    s[key] = json!(true);
                }
                save("settings.json", s)?;
                art::start_background(s)?;
                folders.map_err(|e| e.to_string())?;
                if !bar.starts_with("Панель задач · обновлено") {
                    return Err(bar);
                }
            }
            _ => return Err("Нет такого набора".into()),
        }
    } else {
        tray::toggle(&mut app.settings, id);
        save("settings.json", &app.settings)?;
        art::start_background(&app.settings)?;
    }
    if app.status.contains("Ошибка")
        || app.status.starts_with("Обои:")
        || app.status.starts_with("Курсор:")
    {
        return Err(app.status.clone());
    }
    Ok(())
}
impl Studio {
    fn refresh_tray(&mut self) {
        if self.testing || self.headless {
            return;
        }
        let current = load("settings.json");
        if current["tray_revision"].is_number()
            && current["tray_revision"] != self.settings["tray_revision"]
        {
            self.settings = current;
            self.draft = Value::Null;
            self.pause = false;
            self.desktop.invalidate_icons();
            self.app_icons = Default::default();
            self.status = "Настройки обновлены из трея".into();
        }
    }
    pub fn new(ctx: &Context, arg: &str) -> Self {
        let mut settings = load("settings.json");
        if settings["match_app_icons"].is_null() {
            settings["match_app_icons"] = json!(true);
        }
        let catalog: Value = serde_json::from_str(include_str!("../catalog.json")).unwrap();
        let testing = arg == "--test";
        let auto = system::key(system::RUN)
            .and_then(|k| k.get_value::<String, _>("SpectrumDesktop"))
            .is_ok();
        let mut textures = HashMap::new();
        if arg != "--tray" {
            for dir in [base().join("assets")] {
                if let Ok(files) = dir.read_dir() {
                    for entry in files.flatten() {
                        let file = entry.path();
                        if file.extension().is_some_and(|s| s == "png") {
                            if let Some(texture) = image_file(ctx, &file) {
                                textures.insert(
                                    entry.file_name().to_string_lossy().to_string(),
                                    texture,
                                );
                            }
                        }
                    }
                }
            }
            for cursor in catalog["cursors"].as_array().unwrap() {
                let name = txt(&cursor["id"]);
                let preview = "preview-100.png";
                if let Some(texture) =
                    image_file(ctx, &base().join(txt(&cursor["dir"])).join(preview))
                {
                    textures.insert(name.to_string(), texture);
                }
            }
        }
        let mut app = Self {
            app_icons: Default::default(),
            desktop: Default::default(),
            options: serde_json::from_value(settings["theme_options"].clone())
                .unwrap_or([true, true, true]),
            catalog,
            settings,
            tab: 0,
            prev: 99,
            status: "Готово".into(),
            textures,

            show: None,
            pause: false,
            undo: None,
            shake: -10.,
            heart: -10.,
            track: String::new(),
            auto,
            full: false,

            testing,
            steam: Default::default(),
            online: Default::default(),
            draft: Value::Null,
            tray_poll: Instant::now(),
            headless: arg == "--tray",
            slide: Instant::now(),
            wall_tick: None,
            slide_index: 0,
        };
        if !testing && !app.headless {
            app.full = app.settings["fullscreen"] == true;
            if app.full {
                ctx.send_viewport_cmd(ViewportCommand::Fullscreen(true))
            }
            app.restart()
        }
        app
    }
    fn result<E: std::fmt::Display>(&mut self, result: Result<(), E>) {
        self.status = match result {
            Ok(()) => "Готово".into(),
            Err(e) => format!("Ошибка · {e}"),
        };
    }
    fn persist(&mut self) {
        if !self.testing {
            self.result(save("settings.json", &self.settings));
        }
    }
    fn restart(&mut self) {
        if !self.testing {
            if let Err(e) = wall::sync(&self.settings, self.pause) {
                self.status = format!("Ошибка обоев · {e}");
            }
        }

        if !self.testing {
            if let Err(e) = if self.headless {
                art::start_background(&self.settings)
            } else {
                art::sync_overlay(&self.settings, self.pause)
            } {
                self.status = format!("Ошибка эффектов · {e}");
            }
        }
    }
    fn scene(&mut self, effects: Value) {
        if effects != self.settings["effects"] {
            self.undo = Some(self.settings["effects"].clone());
            self.settings["effects"] = effects;
        }
        self.pause = false;
        self.persist();
        self.restart()
    }
    fn effect(&mut self, ui: &mut Ui, name: &str, t: f32) {
        let mut list = self.settings["effects"]
            .as_array()
            .cloned()
            .unwrap_or_default();
        let mut on = list.iter().any(|e| e == name);
        let title = txt(&self.catalog["EFFECT_MESSAGES"][name][0]).to_owned();
        ui.horizontal(|ui| {
            ui.label(RichText::new(title).size(18.).strong());
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui
                    .toggle_value(
                        &mut on,
                        if list.iter().any(|e| e == name) {
                            "Включено"
                        } else {
                            "Включить"
                        },
                    )
                    .clicked()
                {
                    list.retain(|e| e != name);
                    if on {
                        if name.starts_with("taskbar") {
                            list.retain(|e| !txt(e).starts_with("taskbar"))
                        }
                        list.push(json!(name));
                    }
                    self.settings["effects"] = Value::Array(list);
                    self.persist();
                    self.restart();
                }
            });
        });
        if name == "fox" {
            let (r, response) =
                ui.allocate_exact_size(vec2(ui.available_width(), 128.), Sense::click());
            if response.clicked() {
                self.heart = t as f64 + 1.6
            }
            art::sky(ui.painter(), r, t, false);
            art::fox(
                ui.painter(),
                pos2(
                    r.center().x + (t * 0.52).sin() * r.width() * 0.22,
                    r.bottom() - 8.,
                ),
                t,
                if (t * 0.52).cos() > 0. { 1. } else { -1. },
                self.heart > t as f64,
            );
            ui.label("Подведи курсор к лису на рабочем столе или нажми на картинку.");
        }
    }
    fn picture(&self, ui: &mut Ui, key: &str, height: f32) {
        if let Some(texture) = self.textures.get(key) {
            ui.add(
                Image::new(texture)
                    .fit_to_exact_size(vec2(ui.available_width(), height))
                    .corner_radius(10),
            );
        }
    }
    fn set_pointer(&mut self, item: &Value, motion: bool) {
        let res = apply_pointer(item, motion);
        if res.is_ok() {
            self.settings["pointer_id"] = item["id"].clone();
            if txt(&item["id"]).starts_with("spectrum-") {
                self.settings["pointer_motion"] = json!(motion);
            }
            self.persist();
        } else {
            self.result(res)
        }
    }
    fn motion_card(&mut self, ui: &mut Ui, item: &Value, i: usize) {
        let id = txt(&item["id"]);
        let anim = self.settings["pointer_motion"] != false;
        let key = format!("motion-{id}");
        let effect = [
            "Снежные искры",
            "Лепестки",
            "Янтарный блик",
            "Волны",
            "Орбита",
            "Неоновый сканер",
            "Сатиновый блик",
            "Языки пламени",
            "Светлячок",
            "Радужный перелив",
        ][i];
        let current = self.settings["pointer_id"] == id;
        card().show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.horizontal_wrapped(|ui| {
                ui.heading(themes::THEMES[i].0);
                ui.colored_label(themes::color(themes::THEMES[i].4), effect);
                for (mode, label) in [(true, "С анимацией"), (false, "Без анимации")]
                {
                    if ui
                        .selectable_label(current && mode == anim, label)
                        .clicked()
                    {
                        self.set_pointer(item, mode);
                    }
                }
            });
            let w = ui.available_width().min(1088.);
            let (r, _) = ui.allocate_exact_size(vec2(w, w / 17.), Sense::hover());
            if ui.is_rect_visible(r) {
                if !self.textures.contains_key(&key) {
                    if let Some(texture) =
                        image_file(ui.ctx(), &base().join(txt(&item["dir"])).join("motion.png"))
                    {
                        self.textures.insert(key.clone(), texture);
                    }
                }
                let moving = !current || self.settings["pointer_motion"] != false;
                if let Some(tex) = self.textures.get(&key).filter(|_| moving) {
                    let frame = ui.input(|s| (s.time * 12.) as usize % 24) as f32;
                    let uv =
                        Rect::from_min_max(pos2(0., frame / 24.), pos2(1., (frame + 1.) / 24.));
                    ui.painter().image(tex.id(), r, uv, Color32::WHITE);
                    ui.ctx().request_repaint_after(Duration::from_millis(42));
                } else if let Some(tex) = self.textures.get(id) {
                    ui.painter().image(
                        tex.id(),
                        r,
                        Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
                        Color32::WHITE,
                    );
                }
            }
        });
    }
    fn cursor_list(&mut self, ui: &mut Ui) {
        let items = self.catalog["cursors"].as_array().unwrap().clone();
        if ui.button("Стандартные курсоры Windows").clicked() {
            let res = system::cursors(
                &PathBuf::from(std::env::var_os("WINDIR").unwrap()).join("Cursors"),
                &self.catalog["defaults"],
                "Windows",
            );
            if res.is_ok() {
                self.settings["pointer_id"] = Value::Null;
                self.persist();
            }
            self.result(res);
        }
        for item in items.iter() {
            if let Some(i) = txt(&item["id"])
                .strip_prefix("spectrum-")
                .and_then(|v| v.parse::<usize>().ok())
                .filter(|i| *i < 10)
            {
                self.motion_card(ui, item, i);
                continue;
            }
            card().show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.heading(txt(&item["title"]));
                    if ui.button("Включить").clicked() {
                        self.set_pointer(item, false)
                    }
                });
                let key = if txt(&item["preview"]).is_empty() {
                    txt(&item["id"])
                } else {
                    txt(&item["preview"])
                };
                if let Some(texture) = self.textures.get(key) {
                    let size = texture.size_vec2();
                    let factor = (ui.available_width() / size.x).min(100. / size.y);
                    ui.image((texture.id(), size * factor));
                }
            });
        }
    }
    fn show_full(&mut self, kind: &str) {
        stop(&mut self.show);
        self.persist();
        match child(kind) {
            Ok(p) => self.show = Some(p),
            Err(e) => self.status = e.to_string(),
        }
    }
    fn set_theme(&mut self, i: usize) {
        let (name, _, _, accent, _, cursor) = themes::THEMES[i];
        if self.testing {
            return;
        }
        let mut errors = vec![];
        if self.options[0] {
            let (w, h, _) = system::screen();
            let file = prefs().join(format!("theme-{i}.png"));
            let res = wall::still(i, w.clamp(320, 7680) as u32, h.clamp(240, 4320) as u32)
                .save(&file)
                .map_err(|e| e.to_string())
                .and_then(|_| system::wallpaper(&file).map_err(|e| e.to_string()));
            match res {
                Ok(()) => {
                    self.settings["slideshow"] = json!(false);
                    self.settings["photo_on"] = json!(false);
                    self.settings["video_on"] = json!(false);
                    self.settings["wall_scene"] = json!(i);
                    self.settings["tray_still"] = json!(i);
                }
                Err(e) => errors.push(format!("Обои: {e}")),
            }
        }
        if self.options[1] {
            if let Some(item) = self.catalog["cursors"]
                .as_array()
                .unwrap()
                .iter()
                .find(|v| v["id"] == cursor)
            {
                if let Err(e) = apply_pointer(item, self.settings["pointer_motion"] != false) {
                    errors.push(format!("Курсор: {e}"))
                } else {
                    self.settings["pointer_id"] = item["id"].clone();
                }
            }
        }
        if self.options[2] {
            let [r, g, b, _] = themes::color(accent).to_array();
            if let Err(e) = system::accent(&json!(["theme", name, [r, g, b]])) {
                errors.push(format!("Акцент: {e}"))
            }
        }
        if self.settings["match_folder_icons"] == true {
            if let Err(e) = packs::apply(Some(i)) {
                errors.push(format!("Папки: {e}"))
            }
        }
        let icon_report = if self.settings["match_app_icons"] == true {
            let report = self.app_icons.sync_theme(i);
            self.desktop.invalidate_icons();
            Some(report)
        } else {
            None
        };
        let bar_report =
            (self.settings["match_taskbar_icons"] == true).then(|| app_icons::taskbar(Some(i)));
        self.settings["icon_theme"] = json!(i);
        self.app_icons.browse = Some(i);
        self.settings["theme"] = json!(i);
        if self.settings["rgb_sync"] == true {
            if let Err(e) = rgb::sync(&self.settings, true) {
                errors.push(e);
            }
        }
        self.settings["theme_options"] = json!(self.options);
        self.scene(if i == 6 {
            json!([])
        } else {
            json!([format!("theme-{i}")])
        });
        if let Some(report) = icon_report {
            if errors.is_empty() {
                self.status = report
            } else {
                errors.push(report)
            }
        }
        if !errors.is_empty() {
            self.status = errors.join(" · ")
        }
        if let Some(report) = bar_report {
            self.status.push_str(&format!(" · {report}"))
        }
    }
    fn gallery(&mut self, ui: &mut Ui, t: f32) {
        ui.heading("Темы рабочего стола");
        ui.horizontal_wrapped(|ui| {
            ui.label("Также менять");
            for (flag, label) in self
                .options
                .iter_mut()
                .zip(["Обои", "Курсоры", "Акцент Windows"])
            {
                ui.checkbox(flag, label);
            }
        });
        if self.options[0] {
            self.wall_controls(ui);
        }
        ui.add_space(6.);
        let cols = if ui.available_width() > 910. {
            5
        } else if ui.available_width() > 670. {
            3
        } else {
            2
        };
        for start in (0..10).step_by(cols) {
            ui.columns(cols, |columns| {
                for (j, col) in columns.iter_mut().enumerate() {
                    let i = start + j;
                    if i >= 10 {
                        break;
                    }
                    let (name, desc, _, _, ink, _) = themes::THEMES[i];
                    let tint = themes::color(ink);
                    let selected = self.settings["theme"] == json!(i);
                    card()
                        .stroke(Stroke::new(
                            1_f32,
                            if selected {
                                tint
                            } else {
                                Color32::from_white_alpha(22)
                            },
                        ))
                        .show(col, |ui| {
                            let w = ui.available_width();
                            let (r, response) =
                                ui.allocate_exact_size(vec2(w, w * 0.49), Sense::click());
                            self.preview(ui, r, i, t);
                            ui.label(RichText::new(name).color(tint).size(16.).strong());
                            ui.small(if self.settings["live_wall"] == true {
                                wall::NAMES[i]
                            } else {
                                desc
                            });
                            if ui
                                .add_sized(
                                    [w, 29.],
                                    Button::new(if selected {
                                        "Применить снова"
                                    } else {
                                        "Применить"
                                    }),
                                )
                                .clicked()
                                || response.clicked()
                            {
                                self.set_theme(i)
                            }
                        });
                }
            });
            ui.add_space(7.);
        }
    }
    fn wall_controls(&mut self, ui: &mut Ui) {
        let mut live = self.settings["live_wall"] == true;
        if ui
            .checkbox(&mut live, "Живые обои")
            .on_hover_text("Работают и после закрытия Спектра. Сними галочку, чтобы остановить.")
            .changed()
        {
            self.settings["live_wall"] = json!(live);
            if live {
                self.pause = false;
            }
            if live {
                self.settings["slideshow"] = json!(false);
            }
            self.persist();
            self.restart();
        }
    }
    fn wall_gallery(&mut self, ui: &mut Ui, t: f32) {
        let selected = wall::index(&self.settings);
        self.wall_controls(ui);
        ui.horizontal_wrapped(|ui| {
            for (i, theme) in themes::THEMES.iter().enumerate() {
                if ui.selectable_label(selected == i, theme.0).clicked() {
                    self.settings["photo_on"] = json!(false);
                    self.settings["video_on"] = json!(false);
                    self.settings["wall_scene"] = json!(i);
                    self.settings["tray_still"] = json!(i);
                    self.settings["live_wall"] = json!(true);
                    self.settings["slideshow"] = json!(false);
                    self.persist();
                    self.restart();
                }
            }
        });
        let idx = wall::index(&self.settings);
        let (r, _) = ui.allocate_exact_size(
            vec2(
                ui.available_width(),
                (ui.available_width() * 0.43).min(330.),
            ),
            Sense::hover(),
        );
        self.motion_preview(ui, r, idx, t);
        ui.label(format!(
            "{} · Выбор обоев не меняет значки и курсоры",
            wall::NAMES[idx]
        ));
    }
    fn motion_preview(&mut self, ui: &Ui, r: Rect, i: usize, t: f32) {
        if !ui.is_rect_visible(r) {
            return;
        }
        let key = "wall-preview".to_string();
        let k = (t * 14.) as usize * 10 + i;
        if self.wall_tick != Some(k) {
            let mut buf = vec![0; 576 * 324];
            wall::paint(&mut buf, 576, i, t);
            let im = ColorImage {
                size: [576, 324],
                pixels: buf
                    .into_iter()
                    .map(|c| Color32::from_rgb((c >> 16) as u8, (c >> 8) as u8, c as u8))
                    .collect(),
            };
            if let Some(tex) = self.textures.get_mut(&key) {
                tex.set(im, TextureOptions::LINEAR)
            } else {
                self.textures.insert(
                    key.clone(),
                    ui.ctx()
                        .load_texture("live-wall", im, TextureOptions::LINEAR),
                );
            }
            self.wall_tick = Some(k);
        }
        ui.painter_at(r).image(
            self.textures[&key].id(),
            r,
            Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
            Color32::WHITE,
        );
        ui.ctx().request_repaint_after(Duration::from_millis(60));
    }
    fn preview(&mut self, ui: &Ui, r: Rect, i: usize, t: f32) {
        let key = format!("theme-{i}");
        let tex = self.textures.entry(key.clone()).or_insert_with(|| {
            let img = wall::still(i, 640, 360);
            ui.ctx().load_texture(
                key,
                ColorImage::from_rgb([640, 360], img.as_raw()),
                TextureOptions::LINEAR,
            )
        });
        let p = ui.painter_at(r);
        p.image(
            tex.id(),
            r,
            Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
            Color32::WHITE,
        );
        themes::fx(&p, r, i, t);
    }
    fn body(&mut self, ui: &mut Ui, t: f32) {
        let catalog = self.catalog.clone();
        if self.tab != 0 {
            ui.heading(RichText::new(TABS[self.tab]).size(28.).strong());
            ui.add_space(6.);
        }
        match self.tab {
            0 => {
                let (r, _) =
                    ui.allocate_exact_size(vec2(ui.available_width(), 210.), Sense::hover());
                if self.settings["theme"].is_number() {
                    if self.settings["live_wall"] == true {
                        self.motion_preview(ui, r, wall::index(&self.settings), t)
                    } else {
                        self.preview(ui, r, themes::index(&self.settings), t)
                    }
                } else {
                    art::sky(ui.painter(), r, t, false)
                }
                ui.painter().rect_filled(
                    Rect::from_min_size(r.min, vec2(324., 210.)),
                    0.,
                    Color32::from_black_alpha(135),
                );
                ui.painter().text(
                    r.min + vec2(24., 36.),
                    Align2::LEFT_CENTER,
                    "МОЙ РАБОЧИЙ СТОЛ",
                    FontId::proportional(14.),
                    MINT,
                );
                let count = self.settings["effects"].as_array().map_or(0, Vec::len);
                ui.painter().text(
                    r.min + vec2(24., 88.),
                    Align2::LEFT_CENTER,
                    if self.pause {
                        "На паузе".into()
                    } else {
                        format!("Эффектов · {count}")
                    },
                    FontId::proportional(31.),
                    Color32::WHITE,
                );
                if ui
                    .put(
                        Rect::from_min_size(r.min + vec2(24., 137.), vec2(207., 42.)),
                        Button::new("Настроить эффекты"),
                    )
                    .clicked()
                {
                    self.tab = 5
                }
                if self.settings["effects"]
                    .as_array()
                    .is_some_and(|v| v.contains(&json!("fox")))
                {
                    art::fox(
                        ui.painter(),
                        pos2(r.right() - 122., r.bottom() - 10.),
                        t,
                        1.,
                        false,
                    );
                }
                ui.add_space(8.);
                self.gallery(ui, t);
                ui.heading("Зимние сцены");
                ui.columns(3, |columns| {
                    for (i, s) in catalog["SCENES"].as_array().unwrap().iter().enumerate() {
                        card().show(&mut columns[i], |ui| {
                            let (r, _) = ui.allocate_exact_size(
                                vec2(ui.available_width(), 102.),
                                Sense::hover(),
                            );
                            art::sky(ui.painter(), r, t + i as f32 * 11., i == 1);
                            ui.heading(txt(&s[0]));
                            ui.label(txt(&s[1]));
                            if button(
                                ui,
                                if self.settings["effects"] == s[2] {
                                    "Выбрано"
                                } else {
                                    "Применить"
                                },
                            ) {
                                self.settings["theme"] = Value::Null;
                                self.scene(s[2].clone())
                            }
                        });
                    }
                });
                card().show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    ui.heading("Мой набор");
                    ui.horizontal_wrapped(|ui| {
                        if ui.button("Сохранить текущий").clicked() {
                            self.settings["favorite_effects"] = self.settings["effects"].clone();
                            self.persist()
                        }
                        if ui.button("Вернуть набор").clicked()
                            && self.settings["favorite_effects"].is_array()
                        {
                            self.scene(self.settings["favorite_effects"].clone())
                        }
                        if ui
                            .add_enabled(self.undo.is_some(), Button::new("Отменить смену"))
                            .clicked()
                        {
                            if let Some(v) = self.undo.take() {
                                self.scene(v);
                                self.undo = None
                            }
                        }
                    });
                });
            }
            1 => {
                card().show(ui, |ui| {
                    self.wall_gallery(ui, t);
                    let mut enabled = self.settings["slideshow"].as_bool().unwrap_or(true);
                    let mut interval = self.settings["slideshow_interval"].as_u64().unwrap_or(15);
                    ui.horizontal(|ui| {
                        if ui.checkbox(&mut enabled, "Слайдшоу").changed() {
                            self.settings["slideshow"] = json!(enabled);
                            if enabled {
                                self.settings["live_wall"] = json!(false);
                                self.persist();
                                self.restart();
                            }
                            self.slide = Instant::now();
                            self.persist()
                        }
                        for n in [5, 15, 30, 60] {
                            if ui
                                .selectable_value(&mut interval, n, format!("{n} мин"))
                                .changed()
                            {
                                self.settings["slideshow_interval"] = json!(n);
                                self.persist()
                            }
                        }
                    });
                });
                for pair in catalog["WALLPAPERS"].as_array().unwrap().chunks(2) {
                    ui.columns(2, |cols| {
                        for (i, v) in pair.iter().enumerate() {
                            card().show(&mut cols[i], |ui| {
                                self.picture(ui, txt(&v["thumb"]), ui.available_width() * 0.51);
                                ui.heading(txt(&v["title"]));
                                if button(ui, "Применить") {
                                    self.settings["tray_still"] = v["file"].clone();
                                    self.settings["live_wall"] = json!(false);
                                    self.settings["slideshow"] = json!(false);
                                    self.persist();
                                    self.restart();
                                    self.result(system::wallpaper(
                                        &base().join("wallpapers").join(txt(&v["file"])),
                                    ));
                                    self.slide = Instant::now()
                                }
                            });
                        }
                    });
                }
            }
            2 => {
                ui.label("При смене темы сохраняется выбранный режим анимации.");
                self.cursor_list(ui);
            }
            3 => {
                ui.horizontal_wrapped(|ui| {
                    for (id, label) in [
                        ("animate_desktop", "Анимация на рабочем столе"),
                        ("animate_bar", "Анимация на панели задач"),
                    ] {
                        let mut on = self.settings[id] != false;
                        if ui.checkbox(&mut on, label).changed() {
                            self.settings[id] = json!(on);
                            if on {
                                self.settings[if id == "animate_bar" {
                                    "match_taskbar_icons"
                                } else {
                                    "desktop_live"
                                }] = json!(true);
                            }
                            self.persist();
                            self.restart();
                        }
                    }
                    ui.colored_label(
                        MINT,
                        icon_motion::LABELS[app_icons::icon_theme(&self.settings)],
                    );
                });
                ui.small("Включённые анимации значков работают и после закрытия Спектра.");
                self.app_icons.animate = self.settings["animate_desktop"] != false
                    || self.settings["animate_bar"] != false;
                if let Some(idx) = self
                    .app_icons
                    .catalogue(ui, app_icons::icon_theme(&self.settings))
                {
                    let mut reports = vec![self.app_icons.sync_theme(idx)];
                    if let Err(err) = packs::apply(Some(idx)) {
                        reports.push(format!("Папки · {err}"))
                    }
                    reports.push(app_icons::taskbar(Some(idx)));
                    self.settings["icon_theme"] = json!(idx);
                    self.settings["desktop_live"] = json!(true);
                    self.settings["match_taskbar_icons"] = json!(true);
                    self.settings["cosmic_art"] = json!(true);
                    if let Err(e) = save("settings.json", &self.settings) {
                        reports.push(e)
                    }
                    self.restart();
                    self.desktop.invalidate_icons();
                    self.desktop.on_open(ui.ctx());
                    self.status = reports.join(" · ");
                }
                let mut live = self.settings["desktop_live"] != false;
                if ui
                    .checkbox(
                        &mut live,
                        "Оформлять новые значки рабочего стола как на панели задач",
                    )
                    .changed()
                {
                    self.settings["desktop_live"] = json!(live);
                    self.persist();
                    self.restart();
                    self.desktop.invalidate_icons();
                    self.desktop.on_open(ui.ctx());
                }
                ui.small(
                    "Новые и общие ярлыки, EXE, папки и системные значки · без изменения файлов",
                );
                let mut sync_apps = self.settings["match_app_icons"] == true;
                if ui
                    .checkbox(
                        &mut sync_apps,
                        "Менять значки приложений и игр при смене темы",
                    )
                    .changed()
                {
                    self.settings["match_app_icons"] = json!(sync_apps);
                    self.persist();
                }
                if self
                    .app_icons
                    .ui(ui, app_icons::icon_theme(&self.settings), &mut self.status)
                {
                    self.desktop.refresh(ui.ctx());
                }
                if packs::gallery(
                    ui,
                    &mut self.textures,
                    themes::index(&self.settings),
                    &mut self.status,
                ) {
                    self.desktop.refresh(ui.ctx());
                }
                let mut sync = self.settings["match_folder_icons"] == true;
                if ui
                    .checkbox(&mut sync, "Менять значки четырёх папок при смене темы")
                    .changed()
                {
                    self.settings["match_folder_icons"] = json!(sync);
                    self.persist();
                }
                if icon_editor::tools(ui, &mut self.status) {
                    self.desktop.refresh(ui.ctx());
                }
                ui.horizontal_wrapped(|ui| {
                    ui.label(format!("На рабочем столе: {}", self.desktop.count()));
                    if ui.button("Обновить").clicked() {
                        self.desktop.refresh(ui.ctx());
                    }
                    if ui
                        .add_enabled(
                            self.desktop.saved,
                            Button::new("Вернуть прежнее расположение"),
                        )
                        .clicked()
                    {
                        let result = self.desktop.change("restore");
                        self.result(result);
                        self.desktop.refresh(ui.ctx());
                    }
                });
                if !self.desktop.error.is_empty() {
                    ui.label(&self.desktop.error);
                }
                if self.desktop.count() == 0 {
                    return;
                }

                self.desktop.tools(ui);
                let apply = self.desktop.controls(ui);
                if apply {
                    let result = self.desktop.change("manual");
                    if result.is_ok() {
                        self.desktop.refresh(ui.ctx());
                    }
                    self.result(result);
                }
                let w = ui.available_width().min(1050.);
                let (r, _) =
                    ui.allocate_exact_size(vec2(w, w * self.desktop.ratio()), Sense::hover());
                self.preview(ui, r, themes::index(&self.settings), t);
                self.desktop.draw(ui, r);
            }
            4 => {
                card().show(ui,|ui|{
                    ui.set_min_width(ui.available_width());
                    let mut enabled=self.settings["match_taskbar_icons"]==true;
                    let changed=ui.checkbox(&mut enabled,"Менять значки панели задач вместе с темой").changed();
                    let mut motion=self.settings["animate_bar"]!=false;
if ui.add_enabled(enabled,Checkbox::new(&mut motion,"Анимация значков панели задач")).changed(){self.settings["animate_bar"]=json!(motion);self.persist();self.restart();}
let mut cosmic=self.settings["cosmic_art"]!=false;
                    if ui.checkbox(&mut cosmic,"Авторские иконки для всех 10 тем").changed(){
                        self.settings["cosmic_art"]=json!(cosmic);
                        self.persist();
                        if enabled{self.restart();}
                    }
                    bar::gallery(ui,&mut self.textures,app_icons::icon_theme(&self.settings));
                    ui.label("Новые кнопки оформляются автоматически по ярлыкам и логотипам приложений. Значки отображаются поверх панели Windows.");
                    ui.horizontal_wrapped(|ui|{
                        let again=ui.button("Применить текущую тему").clicked();
                        let restore=ui.button("Вернуть исходные значки").clicked();
                        if !self.testing&&(changed||again||restore){
                            enabled=(enabled||again)&&!restore;
                            self.settings["match_taskbar_icons"]=json!(enabled);
                            self.persist();
                            self.restart();
                            self.status=app_icons::taskbar(enabled.then(||app_icons::icon_theme(&self.settings)));
                        }
                    });
                    ui.small("Windows может обновить значок после закрытия приложения или следующего входа.");
                });
                card().show(ui, |ui| {
                    ui.heading("Акцент Windows");
                    ui.horizontal_wrapped(|ui| {
                        for v in catalog["ACCENT_PRESETS"].as_array().unwrap() {
                            let rgb = hex(&txt(&v[3])[1..]);
                            if ui
                                .add(
                                    Button::new(txt(&v[1]))
                                        .fill(Color32::from_rgb(rgb[0], rgb[1], rgb[2])),
                                )
                                .clicked()
                            {
                                self.result(system::accent(v))
                            }
                        }
                    });
                    for (path, name, label) in [
                        (system::ADV, "TaskbarAl", "Значки по центру"),
                        (system::PERSONAL, "EnableTransparency", "Прозрачность"),
                    ] {
                        let mut on = system::key(path)
                            .and_then(|k| k.get_value::<u32, _>(name))
                            .unwrap_or(0)
                            > 0;
                        if ui.checkbox(&mut on, label).changed() {
                            self.result(system::setting(path, name, on))
                        }
                    }
                });
                for id in ["taskbar", "taskbar_garland"] {
                    card().show(ui, |ui| self.effect(ui, id, t));
                }
            }
            5 => {
                ui.label("Эффекты работают и после закрытия окна. Включи автозапуск, чтобы они появлялись при входе в Windows.");
                let i = themes::index(&self.settings);
                if self.settings["theme"].is_number() && i != 6 {
                    let id = format!("theme-{i}");
                    self.catalog["EFFECT_MESSAGES"][&id] = json!([themes::THEMES[i].1]);
                    card().show(ui, |ui| self.effect(ui, &id, t));
                }
                for pair in [
                    "fox",
                    "snow",
                    "garland",
                    "perimeter",
                    "cursor_trail",
                    "fireworks",
                    "icicles",
                    "snowman",
                    "stars",
                    "tree",
                    "rain",
                    "lanterns",
                ]
                .chunks(2)
                {
                    ui.columns(2, |cols| {
                        for (i, name) in pair.iter().enumerate() {
                            card().show(&mut cols[i], |ui| self.effect(ui, name, t));
                        }
                    });
                }
            }
            6 => {
                self.picture(ui, "screensaver_preview.png", 255.);
                ui.heading(art::countdown());
                if button(ui, "Запустить заставку") {
                    self.show_full("--screen")
                }
                let mut idle = self.settings["screensaver_idle"].as_bool().unwrap_or(true);
                if ui
                    .checkbox(&mut idle, "Запускать через 5 минут бездействия")
                    .changed()
                {
                    self.settings["screensaver_idle"] = json!(idle);
                    self.persist()
                }
                card().show(ui, |ui| self.effect(ui, "countdown", t));
            }
            7 => {
                let (r, response) =
                    ui.allocate_exact_size(vec2(ui.available_width(), 430.), Sense::click());
                art::sky(ui.painter(), r, t, false);
                art::globe(
                    ui.painter(),
                    r.center(),
                    t,
                    (self.shake - t as f64).max(0.) as f32,
                );
                if button(ui, "Встряхнуть снег") || response.clicked() {
                    self.shake = t as f64 + 2.
                }
            }
            8 => {
                ui.label("Аудиозаписи в публичную сборку не входят.");
                for track in catalog["MUSIC_TRACKS"].as_array().unwrap() {
                    card().show(ui, |ui| {
                        ui.set_min_width(ui.available_width());
                        ui.heading(txt(&track["title"]));
                        ui.label(txt(&track["desc"]));
                        let file = txt(&track["file"]);
                        let playing = self.track == file;
                        if button(
                            ui,
                            if playing {
                                "Остановить"
                            } else {
                                "Играть"
                            },
                        ) {
                            if playing {
                                system::music(None);
                                self.track.clear()
                            } else if system::music(Some(&base().join("music").join(file))) {
                                self.track = file.into();
                                self.settings["music_track"] = track["id"].clone();
                                self.persist()
                            } else {
                                self.status = "Не удалось воспроизвести файл".into()
                            }
                        }
                    });
                }
            }
            9 => {
                self.picture(ui, "card_preview.png", 210.);
                for (k, label, default) in [
                    ("card_greeting", "Обращение", "С Новым годом!"),
                    ("card_wish", "Пожелание", "Пусть сбудутся мечты!"),
                ] {
                    ui.label(label);
                    let mut s = self.settings[k].as_str().unwrap_or(default).to_string();
                    ui.add(
                        TextEdit::multiline(&mut s)
                            .desired_width(f32::INFINITY)
                            .desired_rows(2),
                    );
                    self.settings[k] = json!(s);
                }
                ui.horizontal(|ui| {
                    if button(ui, "Показать открытку") {
                        self.show_full("--card")
                    }
                    if ui.button("Сбросить текст").clicked() {
                        self.settings["card_greeting"] = Value::Null;
                        self.settings["card_wish"] = Value::Null;
                    }
                });
            }
            11 => {
                if let Some(file) = self.steam.view(ui) {
                    self.settings["photo"] = json!(file);
                    self.settings["photo_on"] = json!(true);
                    self.settings["video_on"] = json!(false);
                    self.settings["live_wall"] = json!(true);
                    self.settings["slideshow"] = json!(false);
                    self.pause = false;
                    self.persist();
                    self.result(wall::sync(&self.settings, false));
                }
            }
            10 | 12 => {
                let chosen = if self.tab == 12 {
                    self.online.view(ui, &self.settings)
                } else {
                    if self.draft.is_null() {
                        self.draft = self.settings.clone();
                    }
                    if widgets::enabled(&self.draft) {
                        ui.horizontal_wrapped(|ui| {
                            ui.label(
                                "Перетащи карточки на макете и нажми «Применить к рабочему столу».",
                            );
                            if ui.button("Сбросить позиции").clicked() {
                                self.draft["widget_positions"] = json!({});
                            }
                        });
                        let (w, h, _) = system::screen();
                        let width = ui.available_width().min(690.);
                        let (r, _) = ui.allocate_exact_size(
                            vec2(width, width * h as f32 / w.max(1) as f32),
                            Sense::hover(),
                        );
                        self.preview(ui, r, wall::index(&self.draft), t);
                        widgets::arrange(ui, r, &mut self.draft);
                    }
                    workspace::view(ui, &mut self.draft, &mut self.status)
                };
                if let Some(profile) = chosen {
                    let mut errors = Vec::new();
                    if profile.is_object() {
                        workspace::restore(&mut self.settings, &profile);
                        let idx = app_icons::icon_theme(&self.settings);
                        if self.settings["match_app_icons"] == true {
                            let msg = self.app_icons.sync_theme(idx);
                            if msg.contains("Ошибка") {
                                errors.push(msg)
                            }
                        }
                        if self.settings["match_folder_icons"] == true {
                            if let Err(e) = packs::apply(Some(idx)) {
                                errors.push(e.to_string())
                            }
                        }
                        if self.settings["match_taskbar_icons"] == true {
                            app_icons::taskbar(Some(idx));
                        }
                        self.desktop.invalidate_icons();
                        if let Some(item) = self.catalog["cursors"]
                            .as_array()
                            .unwrap()
                            .iter()
                            .find(|c| c["id"] == self.settings["pointer_id"])
                        {
                            if let Err(e) =
                                apply_pointer(item, self.settings["pointer_motion"] != false)
                            {
                                errors.push(e.to_string());
                            }
                        }
                        if self.settings["live_wall"] != true && self.settings["slideshow"] != true
                        {
                            let path = if let Some(file) = self.settings["tray_still"].as_str() {
                                base().join("wallpapers").join(file)
                            } else {
                                prefs().join(format!("theme-{}.png", wall::index(&self.settings)))
                            };
                            if path.is_file() {
                                if let Err(e) = system::wallpaper(&path) {
                                    errors.push(e.to_string());
                                }
                            }
                        }
                    } else {
                        for key in [
                            "monitors",
                            "weather_city",
                            "rgb_sync",
                            "rgb_power",
                            "island",
                            "island_music",
                            "island_power",
                            "island_volume",
                            "island_time",
                            "island_right",
                            "photo",
                            "photo_on",
                            "video_path",
                            "video_on",
                            "video_speed",
                            "wall_filter",
                            "widgets",
                            "widget_positions",
                            "widget_left",
                            "widget_scale",
                            "widget_alpha",
                            "widget_style",
                            "glow",
                            "mono",
                            "parallax",
                            "smoothing",
                            "clock_seconds",
                            "note",
                            "fx_speed",
                            "fx_density",
                            "fx_wind",
                            "fx_fps",
                        ] {
                            self.settings[key] = self.draft[key].clone();
                        }
                        if self.settings["video_on"] == true || self.settings["photo_on"] == true {
                            self.settings["live_wall"] = json!(true);
                            self.settings["slideshow"] = json!(false);
                        }
                    }
                    self.pause = false;
                    self.persist();
                    self.restart();
                    self.draft = self.settings.clone();
                    if self.settings["rgb_sync"] == true {
                        if let Err(e) = rgb::sync(&self.settings, true) {
                            errors.push(e);
                        }
                    }
                    if !errors.is_empty() {
                        self.status = errors.join(" · ");
                    }
                }
            }
            _ => {}
        }
    }
}
impl eframe::App for Studio {
    fn update(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        if self.tray_poll.elapsed() >= Duration::from_millis(450) {
            self.tray_poll = Instant::now();
            self.refresh_tray();
        }
        let t = ctx.input(|i| i.time) as f32;
        if ctx.input(|i| i.key_pressed(Key::F11) || (self.full && i.key_pressed(Key::Escape))) {
            self.full = !self.full;
            ctx.send_viewport_cmd(ViewportCommand::Fullscreen(self.full))
        }
        let (name, _, shade, _, ink, _) = themes::THEMES[themes::index(&self.settings)];
        let tint = themes::color(ink);
        let background = themes::color(shade);
        TopBottomPanel::top("brand")
            .frame(Frame::new().fill(background).inner_margin(15))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.heading(RichText::new("Спектр").size(23.).strong());
                    ui.colored_label(tint, format!("{name}  ·  2.2"));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.heading(Local::now().format("%H:%M").to_string());
                        if ui
                            .button(if self.full {
                                "В окно"
                            } else {
                                "На весь экран"
                            })
                            .clicked()
                        {
                            self.full = !self.full;
                            ctx.send_viewport_cmd(ViewportCommand::Fullscreen(self.full));
                        }
                        if ui
                            .button(if self.pause {
                                "Продолжить"
                            } else {
                                "Пауза"
                            })
                            .clicked()
                        {
                            self.pause = !self.pause;
                            self.restart()
                        }
                    });
                });
            });
        TopBottomPanel::bottom("status").show(ctx, |ui| {
            ui.colored_label(MINT, &self.status);
        });
        SidePanel::left("nav")
            .exact_width(198.)
            .resizable(false)
            .frame(
                Frame::new()
                    .fill(Color32::from_rgb(19, 22, 36))
                    .inner_margin(12),
            )
            .show(ctx, |ui| {
                ui.spacing_mut().item_spacing.y = 4.;
                ScrollArea::vertical().show(ui, |ui| {
                    if ui.button("Панель приложений").clicked(){self.result(launch::start());}
                    for i in [0,12,10,11,1,2,3,4,5,6,7,8,9]{let name=&TABS[i];
                        let active = i == self.tab;
                        let label = RichText::new(*name).size(16.).color(if active {
                            tint
                        } else {
                            Color32::from_rgb(207, 215, 238)
                        });
                        if ui
                            .add_sized(
                                [ui.available_width(), 35.],
                                Button::new(label)
                                    .fill(if active {
                                        tint.gamma_multiply(0.18)
                                    } else {
                                        Color32::TRANSPARENT
                                    })
                                    .corner_radius(9),
                            )
                            .clicked()
                        {
                            self.tab = i;
                        }
                    }
                    ui.separator();
                    if ui.checkbox(&mut self.auto, "Автозапуск").on_hover_text("При входе в Windows запускать живые обои, значки, курсоры и выбранные эффекты без окна Спектра").changed() {
                        self.result(system::startup(self.auto))
                    }
                });
            });
        if self.prev != self.tab {
            if self.tab == 3 {
                self.desktop.on_open(ctx)
            }
            if self.tab == 10 {
                self.draft = self.settings.clone();
            }
            self.prev = self.tab;
        }
        CentralPanel::default()
            .frame(Frame::new().fill(background).inner_margin(20))
            .show(ctx, |ui| {
                ScrollArea::both()
                    .id_salt(self.tab)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.set_min_width(ui.available_width().max(540.));
                        self.body(ui, t);
                    });
            });
        if self.testing && std::env::args().any(|a| a == "--cycle") {
            let index = (t * 2.) as usize;
            if index < TABS.len() {
                self.tab = index;
            } else {
                let _ = fs::write("window-check.txt", "10 tabs");
                ctx.send_viewport_cmd(ViewportCommand::Close);
            }
        }
        if !self.testing {
            if self.settings["slideshow"].as_bool().unwrap_or(true)
                && self.slide.elapsed().as_secs()
                    >= 60
                        * self.settings["slideshow_interval"]
                            .as_u64()
                            .unwrap_or(15)
                            .max(1)
            {
                let walls = self.catalog["WALLPAPERS"].as_array().unwrap();
                self.slide_index = (self.slide_index + 1) % walls.len();
                self.slide = Instant::now();
                self.result(system::wallpaper(
                    &base()
                        .join("wallpapers")
                        .join(txt(&walls[self.slide_index]["file"])),
                ));
            }
            if self.settings["screensaver_idle"].as_bool().unwrap_or(true)
                && system::idle() >= 300
                && self
                    .show
                    .as_mut()
                    .is_none_or(|p| matches!(p.try_wait(), Ok(Some(_))))
            {
                self.show_full("--screen")
            }
        }
        ctx.request_repaint_after(Duration::from_millis(
            if matches!(self.tab, 0 | 3 | 5 | 7) {
                40
            } else {
                250
            },
        ));
    }
}
impl Drop for Studio {
    fn drop(&mut self) {
        if self.headless {
            return;
        }
        self.refresh_tray();
        stop(&mut self.show);
        system::music(None);
        self.settings["fullscreen"] = json!(self.full);
        self.persist();
    }
}
