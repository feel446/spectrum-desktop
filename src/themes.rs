use super::*;
pub const THEMES: [(&str, &str, u32, u32, u32, &str); 10] = [
    (
        "Зима",
        "Снежинки",
        0x081936,
        0x457db3,
        0xb5eeff,
        "spectrum-0",
    ),
    (
        "Сакура",
        "Лепестки",
        0x331937,
        0xe68c9e,
        0xffc7dc,
        "spectrum-1",
    ),
    (
        "Осень",
        "Листопад",
        0x301c28,
        0xca5425,
        0xffbe64,
        "spectrum-2",
    ),
    (
        "Океан",
        "Пузырьки",
        0x021929,
        0x0679a0,
        0x61efff,
        "spectrum-3",
    ),
    (
        "Космос",
        "Метеоры",
        0x090822,
        0x50238d,
        0xc0adff,
        "spectrum-4",
    ),
    (
        "Киберпанк",
        "Неоновый дождь",
        0x10082d,
        0xe51e92,
        0x53faff,
        "spectrum-5",
    ),
    (
        "Тёмный минимализм",
        "Без анимации",
        0x090a0d,
        0x383c46,
        0xd3dae5,
        "spectrum-6",
    ),
    ("Огонь", "Искры", 0x16070f, 0xe3350f, 0xff9a38, "spectrum-7"),
    (
        "Природа",
        "Светлячки",
        0x062326,
        0x338260,
        0xc7ff80,
        "spectrum-8",
    ),
    (
        "RGB Gaming",
        "Цветные лучи",
        0x090818,
        0x6234ff,
        0xfb73eb,
        "spectrum-9",
    ),
];
pub fn index(v: &Value) -> usize {
    v["theme"].as_u64().filter(|n| *n < 10).unwrap_or(0) as usize
}
fn rgb(n: u32) -> [u8; 3] {
    [(n >> 16) as u8, (n >> 8) as u8, n as u8]
}
pub fn color(n: u32) -> Color32 {
    let [r, g, b] = rgb(n);
    Color32::from_rgb(r, g, b)
}
fn mix(a: [u8; 3], b: [u8; 3], f: f32) -> [u8; 3] {
    let f = f.clamp(0., 1.);
    std::array::from_fn(|i| (a[i] as f32 * (1. - f) + b[i] as f32 * f) as u8)
}
fn hue(x: f32) -> [u8; 3] {
    [0., 4., 2.]
        .map(|s| (48. + 207. * (((x * 6. + s).rem_euclid(6.) - 3.).abs() - 1.).clamp(0., 1.)) as u8)
}
pub fn render(i: usize, w: u32, h: u32) -> image::RgbImage {
    let (_, _, a, b, c, _) = THEMES[i];
    let (a, b, c) = (rgb(a), rgb(b), rgb(c));
    let ratio = w as f32 / h as f32;
    image::RgbImage::from_fn(w, h, |u, v| {
        let x = u as f32 / w as f32;
        let y = v as f32 / h as f32;
        let dx = (x - 0.69) * ratio;
        let dy = y - 0.37;
        let d = dx.hypot(dy);
        let mut col = mix(a, b, y * 0.68 + 0.58 / (1. + 12. * d * d));
        if i == 9 {
            let k = (x * 0.85 + y * 0.4 + 0.08 * (x * 6.).sin()) * 8.;
            let f = (k - k.round()).abs();
            col = mix(a, hue(k / 10.), 0.015 / (0.015 + f * f * 15.));
        } else if i == 6 {
            let k = (dx + 0.32).hypot(dy - 0.8);
            col = mix(a, b, (k * 4.).fract().powi(4) * 0.45);
        } else if i == 4 {
            let ring = (dx * dx + ((dy + dx * 0.27) * 5.).powi(2)).sqrt();
            if d < 0.177 {
                col = mix(
                    a,
                    b,
                    0.38 - dx * 3. - dy * 2. + 0.08 * (dy * 95. + dx * 16.).sin(),
                )
            }
            if (0.25..0.32).contains(&ring) && (d > 0.177 || dy + dx * 0.27 > 0.) {
                col = mix(col, c, 0.53 + 0.28 * (ring * 530.).sin())
            }
            if d > 0.2 && u.wrapping_mul(921371) ^ v.wrapping_mul(77129) < 1200000 {
                col = c
            }
        } else if i == 3 {
            col = mix(b, a, y * 1.12);
            let ray = ((x - 0.65) / (y + 0.5) * 38.).sin();
            col = mix(col, c, (1. - y).powi(4) * (0.4 + 0.2 * ray));
        } else if d < 0.112 && (i != 5 || y < 0.34 || (y * 70.).fract() > 0.33) {
            col = mix(c, [255; 3], 0.44)
        }
        if !matches!(i, 4 | 6 | 9) {
            for l in 0..4 {
                let z = l as f32;
                let q = x * 9. + z * 3.;
                let edge = if i == 5 {
                    let k = (x * (37. - z * 5.)).floor() + z * 15.;
                    0.54 + z * 0.108 + 0.14 * (k * 83.).sin()
                } else if i == 3 {
                    0.72 + z * 0.073 + 0.057 * (q + y * 3.).sin()
                } else {
                    0.555
                        + z * 0.113
                        + 0.094 * q.sin()
                        + 0.036 * (q * 2.7).sin()
                        + 0.012 * (q * 8.).cos()
                        + if i == 7 { 0.03 * (q * 27.).sin() } else { 0. }
                };
                if y > edge {
                    col = mix(a, b, 0.49 - z * 0.145 - (y - edge) * 0.56);
                    if i == 5
                        && (x * 200.).fract() < 0.3
                        && (y * 92.).fract() < 0.27
                        && (q * 31. + (y * 92.).floor()).sin() > 0.26
                    {
                        col = c
                    }
                    if i == 0 && y - edge < 0.025 + 0.016 * (q * 24.).sin() {
                        col = mix(col, c, 0.46)
                    }
                    if i == 7 {
                        col = mix(col, b, 0.007 / (y - edge + 0.007))
                    }
                }
            }
        }
        image::Rgb(col)
    })
}
pub fn fx(p: &Painter, r: Rect, i: usize, t: f32) {
    if i == 6 {
        return;
    }
    let c = color(THEMES[i].4);
    let s = (r.height() / 440.).clamp(0.44, 1.4);
    for j in 1..=if i == 9 { 12 } else { 78 } {
        let n = j as f32;
        let a = (n * 31.73).sin().abs();
        let k = t * (0.035 + a * 0.072) + n * 0.618;
        let x = (n * 0.38197 + 0.023 * (t + n).sin()).fract();
        let y = if matches!(i, 3 | 7) {
            1. - k.fract()
        } else {
            k.fract()
        };
        let pt = r.min + vec2(x * r.width(), y * r.height());
        let radius = (1.5 + 2.7 * a) * s;
        match i {
            1 | 2 => {
                let v = Vec2::angled(t + n) * radius;
                let u = v.rot90() * 0.54;
                let col = if j % 3 == 0 { color(THEMES[i].3) } else { c };
                p.add(Shape::convex_polygon(
                    vec![pt - v * 1.8, pt + u, pt + v * 1.8, pt - u],
                    col,
                    Stroke::NONE,
                ));
            }
            3 => {
                p.circle_stroke(pt, radius * 1.8, Stroke::new(1_f32, c.gamma_multiply(0.55)));
                p.circle_filled(pt - Vec2::splat(radius * 0.67), radius * 0.4, c);
            }
            4 | 5 | 9 => {
                let v = match i {
                    4 => vec2(-36., 17.),
                    5 => vec2(-3., 29.),
                    _ => vec2(70., -39.),
                } * s;
                let col = if i == 9 {
                    {
                        let [r, g, b] = hue(n / 12. + t * 0.1);
                        Color32::from_rgb(r, g, b)
                    }
                } else {
                    c
                };
                let q = r.min
                    + vec2(
                        (n * 0.38197 + if i == 4 { -k * 0.85 } else { 0. }).rem_euclid(1.)
                            * r.width(),
                        (k * 2.).fract() * r.height(),
                    );
                for m in 0..8 {
                    let f = m as f32 / 8.;
                    p.line_segment(
                        [q - v * f, q - v * (f + 0.125)],
                        Stroke::new(s * 1.6, col.gamma_multiply((1. - f) * 0.75)),
                    );
                }
            }
            _ => {
                let f = 0.65 + 0.34 * (t * 2. + n).sin();
                p.circle_filled(pt, radius * 2.6, c.gamma_multiply(f * 0.12));
                p.circle_filled(pt, radius * 0.75, c.gamma_multiply(f));
            }
        }
    }
}
#[test]
fn theme_assets() {
    let catalog: Value = serde_json::from_str(include_str!("../catalog.json")).unwrap();
    for (i, theme) in THEMES.iter().enumerate() {
        assert!(catalog["cursors"]
            .as_array()
            .unwrap()
            .iter()
            .any(|v| v["id"] == theme.5));
        let img = render(i, 320, 180);
        assert_ne!(img.get_pixel(0, 0), img.get_pixel(160, 90));
    }
}
