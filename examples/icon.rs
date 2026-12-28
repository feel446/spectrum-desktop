use image::{DynamicImage, ImageFormat, Rgba, RgbaImage};
use std::io::Cursor;
pub fn main() {
    let img = RgbaImage::from_fn(1024, 1024, |x, y| {
        let x = x as f32 / 1024. - 0.5;
        let y = y as f32 / 1024. - 0.5;
        if (x.abs() - 0.25).max(0.).hypot((y.abs() - 0.25).max(0.)) > 0.235 {
            return Rgba([0, 0, 0, 0]);
        }
        let mut out = [18, 18, 40, 255];
        let colors = [
            [63, 226, 255],
            [86, 143, 255],
            [155, 95, 255],
            [246, 96, 211],
            [255, 172, 105],
        ];
        for j in 0..5 {
            let u = x - (j as f32 - 2.) * 0.136 + y * 0.22;
            let h = [0.067, 0.161, 0.257, 0.156, 0.075][j];
            let v = y - y.clamp(-h, h);
            let d = u.hypot(v);
            for k in 0..3 {
                out[k] = if d < 0.056 {
                    colors[j][k]
                } else {
                    (out[k] as f32 + colors[j][k] as f32 * 0.16 * (-d * d * 86.).exp()) as u8
                };
            }
        }
        Rgba(out)
    });
    let mut data = vec![0, 0, 1, 0, 7, 0];
    let mut payload = vec![];
    for n in [16u32, 24, 32, 48, 64, 128, 256] {
        let small = DynamicImage::ImageRgba8(image::imageops::resize(
            &img,
            n,
            n,
            image::imageops::FilterType::Lanczos3,
        ));
        let mut buf = Cursor::new(Vec::new());
        small.write_to(&mut buf, ImageFormat::Png).unwrap();
        let png = buf.into_inner();
        if n == 256 {
            std::fs::write("spectrum.png", &png).unwrap();
        }
        data.extend([n as u8, n as u8, 0, 0, 1, 0, 32, 0]);
        data.extend((png.len() as u32).to_le_bytes());
        data.extend((118 + payload.len() as u32).to_le_bytes());
        payload.extend(png);
    }
    data.extend(payload);
    std::fs::write("spectrum.ico", data).unwrap();
}
