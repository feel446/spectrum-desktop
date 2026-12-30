use super::*;
use image::{Rgba, RgbaImage};
use std::f32::consts::TAU;
pub const N: usize = 60;
pub const LABELS: [&str; 10] = [
    "Снегопад",
    "Лепестки",
    "Листопад",
    "Волны и пузырьки",
    "Звёздная орбита",
    "Неоновый сканер",
    "Блик на металле",
    "Искры",
    "Светлячки",
    "Радужный контур",
];
pub fn phase(time: f32, index: usize) -> usize {
    ((time * 20.) as usize + index * 7) % N
}
fn frame(theme: usize, f: usize) -> RgbaImage {
    let u = f as f32 / N as f32;
    let a = u * TAU;
    let mut points = vec![];
    for j in 0..7 {
        let i = j as f32;
        let z = (u + i * 0.38197).fract();
        let k = (i * 0.618 + 0.07).fract();
        let wave = (a + i * 4.).sin();
        let (x, y) = match theme {
            4 => (
                0.5 + 0.41 * (a + i * 0.14).cos(),
                0.5 + 0.38 * (a + i * 0.14).sin(),
            ),
            8 => (
                0.5 + 0.38 * (a + i * 2.7).sin(),
                0.5 + 0.38 * (a * 2. + i * 1.9).cos(),
            ),
            3 | 7 => (k + 0.055 * wave, 1. - z),
            _ => (k + 0.09 * wave, z),
        };
        points.push((x, y, wave, z));
    }
    RgbaImage::from_fn(64, 64, |col, row| {
        let (x, y) = ((col as f32 + 0.5) / 64., (row as f32 + 0.5) / 64.);
        let (dx, dy) = (x - 0.5, y - 0.5);
        let edge = 0.20 - (dx.abs() - 0.28).max(0.).hypot((dy.abs() - 0.28).max(0.));
        if edge <= 0. {
            return Rgba([0; 4]);
        }
        let band = |d: f32, w: f32| (1. - d.abs() / w).max(0.).powi(2);
        let shine = band(x + 0.55 * y - (2.1 * u - 0.28), 0.21);
        let rim = band(edge - 0.038, 0.07);
        let mut rgb = [220, 248, 255];
        let mut alpha = shine * 0.24;
        match theme {
            5 => {
                let line = y - 1.28 * u + 0.14;
                rgb = if line > 0. {
                    [20, 255, 255]
                } else {
                    [255, 33, 226]
                };
                alpha = 0.66 * band(line, 0.085) + 0.4 * rim * (a + x * 4.).sin().abs();
            }
            6 => {
                alpha = shine * 0.31 + rim * (0.09 + 0.07 * (a + x * 4.).sin());
                rgb = [255; 3];
            }
            9 => {
                let h = a + dy.atan2(dx);
                rgb = [h, h - TAU / 3., h + TAU / 3.].map(|v| (127. + 127. * v.cos()) as u8);
                alpha = 0.88 * rim + 0.25 * shine;
            }
            _ => {
                if theme == 3 {
                    alpha = 0.42 * band(y - 0.79 - 0.065 * (TAU * x + a).sin(), 0.075);
                    rgb = [100, 246, 255];
                }
                if theme == 7 {
                    alpha = 0.5 * rim * (0.6 + 0.4 * (x * 13. + a * 2.).sin()) * y;
                    rgb = [255, 106, 12];
                }
                for (j, &(cx, cy, w, z)) in points.iter().enumerate() {
                    let (h, v) = (x - cx, y - cy);
                    let d = h.hypot(v);
                    if d > 0.14 {
                        continue;
                    }
                    let fade = (z * std::f32::consts::PI).sin();
                    let (color, power) = match theme {
                        0 => (
                            [245, 253, 255],
                            (band(d, 0.045)
                                + 0.52 * band(h, 0.016) * band(v, 0.08)
                                + 0.52 * band(v, 0.016) * band(h, 0.08))
                                * fade,
                        ),
                        1 | 2 => {
                            let q = h + w * v;
                            let s = v - w * h;
                            let r = (q * 0.72).hypot(s * 1.6);
                            (
                                if theme == 1 {
                                    [255, 172, 212]
                                } else {
                                    [255, 143, 32]
                                },
                                (1. - (r - 0.026).max(0.) * 60.).max(0.) * fade * 0.9,
                            )
                        }
                        3 => ([150, 255, 255], band(d - 0.035, 0.018) * fade * 0.88),
                        4 => (
                            [249, 220, 255],
                            (band(d, 0.105)
                                + band(h, 0.015) * band(v, 0.12)
                                + band(v, 0.015) * band(h, 0.12))
                                * (1. - j as f32 / 7.),
                        ),
                        7 => (
                            [255, 188, 42],
                            band((h * 1.4).hypot(v * 0.65), 0.052) * fade * 1.6,
                        ),
                        _ => (
                            [219, 255, 95],
                            (band(d, 0.13) + band(d, 0.04)) * (0.5 + 0.5 * w),
                        ),
                    };
                    if power > alpha {
                        alpha = power;
                        rgb = color;
                    }
                }
            }
        }
        Rgba([
            rgb[0],
            rgb[1],
            rgb[2],
            (255. * alpha.min(0.96) * (edge * 64.).min(1.)) as u8,
        ])
    })
}
pub fn frames(theme: usize) -> Vec<RgbaImage> {
    (0..N).map(|i| frame(theme, i)).collect()
}
#[derive(Default)]
pub struct Motion(Option<(usize, TextureHandle)>);
impl Motion {
    pub fn draw(&mut self, p: &Painter, r: Rect, theme: usize, idx: usize) {
        if self.0.as_ref().is_none_or(|(t, _)| *t != theme) {
            let mut atlas = RgbaImage::new(640, 384);
            for (i, im) in frames(theme).iter().enumerate() {
                image::imageops::overlay(
                    &mut atlas,
                    im,
                    (i % 10 * 64) as i64,
                    (i / 10 * 64) as i64,
                );
            }
            self.0 = Some((
                theme,
                p.ctx().load_texture(
                    "icon-motion",
                    ColorImage::from_rgba_unmultiplied([640, 384], atlas.as_raw()),
                    TextureOptions::LINEAR,
                ),
            ));
        }
        let uv = Rect::from_min_size(
            pos2((idx % 10) as f32 / 10., (idx / 10) as f32 / 6.),
            vec2(0.1, 1. / 6.),
        );
        p.image(self.0.as_ref().unwrap().1.id(), r, uv, Color32::WHITE);
        p.ctx().request_repaint_after(Duration::from_millis(45));
    }
}
#[test]
#[ignore]
fn showcase() {
    let mut out: Vec<_> = (0..N)
        .map(|_| RgbaImage::from_pixel(576, 720, Rgba([15, 17, 30, 255])))
        .collect();
    for t in 0..10 {
        let fx = frames(t);
        assert!(fx.windows(2).all(|p| p[0] != p[1]), "theme {t}");
        for i in 0..8 {
            let im = image::imageops::resize(
                &app_icons::hd(t, i as u32),
                64,
                64,
                image::imageops::FilterType::Lanczos3,
            );
            for (k, dest) in out.iter_mut().enumerate() {
                let (x, y) = ((i * 72 + 4) as i64, (t * 72 + 4) as i64);
                image::imageops::overlay(dest, &im, x, y);
                image::imageops::overlay(dest, &fx[(k + i * 7) % N], x, y);
            }
        }
    }
    for (i, img) in out.iter().enumerate() {
        img.save(format!("target/icons-fx-{i:02}.png")).unwrap();
    }
}
