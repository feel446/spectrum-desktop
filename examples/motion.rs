use image::{Rgba, RgbaImage};
use std::{f32::consts::TAU, fs, path::Path};
const ROLES:&str="Arrow Hand IBeam AppStarting Wait Help Crosshair NWPen No SizeNS SizeWE SizeNWSE SizeNESW SizeAll UpArrow Pin Person";
const N: usize = 24;
fn chunk(dst: &mut Vec<u8>, tag: &[u8; 4], d: &[u8]) {
    dst.extend(tag);
    dst.extend((d.len() as u32).to_le_bytes());
    dst.extend(d);
    if d.len() % 2 == 1 {
        dst.push(0)
    }
}
fn light(t: usize, x: f32, y: f32, u: f32) -> ([f32; 3], f32) {
    let a = TAU * u;
    let band = |s: f32, w: f32| {
        let v = ((s - u + 0.5).rem_euclid(1.) - 0.5) / w;
        (-v * v).exp()
    };
    let spark = |cx: f32, cy: f32| {
        let dx = (x - cx).abs();
        let dy = (y - cy).abs();
        (-35. * (dx + dy) - 650. * dx * dy).exp()
    };
    let white = [255.; 3];
    match t {
        0 => (
            [186., 249., 255.],
            0.42 * band(0.7 * y + 0.26 * x, 0.07)
                + spark(0.2, 0.26) * (1. + a.cos())
                + spark(0.43, 0.52) * (1. - a.cos()),
        ),
        1 => (
            [255., 188., 228.],
            0.5 * band(y + 0.14 * (x * 6. + a).sin(), 0.105)
                + 0.2 * (1. + a.sin()) * spark(0.4, 0.38),
        ),
        2 => (
            [255., 196., 47.],
            0.58 * band(0.58 * x - 0.42 * y + 0.05 * (a + y * 7.).sin(), 0.1),
        ),
        3 => (
            [81., 248., 255.],
            0.49 * band(-y + 0.06 * (x * 9. + a).sin(), 0.064)
                + 0.28 * band(-y + 0.37 + 0.08 * (x * 7. - a).sin(), 0.045),
        ),
        4 => (
            [233., 184., 255.],
            0.32 * band(0.55 * x + 0.4 * y, 0.12)
                + spark(0.3 + 0.17 * a.cos(), 0.49 + 0.16 * a.sin()) * 1.65
                + spark(0.19, 0.25) * (1. + a.cos()),
        ),
        5 => (
            if (y - u).rem_euclid(1.) < 0.5 {
                [0., 255., 255.]
            } else {
                [255., 30., 207.]
            },
            0.7 * band(y, 0.045) + 0.65 * band(y + 0.5, 0.045),
        ),
        6 => (white, 0.25 * band(x * 0.68 + y * 0.22, 0.089)),
        7 => (
            [255., 136. + 75. * (x * 12. + a).sin(), 14.],
            0.68 * band(-y + 0.11 * (x * 14. + a).sin(), 0.14)
                + 0.25 * band(-y + 0.45 + 0.08 * (x * 22. - a).cos(), 0.09),
        ),
        8 => (
            [190., 255., 72.],
            0.45 * band(x * 0.42 - y * 0.63, 0.08)
                + spark(0.38 + 0.17 * a.sin(), 0.47 + 0.23 * (2. * a).cos()) * 1.5,
        ),
        _ => {
            let h = a - 4. * x - 3. * y;
            (
                [h, h - TAU / 3., h + TAU / 3.].map(|z| 128. + 127. * z.cos()),
                0.65,
            )
        }
    }
}
fn main() {
    let dir = Path::new("cursor-motion");
    fs::create_dir_all(dir).unwrap();
    let mut frames: Vec<_> = (0..N)
        .map(|_| RgbaImage::from_pixel(1088, 640, Rgba([18, 21, 35, 255])))
        .collect();
    for t in 0..10 {
        let name = format!("spectrum-{t}");
        let dest = dir.join(&name);
        fs::create_dir_all(&dest).unwrap();
        let mut sheet = RgbaImage::new(1088, 64 * N as u32);
        for (r, role) in ROLES.split_whitespace().enumerate() {
            let original = fs::read(format!("cursor-art/{name}/{role}.cur")).unwrap();
            let mut ani = b"ACON".to_vec();
            let mut icons = b"fram".to_vec();
            let header: Vec<u8> = [36u32, N as u32, N as u32, 0, 0, 0, 0, 5, 1]
                .into_iter()
                .flat_map(u32::to_le_bytes)
                .collect();
            chunk(&mut ani, b"anih", &header);
            let mut unique = std::collections::HashSet::new();
            for (f, preview) in frames.iter_mut().enumerate() {
                let u = f as f32 / N as f32;
                let mut cur = original.clone();
                for j in 0..5 {
                    let k = 6 + j * 16;
                    let n = cur[k] as usize;
                    let offset =
                        u32::from_le_bytes(cur[k + 12..k + 16].try_into().unwrap()) as usize + 40;
                    for row in 0..n {
                        for col in 0..n {
                            let pos = offset + ((n - 1 - row) * n + col) * 4;
                            let px = &mut cur[pos..pos + 4];
                            if px[3] == 0 {
                                continue;
                            }
                            let (x, y) =
                                ((col as f32 + 0.5) / n as f32, (row as f32 + 0.5) / n as f32);
                            let (mut tint, mut strength) = light(t, x, y, u);
                            if r == 4 || (r == 3 && x > 0.52 && y < 0.53) {
                                let (cx, cy) = if r == 4 { (0.5, 0.5) } else { (0.727, 0.258) };
                                let d = ((y - cy).atan2(x - cx) / TAU - u * 2.).rem_euclid(1.);
                                strength += 0.85 * d.powi(5);
                                if d > 0.88 {
                                    tint = [255.; 3];
                                }
                            }
                            let peak = *px[..3].iter().max().unwrap() as f32;
                            let v = strength.min(1.) * (peak / 80.).min(1.);
                            for c in 0..3 {
                                px[c] = ((1. - v) * px[c] as f32 + v * tint[2 - c]).round() as u8;
                            }
                            if n == 64 {
                                let xx = (r * 64 + col) as u32;
                                let p = Rgba([px[2], px[1], px[0], px[3]]);
                                sheet.put_pixel(xx, (f * 64 + row) as u32, p);
                                image::Pixel::blend(
                                    preview.get_pixel_mut(xx, (t * 64 + row) as u32),
                                    &p,
                                );
                            }
                        }
                    }
                }
                assert_eq!(cur[..86], original[..86]);
                unique.insert(cur[86..4280].to_vec());
                chunk(&mut icons, b"icon", &cur);
            }
            assert!(unique.len() >= 12, "{t} {role} {}", unique.len());
            chunk(&mut ani, b"LIST", &icons);
            let mut riff = Vec::new();
            chunk(&mut riff, b"RIFF", &ani);
            fs::write(dest.join(format!("{role}.ani")), riff).unwrap();
        }
        sheet.save(dest.join("motion.png")).unwrap();
        println!("{t}");
    }
    for (i, frame) in frames.iter().enumerate() {
        frame.save(format!("target/motion-{i:02}.png")).unwrap();
    }
}
