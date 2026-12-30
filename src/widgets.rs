use super::*;
use windows_sys::Win32::{
    Foundation::FILETIME,
    System::{
        SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX},
        Threading::GetSystemTimes,
    },
};
pub const ITEMS: [(&str, &str); 6] = [
    ("clock", "Часы и дата"),
    ("calendar", "Календарь"),
    ("note", "Заметка"),
    ("weather", "Погода"),
    ("stats", "Процессор и память"),
    ("player", "Плеер и уровень звука"),
];
pub fn enabled(v: &Value) -> bool {
    ITEMS.iter().any(|(k, _)| v["widgets"][*k] == true)
}
#[derive(Default)]
pub struct Stats {
    player: media::Player,
    weather: Value,
    weather_check: Option<Instant>,
    last: Option<Instant>,
    prev: (u64, u64),
    cpu: u32,
    ram: u32,
}
fn ticks(t: FILETIME) -> u64 {
    (t.dwHighDateTime as u64) << 32 | t.dwLowDateTime as u64
}
impl Stats {
    fn sample(&mut self) {
        if self.last.is_some_and(|t| t.elapsed().as_secs() < 1) {
            return;
        }
        self.last = Some(Instant::now());
        unsafe {
            let mut m: MEMORYSTATUSEX = std::mem::zeroed();
            m.dwLength = std::mem::size_of_val(&m) as u32;
            if GlobalMemoryStatusEx(&mut m) != 0 {
                self.ram = m.dwMemoryLoad;
            }
            let mut a: FILETIME = std::mem::zeroed();
            let mut b = a;
            let mut c = a;
            if GetSystemTimes(&mut a, &mut b, &mut c) != 0 {
                let total = ticks(b) + ticks(c);
                let idle = ticks(a);
                let dt = total.saturating_sub(self.prev.0);
                if dt > 0 {
                    self.cpu =
                        (100 * dt.saturating_sub(idle.saturating_sub(self.prev.1)) / dt) as u32;
                }
                self.prev = (total, idle);
            }
        }
    }
    pub fn paint(&mut self, p: &Painter, r: Rect, v: &Value) {
        if !enabled(v) {
            return;
        }
        let t = Local::now();
        let accent = themes::color(themes::THEMES[themes::index(v)].4);
        let count = ITEMS
            .iter()
            .filter(|(k, _)| v["widgets"][*k] == true)
            .count() as f32;
        let total = count * 106.
            + if v["widgets"]["calendar"] == true {
                148.
            } else {
                0.
            }
            + if v["widgets"]["note"] == true {
                26.
            } else {
                0.
            };
        let scale = (v["widget_scale"].as_f64().unwrap_or(100.) as f32 / 100.)
            .clamp(0.6, 1.8)
            .min(((r.height() - 80.) / total).max(0.25));
        let x = if v["widget_left"] == true {
            24.
        } else {
            r.right() - 24. - 224. * scale
        };
        let mut top = 24.;
        let dim = Color32::from_rgb(194, 204, 224);
        for (id, _) in ITEMS {
            if v["widgets"][id] != true {
                continue;
            }
            let height = match id {
                "clock" => 92.,
                "calendar" => 242.,
                "note" => 120.,
                _ => 94.,
            };
            let mut area = r;
            area.max.y = (r.bottom() - 52.).max(r.top() + 1.);
            let rect = placement(area, vec2(224., height) * scale, pos2(x, top), v, id);
            let style = v["widget_style"].as_u64().unwrap_or(0);
            let alpha = v["widget_alpha"].as_u64().unwrap_or(193).min(255) as u8;
            let radius = if style == 3 { 4 } else { 18 };
            if style != 2 {
                p.rect_filled(
                    rect.translate(vec2(0., 4.)),
                    radius,
                    Color32::from_black_alpha(35),
                );
                p.rect_filled(
                    rect,
                    radius,
                    Color32::from_rgba_unmultiplied(12, 17, 29, alpha),
                );
                if style == 1 {
                    let power = v["glow"].as_f64().unwrap_or(60.) as f32 / 100.;
                    for j in 1..=5 {
                        p.rect_stroke(
                            rect.expand(j as f32),
                            radius,
                            Stroke::new(1.5_f32, accent.gamma_multiply(power * 0.36 / j as f32)),
                            StrokeKind::Middle,
                        );
                    }
                }
                p.rect_stroke(
                    rect,
                    radius,
                    Stroke::new(
                        1.0_f32,
                        if style == 1 {
                            accent
                        } else {
                            Color32::from_white_alpha(42)
                        },
                    ),
                    StrokeKind::Inside,
                );
                if style == 3 {
                    p.rect_filled(
                        Rect::from_min_size(rect.min, vec2(3., rect.height())),
                        2,
                        accent,
                    );
                }
            }
            let pos = |a, b| rect.min + vec2(a, b) * scale;
            let label = |a, b, size, text: String, color| {
                p.text(
                    pos(a, b),
                    Align2::CENTER_CENTER,
                    text,
                    if v["mono"] == true {
                        FontId::monospace(size * scale)
                    } else {
                        FontId::proportional(size * scale)
                    },
                    color,
                );
            };
            let days = ["Пн", "Вт", "Ср", "Чт", "Пт", "Сб", "Вс"];
            let day = t.weekday().num_days_from_monday() as usize;
            match id {
                "player" => self.player.draw(p, rect, scale, accent),
                "clock" => {
                    label(
                        112.,
                        34.,
                        36.,
                        t.format(if v["clock_seconds"] == false {
                            "%H:%M"
                        } else {
                            "%H:%M:%S"
                        })
                        .to_string(),
                        Color32::WHITE,
                    );
                    label(
                        112.,
                        69.,
                        15.,
                        format!("{}  ·  {}", days[day], t.format("%d.%m.%Y")),
                        accent,
                    );
                }
                "note" => {
                    label(112., 20., 14., "ЗАМЕТКА".into(), accent);
                    let mut job = eframe::egui::text::LayoutJob::simple(
                        txt(&v["note"]).into(),
                        FontId::proportional(14. * scale),
                        Color32::WHITE,
                        194. * scale,
                    );
                    job.wrap.max_rows = 4;
                    p.galley(pos(15., 36.), p.layout_job(job), Color32::WHITE);
                }
                "weather" => {
                    if self
                        .weather_check
                        .is_none_or(|t| t.elapsed().as_secs() > 10)
                    {
                        self.weather_check = Some(Instant::now());
                        self.weather = load("weather.json");
                        if txt(&self.weather["query"]) != txt(&v["weather_city"]).trim() {
                            self.weather = Value::Null;
                        }
                    }
                    if let Some(temp) = self.weather["Temp"].as_f64() {
                        label(
                            112.,
                            25.,
                            19.,
                            format!(
                                "{}   {:.0}°C",
                                txt(&self.weather["City"])
                                    .chars()
                                    .take(12)
                                    .collect::<String>(),
                                temp
                            ),
                            Color32::WHITE,
                        );
                        label(
                            112.,
                            52.,
                            13.,
                            format!(
                                "Ощущается как {:.0}°C",
                                self.weather["Feels"].as_f64().unwrap_or(temp)
                            ),
                            accent,
                        );
                        label(
                            112.,
                            75.,
                            11.,
                            format!(
                                "Open-Meteo · {}",
                                txt(&self.weather["Fetched"])
                                    .chars()
                                    .take(16)
                                    .collect::<String>()
                                    .replace("T", " ")
                            ),
                            dim,
                        );
                    } else {
                        label(112., 48., 13., "Нет данных о погоде".into(), dim);
                    }
                }
                "calendar" => {
                    let month = [
                        "Январь",
                        "Февраль",
                        "Март",
                        "Апрель",
                        "Май",
                        "Июнь",
                        "Июль",
                        "Август",
                        "Сентябрь",
                        "Октябрь",
                        "Ноябрь",
                        "Декабрь",
                    ][t.month0() as usize];
                    label(
                        112.,
                        24.,
                        18.,
                        format!("{month}  {}", t.year()),
                        Color32::WHITE,
                    );
                    for (j, d) in days.iter().enumerate() {
                        label(28. + j as f32 * 28., 54., 12., d.to_string(), dim);
                    }
                    let offset = (day + 35 - t.day0() as usize) % 7;
                    for n in 1..=31 {
                        if t.date_naive().with_day(n).is_none() {
                            break;
                        }
                        let j = offset + n as usize - 1;
                        let a = 28. + (j % 7) as f32 * 28.;
                        let b = 80. + (j / 7) as f32 * 27.;
                        if n == t.day() {
                            p.circle_filled(pos(a, b), 12. * scale, accent);
                        }
                        label(
                            a,
                            b,
                            13.,
                            n.to_string(),
                            if n == t.day() { BG } else { Color32::WHITE },
                        );
                    }
                }
                _ => {
                    self.sample();
                    for (j, (name, value)) in [("Процессор", self.cpu), ("Память", self.ram)]
                        .iter()
                        .enumerate()
                    {
                        let y = 20. + 40. * j as f32;
                        p.text(
                            pos(16., y),
                            Align2::LEFT_CENTER,
                            *name,
                            FontId::proportional(14. * scale),
                            dim,
                        );
                        label(186., y, 14., format!("{value}%"), Color32::WHITE);
                        for (len, col) in [(100, Color32::from_white_alpha(40)), (*value, accent)] {
                            p.rect_filled(
                                Rect::from_min_size(
                                    pos(16., y + 13.),
                                    vec2(len as f32 * 1.92, 5.) * scale,
                                ),
                                3,
                                col,
                            );
                        }
                    }
                }
            }
            top += (height + 12.) * scale;
        }
    }
}

