use super::*;
use std::collections::HashMap;
const TABS: [&str; 8] = [
    "Темы и сцены",
    "Обои",
    "Иконки",
    "Панель задач",
    "Эффекты",
    "Заставка",
    "Снежный шар",
    "Открытка",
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
pub struct Studio {
    options: [bool; 2],
    settings: Value,
    catalog: Value,
    tab: usize,
    status: String,
    textures: HashMap<String, TextureHandle>,
    overlay: Option<Child>,
    show: Option<Child>,
    pause: bool,
    undo: Option<Value>,
    shake: f64,
    heart: f64,
    auto: bool,
    full: bool,
    minimize: bool,
    testing: bool,
    slide: Instant,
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
impl Studio {
    pub fn new(ctx: &Context, arg: &str) -> Self {
        let settings = load("settings.json");
        let catalog: Value = serde_json::from_str(include_str!("../catalog.json")).unwrap();
        let testing = arg == "--test";
        let auto = system::key(system::RUN)
            .and_then(|k| k.get_value::<String, _>("SpectrumDesktop"))
            .is_ok();
        let textures = HashMap::new();
        let mut app = Self {
            options: serde_json::from_value(settings["theme_options"].clone())
                .unwrap_or([true, false]),
            catalog,
            settings,
            tab: 0,
            status: "Готово".into(),
            textures,
            overlay: None,
            show: None,
            pause: false,
            undo: None,
            shake: -10.,
            heart: -10.,
            auto,
            full: false,
            minimize: arg == "--autostart",
            testing,
            slide: Instant::now(),
            slide_index: 0,
        };
        if !testing {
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
        stop(&mut self.overlay);
        if !self.testing
            && !self.pause
            && self.settings["effects"]
                .as_array()
                .is_some_and(|v| !v.is_empty())
        {
            match child("--overlay") {
                Ok(p) => self.overlay = Some(p),
                Err(e) => self.status = e.to_string(),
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
    fn wallpaper(&mut self, i: usize) {
        let (w, h, _) = system::screen();
        let file = prefs().join(format!("theme-{i}.png"));
        let res = themes::render(i, w.clamp(320, 7680) as u32, h.clamp(240, 4320) as u32)
            .save(&file)
            .map_err(|e| e.to_string())
            .and_then(|_| system::wallpaper(&file).map_err(|e| e.to_string()));
        self.result(res);
        self.slide = Instant::now();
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
        let (name, _, _, accent, _) = themes::THEMES[i];
        if self.testing {
            return;
        }
        let mut errors = vec![];
        if self.options[0] {
            let (w, h, _) = system::screen();
            let file = prefs().join(format!("theme-{i}.png"));
            let res = themes::render(i, w.clamp(320, 7680) as u32, h.clamp(240, 4320) as u32)
                .save(&file)
                .map_err(|e| e.to_string())
                .and_then(|_| system::wallpaper(&file).map_err(|e| e.to_string()));
            match res {
                Ok(()) => self.settings["slideshow"] = json!(false),
                Err(e) => errors.push(format!("Обои: {e}")),
            }
        }
        if self.options[1] {
            let [r, g, b, _] = themes::color(accent).to_array();
            if let Err(e) = system::accent(&json!(["theme", name, [r, g, b]])) {
                errors.push(format!("Акцент: {e}"))
            }
        }
        self.settings["theme"] = json!(i);
        self.settings["theme_options"] = json!(self.options);
        self.scene(if i == 6 {
            json!([])
        } else {
            json!([format!("theme-{i}")])
        });
        if !errors.is_empty() {
            self.status = errors.join(" · ")
        }
    }
    fn gallery(&mut self, ui: &mut Ui, t: f32) {
        ui.heading("Темы рабочего стола");
        ui.horizontal_wrapped(|ui| {
            ui.label("Также менять");
            for (flag, label) in self.options.iter_mut().zip(["Обои", "Акцент Windows"]) {
                ui.checkbox(flag, label);
            }
        });
        if self.options[0] {
            ui.small("При смене обоев показ слайдов остановится.");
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
                    let (name, desc, _, _, ink) = themes::THEMES[i];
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
                            ui.small(desc);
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
    fn preview(&mut self, ui: &Ui, r: Rect, i: usize, t: f32) {
        let key = format!("theme-{i}");
        let tex = self.textures.entry(key.clone()).or_insert_with(|| {
            let img = themes::render(i, 640, 360);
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
                    self.preview(ui, r, themes::index(&self.settings), t)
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
                    self.tab = 4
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
                    let mut enabled = self.settings["slideshow"].as_bool().unwrap_or(false);
                    let mut interval = self.settings["slideshow_interval"].as_u64().unwrap_or(15);
                    ui.horizontal(|ui| {
                        if ui.checkbox(&mut enabled, "Слайдшоу").changed() {
                            self.settings["slideshow"] = json!(enabled);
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
                for i in 0..10 {
                    card().show(ui, |ui| {
                        let (r, _) = ui
                            .allocate_exact_size(vec2(ui.available_width(), 155.), Sense::hover());
                        self.preview(ui, r, i, t);
                        if button(ui, themes::THEMES[i].0) {
                            self.wallpaper(i)
                        }
                    });
                }
            }
            2 => {
                for v in catalog["ICON_PRESETS"].as_array().unwrap() {
                    card().show(ui, |ui| {
                        ui.set_min_width(ui.available_width());
                        ui.heading(txt(&v[1]));
                        ui.label(txt(&v[2]));
                        if button(ui, "Применить") {
                            self.result(system::icons(txt(&v[0])))
                        }
                    });
                }
            }
            3 => {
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
            4 => {
                ui.label("Эффекты появляются на рабочем столе. Нажми Win + D, чтобы посмотреть.");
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
            5 => {
                ui.heading(art::countdown());
                if button(ui, "Запустить заставку") {
                    self.show_full("--screen")
                }
                let mut idle = self.settings["screensaver_idle"].as_bool().unwrap_or(false);
                if ui
                    .checkbox(&mut idle, "Запускать через 5 минут бездействия")
                    .changed()
                {
                    self.settings["screensaver_idle"] = json!(idle);
                    self.persist()
                }
                card().show(ui, |ui| self.effect(ui, "countdown", t));
            }
            6 => {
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
            7 => {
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
            _ => {}
        }
    }
}
impl eframe::App for Studio {
    fn update(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        let t = ctx.input(|i| i.time) as f32;
        if self.minimize {
            ctx.send_viewport_cmd(ViewportCommand::Minimized(true));
            self.minimize = false
        }
        if ctx.input(|i| i.key_pressed(Key::F11) || (self.full && i.key_pressed(Key::Escape))) {
            self.full = !self.full;
            ctx.send_viewport_cmd(ViewportCommand::Fullscreen(self.full))
        }
        let (name, _, shade, _, ink) = themes::THEMES[themes::index(&self.settings)];
        let tint = themes::color(ink);
        let background = themes::color(shade);
        TopBottomPanel::top("brand")
            .frame(Frame::new().fill(background).inner_margin(15))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.heading(RichText::new("Спектр").size(23.).strong());
                    ui.colored_label(tint, format!("{name}  ·  2.1"));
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
                    for (i, name) in TABS.iter().enumerate() {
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
                    if ui.checkbox(&mut self.auto, "Автозапуск").changed() {
                        self.result(system::startup(self.auto))
                    }
                });
            });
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
                let _ = fs::write("window-check.txt", "8 tabs");
                ctx.send_viewport_cmd(ViewportCommand::Close);
            }
        }
        if !self.testing {
            if self.settings["slideshow"].as_bool().unwrap_or(false)
                && self.slide.elapsed().as_secs()
                    >= 60
                        * self.settings["slideshow_interval"]
                            .as_u64()
                            .unwrap_or(15)
                            .max(1)
            {
                self.slide_index = (self.slide_index + 1) % 10;
                self.wallpaper(self.slide_index);
            }
            if self.settings["screensaver_idle"].as_bool().unwrap_or(false)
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
            if matches!(self.tab, 0 | 1 | 4 | 6) {
                40
            } else {
                250
            },
        ));
    }
}
impl Drop for Studio {
    fn drop(&mut self) {
        stop(&mut self.overlay);
        stop(&mut self.show);
        self.settings["fullscreen"] = json!(self.full);
        self.persist();
    }
}
