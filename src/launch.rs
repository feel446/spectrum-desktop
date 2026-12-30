use super::*;
#[derive(Default)]
pub struct Panel {
    query: String,
    group: String,
    items: Vec<(PathBuf, String, String, Option<TextureHandle>)>,
    favorites: Vec<PathBuf>,
    ready: bool,
    status: String,
}
fn open(path: &Path) -> bool {
    if !icon_editor::valid(path) && !path.is_dir() {
        return false;
    }
    unsafe {
        windows_sys::Win32::UI::Shell::ShellExecuteW(
            std::ptr::null_mut(),
            std::ptr::null(),
            system::wide(&path.to_string_lossy()).as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            1,
        ) as isize
            > 32
    }
}
impl Panel {
    fn scan(&mut self, ctx: &Context) {
        self.ready = true;
        self.items.clear();
        self.favorites = serde_json::from_value(load("favorites.json")).unwrap_or_default();
        let _com = icon_editor::init();
        let theme = app_icons::icon_theme(&load("settings.json"));
        let font = app_icons::font().ok();
        let Ok(root) = packs::root() else { return };
        let mut roots = vec![root.clone()];
        if let Some(p) = std::env::var_os("PUBLIC") {
            roots.push(PathBuf::from(p).join("Desktop"));
        }
        let linked = serde_json::from_value::<Vec<PathBuf>>(load("links.json")).unwrap_or_default();
        for path in &linked {
            if !roots.contains(path) && path.is_dir() {
                roots.push(path.clone());
            }
        }
        for r in roots {
            let mut dirs = vec![r.clone()];
            if let Ok(files) = r.read_dir() {
                dirs.extend(
                    files
                        .flatten()
                        .map(|e| e.path())
                        .filter(|p| p.is_dir() && !p.is_symlink()),
                );
            }
            for d in dirs {
                let group = if d == root {
                    "Рабочий стол".into()
                } else if d == r && !linked.contains(&r) {
                    "Общие".into()
                } else {
                    d.file_name()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .to_string()
                };
                let Ok(items) = d.read_dir() else { continue };
                for f in items.flatten() {
                    let p = f.path();
                    if p.is_symlink() || !(icon_editor::valid(&p) || (d == r && p.is_dir())) {
                        continue;
                    }
                    let label = p
                        .file_stem()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .to_string();
                    let image = if p.is_dir() {
                        None
                    } else {
                        app_icons::collection(theme, &label)
                            .or_else(|| {
                                let orig = app_icons::source(
                                    &p,
                                    &app_icons::cache(&prefs().join("app-icons"), &p),
                                );
                                if let Some(f) = &font {
                                    Some(app_icons::desktop_art(
                                        theme,
                                        &label,
                                        orig.as_ref(),
                                        "◆",
                                        f,
                                    ))
                                } else {
                                    orig
                                }
                            })
                            .map(|im| {
                                let im = image::imageops::thumbnail(&im, 54, 54);
                                ctx.load_texture(
                                    label.clone(),
                                    ColorImage::from_rgba_unmultiplied(
                                        [im.width() as usize, im.height() as usize],
                                        im.as_raw(),
                                    ),
                                    TextureOptions::LINEAR,
                                )
                            })
                    };
                    self.items.push((p, label, group.clone(), image));
                }
            }
        }
        self.items.sort_by_key(|v| v.1.to_lowercase());
    }
    fn view(&mut self, ui: &mut Ui) {
        if !self.ready {
            self.scan(ui.ctx());
        }
        ui.horizontal(|ui| {
            ui.heading("Приложения");
            if ui.button("Обновить").clicked() {
                self.scan(ui.ctx());
            }
            ui.add(
                TextEdit::singleline(&mut self.query)
                    .hint_text("Найти приложение…")
                    .desired_width(220.),
            );
        });
        ui.collapsing("Связанные папки", |ui| {
            let mut list =
                serde_json::from_value::<Vec<PathBuf>>(load("links.json")).unwrap_or_default();
            let mut changed = false;
            if ui.button("Добавить папку…").clicked() {
                let _init = icon_editor::init();
                match unsafe { icon_editor::pick_kind(4) } {
                    Ok(Some(dir)) if !list.contains(&dir) => {
                        list.push(dir);
                        changed = true;
                    }
                    Err(e) => self.status = e.to_string(),
                    _ => (),
                }
            }
            list.retain(|d| {
                let mut keep = true;
                ui.horizontal_wrapped(|ui| {
                    if ui.button("Открыть").clicked() {
                        open(d);
                    }
                    if ui.button("Отвязать").clicked() {
                        keep = false;
                        changed = true;
                    }
                    ui.label(d.display().to_string());
                });
                keep
            });
            ui.small("В панели появятся ярлыки и вложенные папки. Отвязка не удаляет файлы.");
            if changed {
                match save("links.json", &json!(list)) {
                    Ok(()) => {
                        self.group.clear();
                        self.ready = false;
                    }
                    Err(e) => self.status = e,
                }
            }
        });
        let groups = self
            .items
            .iter()
            .map(|v| v.2.clone())
            .collect::<std::collections::BTreeSet<_>>();
        ui.horizontal_wrapped(|ui| {
            ui.selectable_value(&mut self.group, String::new(), "Все");
            ui.selectable_value(&mut self.group, "*".into(), "Избранное");
            for g in groups {
                ui.selectable_value(&mut self.group, g.clone(), g);
            }
        });
        ui.small("Правой кнопкой по плитке можно добавить её в избранное или убрать оттуда.");
        ui.colored_label(MINT, &self.status);
        let q = self.query.to_lowercase();
        ScrollArea::vertical().show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                for (p, name, group, tex) in &self.items {
                    let pinned = self.favorites.contains(p);
                    if !name.to_lowercase().contains(&q)
                        || !(self.group.is_empty()
                            || self.group == *group
                            || self.group == "*" && pinned)
                    {
                        continue;
                    }
                    let (r, res) = ui.allocate_exact_size(vec2(115., 108.), Sense::click());
                    let paint = ui.painter_at(r);
                    paint.rect_filled(
                        r,
                        15,
                        if res.hovered() {
                            Color32::from_rgb(56, 58, 98)
                        } else {
                            CARD
                        },
                    );
                    if let Some(tex) = tex {
                        paint.image(
                            tex.id(),
                            Rect::from_center_size(r.center() - vec2(0., 13.), vec2(50., 50.)),
                            Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
                            Color32::WHITE,
                        );
                    } else {
                        paint.text(
                            r.center() - vec2(0., 13.),
                            Align2::CENTER_CENTER,
                            if p.is_dir() { "▰" } else { "◆" },
                            FontId::proportional(32.),
                            VIOLET,
                        );
                    }
                    if pinned {
                        paint.circle_filled(r.min + vec2(12., 12.), 4., MINT);
                    }
                    let mut label = name.chars().take(13).collect::<String>();
                    if label.len() < name.len() {
                        label.push('…')
                    }
                    paint.text(
                        r.center() + vec2(0., 30.),
                        Align2::CENTER_CENTER,
                        label,
                        FontId::proportional(13.),
                        Color32::WHITE,
                    );
                    if res.clicked() {
                        if open(p) {
                            ui.ctx().send_viewport_cmd(ViewportCommand::Close)
                        } else {
                            self.status = format!("Не удалось открыть {name}")
                        }
                    }
                    if res.secondary_clicked() {
                        if pinned {
                            self.favorites.retain(|v| v != p)
                        } else {
                            self.favorites.push(p.clone())
                        };
                        if let Err(e) = save("favorites.json", &json!(self.favorites)) {
                            self.status = e
                        }
                    }
                    res.on_hover_text(name);
                }
            });
        });
    }
}
impl eframe::App for Panel {
    fn update(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        if ctx.input(|i| i.key_pressed(Key::Escape)) {
            ctx.send_viewport_cmd(ViewportCommand::Close)
        }
        CentralPanel::default()
            .frame(Frame::new().fill(BG).inner_margin(20))
            .show(ctx, |ui| self.view(ui));
    }
}
pub fn start() -> Result<(), String> {
    Command::new(std::env::current_exe().map_err(|e| e.to_string())?)
        .arg("--launch")
        .spawn()
        .map(|_| ())
        .map_err(|e| e.to_string())
}