fn placement(area: Rect, size: Vec2, default: Pos2, s: &Value, id: &str) -> Rect {
    let xy = &s["widget_positions"][id];
    let free = (area.size() - size).max(Vec2::ZERO);
    let pos = if let (Some(x), Some(y)) = (xy[0].as_f64(), xy[1].as_f64()) {
        area.min + free * vec2(x as f32, y as f32)
    } else {
        default
    };
    Rect::from_min_size(pos.clamp(area.min, area.min + free), size)
}
pub fn arrange(ui: &mut Ui, r: Rect, s: &mut Value) {
    let (w, h, bottom) = system::screen();
    let factor = r.width() / w.max(1) as f32;
    let area = Rect::from_min_size(r.min, vec2(r.width(), factor * bottom.clamp(1, h) as f32));
    let mut top = area.top() + 24. * factor;
    let count = ITEMS
        .iter()
        .filter(|(k, _)| s["widgets"][*k] == true)
        .count() as f32;
    let total = count * 106.
        + if s["widgets"]["calendar"] == true {
            148.
        } else {
            0.
        }
        + if s["widgets"]["note"] == true {
            26.
        } else {
            0.
        };
    let scale = (s["widget_scale"].as_f64().unwrap_or(100.) as f32 / 100.)
        .clamp(0.6, 1.8)
        .min(((h as f32 - 80.) / total.max(1.)).max(0.25))
        * factor;
    for (id, name) in ITEMS {
        if s["widgets"][id] != true {
            continue;
        }
        let height = match id {
            "calendar" => 242.,
            "note" => 120.,
            _ => 94.,
        };
        let size = vec2(224., height) * scale;
        let left = if s["widget_left"] == true {
            r.left() + 24. * factor
        } else {
            r.right() - 24. * factor - size.x
        };
        let mut tile = placement(area, size, pos2(left, top), s, id);
        let res = ui
            .interact(tile, ui.id().with(("place", id)), Sense::drag())
            .on_hover_cursor(CursorIcon::Grab);
        if res.dragged() {
            let pos = tile.min + res.drag_delta();
            let frac = ((pos - area.min) / (area.size() - size).max(vec2(1., 1.)))
                .clamp(Vec2::ZERO, vec2(1., 1.));
            if !s["widget_positions"].is_object() {
                s["widget_positions"] = json!({});
            }
            s["widget_positions"][id] = json!([frac.x, frac.y]);
            tile = placement(area, size, pos, s, id);
        }
        let p = ui.painter_at(tile);
        p.rect_filled(tile, 8, Color32::from_black_alpha(197));
        p.rect_stroke(
            tile,
            8,
            Stroke::new(
                1.0_f32,
                if res.dragged() {
                    MINT
                } else {
                    Color32::from_white_alpha(150)
                },
            ),
            StrokeKind::Inside,
        );
        p.text(
            tile.center(),
            Align2::CENTER_CENTER,
            name.split_whitespace().next().unwrap_or(name),
            FontId::proportional((size.x / 8.).clamp(8., 16.)),
            Color32::WHITE,
        );
        top += (height + 12.) * scale;
    }
}
#[test]
fn bounds() {
    let v = json!({"widget_positions":{"clock":[1.1,-0.5]}});
    let rect = placement(
        Rect::from_min_size(Pos2::ZERO, vec2(500., 300.)),
        vec2(120., 70.),
        Pos2::ZERO,
        &v,
        "clock",
    );
    assert_eq!(rect.min, pos2(380., 0.));
}
