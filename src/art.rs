use super::*;
use std::f32::consts::TAU;
const WHITE: Color32 = Color32::WHITE;
const GOLD: Color32 = Color32::from_rgb(255, 215, 124);
const BLUE: Color32 = Color32::from_rgb(161, 202, 255);
const PINK: Color32 = Color32::from_rgb(255, 132, 174);
const COLORS: [Color32; 5] = [GOLD, MINT, PINK, BLUE, VIOLET];
fn noise(i: usize) -> f32 {
    ((i as f32 * 741.183).sin() * 15981.3).fract().abs()
}
fn tri(p: &Painter, a: Pos2, b: Pos2, c: Pos2, color: Color32) {
    p.add(Shape::convex_polygon(vec![a, b, c], color, Stroke::NONE));
}
fn glow(p: &Painter, x: Pos2, r: f32, c: Color32) {
    for i in (1..=4).rev() {
        p.circle_filled(x, r * (i as f32 + 1.), c.gamma_multiply(0.06));
    }
    p.circle_filled(x, r, c);
}
fn star(p: &Painter, x: Pos2, r: f32, color: Color32) {
    for i in 0..3 {
        let d = Vec2::angled(i as f32 * TAU / 6.) * r;
        p.line_segment([x - d, x + d], (1.4, color));
    }
}
pub fn sky(p: &Painter, r: Rect, t: f32, warm: bool) {
    let p = &p.with_clip_rect(r);
    for i in 0..60 {
        let f = i as f32 / 60.;
        let col = if warm {
            [91. + 158. * f, 50. + 102. * f, 81. + 14. * f]
        } else {
            [28. + 74. * f, 28. + 84. * f, 69. + 129. * f]
        };
        p.rect_filled(
            Rect::from_min_size(
                r.min + vec2(0., f * r.height()),
                vec2(r.width(), r.height() / 60. + 1.),
            ),
            0.,
            Color32::from_rgb(col[0] as u8, col[1] as u8, col[2] as u8),
        );
    }
    let at = |x: f32, y: f32| pos2(r.left() + x * r.width(), r.top() + y * r.height());
    if !warm {
        for i in 0..15 {
            let pts = (0..60)
                .map(|j| {
                    let x = j as f32 / 59.;
                    at(
                        x,
                        0.18 + 0.12 * (x * 10. + t * 0.2).sin() + i as f32 * 0.012,
                    )
                })
                .collect();
            p.add(Shape::line(
                pts,
                Stroke::new(4.0_f32, MINT.gamma_multiply(i as f32 * 0.019)),
            ));
        }
    }
    for i in 1..58 {
        p.circle_filled(
            at(noise(i), noise(i + 57) * 0.67),
            0.7 + noise(i * 3),
            WHITE.gamma_multiply(0.66 + 0.3 * (i as f32 + t).sin()),
        );
    }
    glow(p, at(0.8, 0.35), r.height() * 0.1, GOLD);
    for i in 0..14 {
        let x = i as f32 / 12.;
        let y = 0.4 + noise(i) * 0.28;
        tri(
            p,
            at(x - 0.18, 1.),
            at(x, y),
            at(x + 0.18, 1.),
            Color32::from_rgb(51, 53, 98),
        );
        tri(
            p,
            at(x - 0.04, y + 0.12),
            at(x, y),
            at(x + 0.04, y + 0.12),
            BLUE,
        );
    }
    for i in 0..64 {
        let x = i as f32 / 63.;
        let h = 0.08 + noise(i * 4) * 0.31;
        tri(p, at(x - 0.027, 1.), at(x, 1. - h), at(x + 0.027, 1.), CARD);
    }
}
fn tree(p: &Painter, base: Pos2, h: f32, t: f32) {
    for i in 0..4 {
        let center = base - vec2(0., h * (0.1 + i as f32 * 0.19));
        let radius = h * (0.39 - 0.06 * i as f32);
        tri(
            p,
            center - vec2(radius, 0.),
            center - vec2(0., h * 0.36),
            center + vec2(radius, 0.),
            Color32::from_rgb(20, 119 + i * 15, 112),
        );
        for j in -2..=2 {
            let x = center + vec2(j as f32 * radius * 0.34, -5. - (j * j) as f32 * 2.);
            glow(
                p,
                x,
                3. + (t * 3. + j as f32).sin(),
                COLORS[((j + 2) as usize + i as usize) % 5],
            );
        }
    }
    glow(p, base - vec2(0., h * 1.03), 6., GOLD);
}
fn snowman(p: &Painter, base: Pos2, t: f32) {
    let head = base - vec2(0., 69.);
    for s in [-1., 1.] {
        let hand = base + vec2(s * 46., -56. + (4. * t).sin() * 8.);
        p.line_segment([base + vec2(0., -29.), hand], (4., GOLD));
        p.circle_filled(hand, 6., PINK);
    }
    p.circle_filled(base - vec2(0., 27.), 30., WHITE);
    p.circle_filled(head, 23., WHITE);
    for s in [-1., 1.] {
        p.circle_filled(head + vec2(s * 7., -4.), 2.6, BG);
    }
    tri(
        p,
        head,
        head + vec2(17., 5.),
        head + vec2(0., 6.),
        Color32::from_rgb(255, 145, 35),
    );
    for (y, width) in [(-20., 46.), (19., 42.)] {
        p.rect_filled(
            Rect::from_center_size(head + vec2(0., y), vec2(width, 10.)),
            5.,
            PINK,
        );
    }
    p.circle_filled(head - vec2(0., 30.), 11., PINK);
}
pub fn fox(p: &Painter, base: Pos2, t: f32, dir: f32, greeting: bool) {
    let phase = t % 18.;
    let sleep = phase > 13. && !greeting;
    let jump = if greeting {
        (t * 6.).sin().abs() * 18.
    } else if (6.0..7.).contains(&phase) {
        ((phase - 6.) * 3.14159).sin() * 22.
    } else {
        0.
    };
    let at = |x: f32, y: f32| base + vec2(x * dir, -y - jump);
    let oval = |x, y, w, h, color| {
        p.add(Shape::ellipse_filled(at(x, y), vec2(w, h), color));
    };
    let dark = Color32::from_rgb(37, 39, 75);
    let wag = (t * 5.).sin() * 6.;
    if !sleep {
        oval(-34., 23. + wag, 23., 13., BLUE);
        oval(-48., 27. + wag, 12., 11., WHITE);
        tri(
            p,
            at(-60., 27. + wag),
            at(-61., 45. + wag),
            at(-40., 32. + wag),
            WHITE,
        );
        for s in [-1., 1.] {
            oval(s * 15. - 4. + s * (11. * t).sin() * 4., 8., 6., 8., BLUE);
        }
    }
    oval(-7., 18., 27., 14., WHITE);
    let h = if sleep {
        23. + (t * 3.).sin()
    } else {
        38. + (t * 5.).sin()
    };
    oval(10., h - 14., 21., 6., VIOLET);
    for s in [-1., 1.] {
        tri(
            p,
            at(12. + s * 22., h),
            at(12. + s * 21., h + 29.),
            at(12., h + 10.),
            WHITE,
        );
        tri(
            p,
            at(12. + s * 18., h + 5.),
            at(12. + s * 19., h + 23.),
            at(12. + s * 8., h + 10.),
            PINK,
        );
    }
    oval(12., h, 24., 16., WHITE);
    for s in [-1., 1.] {
        let x = 14. + s * 11.;
        oval(x + s * 4., h - 4., 4., 2., PINK);
        if sleep || t % 4. < 0.14 {
            p.line_segment([at(x - 3., h), at(x + 3., h)], (2., dark));
        } else {
            oval(x, h + 2., 3., 4., dark);
            oval(x + 1., h + 3., 1., 1., WHITE);
        }
    }
    oval(15., h - 3., 3., 2., dark);
    if sleep {
        oval(-8., 8., 31., 8., BLUE);
        oval(13., 8., 11., 7., WHITE);
        p.text(
            at(41., 42. + t.fract() * 10.),
            Align2::CENTER_CENTER,
            "z",
            FontId::proportional(17.),
            MINT,
        );
    } else if greeting {
        p.text(
            at(14., 79.),
            Align2::CENTER_CENTER,
            "♥",
            FontId::proportional(21.),
            PINK,
        );
    } else if phase > 4.5 && phase < 6.5 {
        star(p, at(21., 90. - (phase - 4.5) * 16. - jump), 6., MINT);
    }
}
pub fn countdown() -> String {
    let now = Local::now();
    let next = chrono::NaiveDate::from_ymd_opt(now.year() + 1, 1, 1)
        .unwrap()
        .and_hms_opt(0, 0, 0)
        .unwrap();
    let s = (next - now.naive_local()).num_seconds();
    format!(
        "До {} года    {} дн.   {:02}:{:02}:{:02}",
        now.year() + 1,
        s / 86400,
        s / 3600 % 24,
        s / 60 % 60,
        s % 60
    )
}
pub fn globe(p: &Painter, center: Pos2, t: f32, shake: f32) {
    glow(p, center, 153., Color32::from_rgb(33, 49, 92));
    p.circle_stroke(center, 153., (5., BLUE));
    tree(p, center + vec2(-27., 60.), 161., t);
    snowman(p, center + vec2(60., 76.), t);
    for i in 1..105 {
        let x = noise(i) * 276. - 138.;
        let edge = (145. * 145. - x * x).sqrt();
        let phase = (noise(i + 155) + t * 0.09 + shake * 0.6).fract();
        p.circle_filled(
            center + vec2(x, edge * (phase * 2. - 1.)),
            1. + noise(i + 87) * 2.,
            WHITE,
        );
    }
    p.rect_filled(
        Rect::from_center_size(center + vec2(0., 161.), vec2(194., 44.)),
        14.,
        Color32::from_rgb(103, 71, 44),
    );
    p.text(
        center + vec2(0., 161.),
        Align2::CENTER_CENTER,
        (Local::now().year() + 1).to_string(),
        FontId::proportional(22.),
        GOLD,
    );
}
const SESSION: &str = "icon-session.json";
pub fn sync_overlay(c: &Value, paused: bool) -> Result<(), String> {
    let enabled = !paused
        && (c["desktop_live"] != false || c["match_taskbar_icons"] == true || has_effects(c));
    launch_overlay(enabled, std::process::id())
}
fn has_effects(c: &Value) -> bool {
    c["island"] == true
        || widgets::enabled(c)
        || c["effects"].as_array().is_some_and(|list| !list.is_empty())
}
fn background_enabled(c: &Value) -> bool {
    let (desk, bar) = motion(c);
    desk || bar || has_effects(c)
}
fn background_config(c: &mut Value) {
    let (desk, bar) = motion(c);
    c["desktop_live"] = json!(desk);
    c["match_taskbar_icons"] = json!(bar);
}
pub fn start_background(c: &Value) -> Result<(), String> {
    launch_overlay(background_enabled(c), 0)
}
#[test]
fn effects_survive_without_icon_animation() {
    let mut c = json!({"desktop_live":true,"animate_desktop":false,"match_taskbar_icons":true,"animate_bar":false});
    assert!(!background_enabled(&c));
    let selected = json!([
        "theme-4",
        "snow",
        "fox",
        "garland",
        "cursor_trail",
        "taskbar_garland",
        "fireworks"
    ]);
    c["effects"] = selected.clone();
    assert!(background_enabled(&c));
    background_config(&mut c);
    assert_eq!(motion(&c), (false, false));
    assert_eq!(c["effects"], selected);
    assert!(background_enabled(&c));
    c["effects"] = json!([]);
    assert!(!background_enabled(&c));
}
fn launch_overlay(enabled: bool, parent: u32) -> Result<(), String> {
    let id = if enabled {
        format!(
            "{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        )
    } else {
        String::new()
    };
    save(SESSION, &json!(id))?;
    if enabled {
        Command::new(std::env::current_exe().map_err(|e| e.to_string())?)
            .args(["--overlay", &parent.to_string(), &id])
            .spawn()
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}
pub fn acquire(id: &str) -> std::io::Result<Option<fs::File>> {
    if id.is_empty() {
        return Ok(None);
    }
    let lock = fs::OpenOptions::new()
        .create(true)
        .read(true)
        .write(true)
        .truncate(false)
        .open(prefs().join("icon-player.lock"))?;
    lock.lock()?;
    Ok((load(SESSION) == id).then_some(lock))
}
fn motion(c: &Value) -> (bool, bool) {
    (
        c["desktop_live"] != false && c["animate_desktop"] != false,
        c["match_taskbar_icons"] == true && c["animate_bar"] != false,
    )
}
#[test]
fn independent_background_icons() {
    assert_eq!(motion(&json!({"match_taskbar_icons":true})), (true, true));
    assert_eq!(
        motion(&json!({"desktop_live":false,"match_taskbar_icons":true})),
        (false, true)
    );
    assert_eq!(
        motion(&json!({"match_taskbar_icons":true,"animate_bar":false})),
        (true, false)
    );
    assert_eq!(motion(&json!({"animate_desktop":false})), (false, false));
}
pub struct Show {
    session: String,
    kind: String,
    parent: u32,
    island: island::Island,
    stats: widgets::Stats,
    live: desktop::Live,
    _bar: Option<bar::Bar>,
    config: Value,
    start: Instant,
    last: Instant,
    texture: Option<TextureHandle>,
    mouse: (i32, i32),
    trail: Vec<(Pos2, f32)>,
    hello: f32,
}
impl Show {
    pub fn new(ctx: &Context, kind: &str, parent: u32) -> Self {
        let mut config = load("settings.json");
        if kind == "--overlay" && parent == 0 {
            background_config(&mut config);
        }
        if kind == "--overlay" {
            weather::start(&config);
        }
        let texture = if kind == "--overlay" {
            None
        } else {
            image_file(ctx, &base().join("wallpapers/new-year-2027.png"))
        };
        Self {
            session: std::env::args().nth(3).unwrap_or_default(),
            kind: kind.into(),
            island: if kind == "--overlay" {
                island::Island::start(&config)
            } else {
                Default::default()
            },
            stats: Default::default(),
            live: Default::default(),
            _bar: (kind == "--overlay" && config["match_taskbar_icons"] == true).then(|| {
                bar::Bar::start(
                    app_icons::icon_theme(&config),
                    config["cosmic_art"] != false,
                    config["animate_bar"] != false,
                )
            }),
            parent,
            config,
            start: Instant::now(),
            last: Instant::now(),
            texture,
            mouse: system::pointer(),
            trail: vec![],
            hello: -1.,
        }
    }
}
impl eframe::App for Show {
    fn clear_color(&self, _: &Visuals) -> [f32; 4] {
        [0.; 4]
    }
    fn update(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        let overlay = self.kind == "--overlay";
        let t = self.start.elapsed().as_secs_f32()
            * if overlay {
                self.config["fx_speed"].as_f64().unwrap_or(100.) as f32 / 100.
            } else {
                1.
            };
        if self.last.elapsed().as_millis() > 500 {
            if overlay && load(SESSION).as_str().is_some_and(|id| id != self.session) {
                ctx.send_viewport_cmd(ViewportCommand::Close);
                return;
            }
            if self.parent != 0 && !system::alive(self.parent) {
                if overlay && background_enabled(&self.config) {
                    self.parent = 0;
                    background_config(&mut self.config);
                    if self.config["match_taskbar_icons"] != true {
                        self._bar = None;
                    }
                } else {
                    ctx.send_viewport_cmd(ViewportCommand::Close);
                    return;
                }
            }
            self.last = Instant::now();
        }
        let p = ctx.layer_painter(LayerId::background());
        let r = ctx.screen_rect();
        let w = r.width();
        let h = r.height();
        let (desktop, bar) = system::visibility();
        let (mx, my) = system::pointer();
        let scale = ctx.pixels_per_point();
        let pointer = pos2(mx as f32 / scale, my as f32 / scale);
        let bottom = (system::screen().2 as f32 / scale).min(h);
        let on = |name: &str| {
            self.config["effects"]
                .as_array()
                .is_some_and(|v| v.iter().any(|e| e == name))
        };
        let mut active = !overlay || desktop;
        if overlay && self.config["desktop_live"] != false {
            self.live.paint(
                ctx,
                &p,
                t,
                app_icons::icon_theme(&self.config),
                self.config["animate_desktop"] != false,
            );
        }
        if !overlay {
            if t > 0.6
                && ((mx - self.mouse.0).abs() + (my - self.mouse.1).abs() > 10
                    || ctx.input(|i| i.pointer.any_pressed() || !i.keys_down.is_empty()))
            {
                ctx.send_viewport_cmd(ViewportCommand::Close)
            }
            if let Some(img) = &self.texture {
                p.image(
                    img.id(),
                    r,
                    Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
                    Color32::from_gray(95),
                );
            } else {
                sky(&p, r, t, false)
            }
            let message = if self.kind == "--card" {
                format!(
                    "{}\n\n{}",
                    txt(&self.config["card_greeting"]),
                    txt(&self.config["card_wish"])
                )
            } else {
                countdown()
            };
            p.text(
                r.center(),
                Align2::CENTER_CENTER,
                message,
                FontId::proportional((w / 35.).clamp(20., 50.)),
                WHITE,
            );
        }
        if overlay && bar && (on("taskbar") || on("taskbar_garland")) {
            active = true;
            for i in 0..80 {
                let a = i as f32 / 80.;
                let c = if on("taskbar") {
                    GOLD
                } else {
                    COLORS[(i + (t * 3.) as usize) % 5]
                };
                glow(
                    &p,
                    pos2(w * a, bottom + 3.),
                    3. + (t * 3. + a * 30.).sin(),
                    c,
                );
            }
        }
        if !overlay || desktop {
            if overlay {
                for i in 0..10 {
                    if on(&format!("theme-{i}")) {
                        themes::fx(&p, r, i, t)
                    }
                }
            }
            if !overlay || on("snow") || on("rain") {
                for i in 1..if overlay {
                    self.config["fx_density"].as_u64().unwrap_or(148).min(500) as usize
                } else {
                    148
                } {
                    let speed = 24. + noise(i) * 66.;
                    let x = (noise(i + 2) * w
                        + t * self.config["fx_wind"].as_f64().unwrap_or(0.) as f32
                        + 15. * (t + i as f32).sin())
                    .rem_euclid(w);
                    let y = (noise(i + 39) * h + t * speed) % h;
                    if overlay && on("rain") && (!on("snow") || i % 2 == 0) {
                        glow(&p, pos2(x, y), 2., GOLD)
                    } else if i % 7 == 0 {
                        star(&p, pos2(x, y), 5., WHITE)
                    } else {
                        p.circle_filled(pos2(x, y), 1. + noise(i) * 2., WHITE);
                    }
                }
            }
            if overlay {
                if on("tree") {
                    tree(&p, pos2(w - 145., bottom - 20.), 244., t)
                }
                if on("snowman") {
                    snowman(&p, pos2(84., bottom - 6.), t)
                }
                if on("fox") {
                    let phase = t % 18.;
                    let d = if (t / 18.) as i32 % 2 == 0 { 1. } else { -1. };
                    let x = w * 0.5
                        + d * ((phase.min(4.5) + (phase - 7.).clamp(0., 6.)) / 10.5 - 0.5)
                            * (w - 180.);
                    let base = pos2(x, bottom - 5.);
                    if pointer.distance(base) < 90. {
                        self.hello = t + 1.4
                    }
                    fox(&p, base, t, d, t < self.hello)
                }
                if on("countdown") {
                    p.text(
                        pos2(w / 2., 95.),
                        Align2::CENTER_CENTER,
                        countdown(),
                        FontId::proportional(25.),
                        WHITE,
                    );
                }
                if on("cursor_trail") {
                    self.trail.retain(|(_, time)| t - *time < 0.7);
                    self.trail.push((pointer, t));
                    for (x, time) in &self.trail {
                        star(
                            &p,
                            *x + vec2(0., (t - time) * 35.),
                            6. * (1. - (t - time) / 0.7),
                            MINT,
                        )
                    }
                }
                if on("perimeter") || on("garland") {
                    for i in 0..64 {
                        let a = i as f32 / 64.;
                        let c = COLORS[(i + (t * 3.) as usize) % 5];
                        if on("garland") {
                            glow(&p, pos2(w * a, 12. + 24. * (a * 19.).sin().abs()), 5., c)
                        }
                        if on("perimeter") {
                            for x in [
                                pos2(w * a, 6.),
                                pos2(w * a, h - 6.),
                                pos2(5., a * h),
                                pos2(w - 5., a * h),
                            ] {
                                glow(&p, x, 3., c)
                            }
                        }
                    }
                }
                if on("icicles") {
                    for i in 1..80 {
                        let x = w * i as f32 / 80.;
                        tri(
                            &p,
                            pos2(x - 8., 0.),
                            pos2(x + 8., 0.),
                            pos2(x, 25. + noise(i) * 72.),
                            BLUE,
                        )
                    }
                }
                if on("stars") {
                    for i in 1..36 {
                        let a = (t * 0.25 + noise(i)).fract();
                        let end = pos2(noise(i + 1) * w - a * 380., a * h);
                        p.line_segment(
                            [end, end + vec2(28., -45.)],
                            (1.4, BLUE.gamma_multiply(0.6)),
                        );
                        star(&p, end, 4., GOLD);
                    }
                }
                if on("lanterns") {
                    for i in 1..11 {
                        let x = pos2(
                            noise(i) * w + (t + i as f32).sin() * 18.,
                            h - (noise(i) * h + t * 29.) % h,
                        );
                        glow(&p, x, 12., GOLD);
                        p.rect_filled(
                            Rect::from_center_size(x, vec2(23., 31.)),
                            7.,
                            Color32::from_rgb(252, 113, 53),
                        );
                        glow(&p, x, 6., GOLD);
                    }
                }
                if on("fireworks") {
                    for i in 1..5 {
                        let a = (noise(i) + t * 0.38).fract();
                        let c = pos2(w * noise(i + 14), h * noise(i + 5) * 0.7);
                        for j in 0..28 {
                            let delta = Vec2::angled(j as f32 * TAU / 28.) * a * 162.;
                            p.line_segment(
                                [c + delta * 0.81, c + delta],
                                (2., COLORS[i].gamma_multiply(1. - a)),
                            );
                        }
                    }
                }
            }
        }
        if overlay && desktop {
            self.stats.paint(&p, r, &self.config);
        }
        if overlay {
            active |= self.island.paint(&p, r, &self.config, desktop || bar);
        }
        ctx.request_repaint_after(Duration::from_millis(if active {
            1000 / self.config["fx_fps"].as_u64().unwrap_or(30).clamp(10, 60)
        } else {
            280
        }));
    }
}
