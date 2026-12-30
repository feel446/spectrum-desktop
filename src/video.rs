use super::*;
use std::{io::Read, os::windows::process::CommandExt, process::Stdio};
pub struct Video {
    child: Child,
    buf: Vec<u8>,
    pub key: (String, usize, usize, u64),
}
impl Drop for Video {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
impl Video {
    pub fn start(path: &str, w: usize, h: usize, speed: u64) -> Option<Self> {
        let file = Path::new(path);
        if !file.is_absolute()
            || !file.is_file()
            || !matches!(
                file.extension()?.to_str()?.to_lowercase().as_str(),
                "mp4" | "webm" | "mkv" | "mov" | "avi"
            )
        {
            return None;
        }
        let exe = PathBuf::from(std::env::var_os("LOCALAPPDATA")?)
            .join("Microsoft/WinGet/Links/ffmpeg.exe");
        let mut cmd = Command::new(if exe.is_file() {
            exe
        } else {
            PathBuf::from("ffmpeg.exe")
        });
        let filter=format!("setpts=PTS*100/{},fps=20,scale={w}:{h}:force_original_aspect_ratio=increase,crop={w}:{h}",speed.clamp(25,200));
        let child = cmd
            .creation_flags(0x08000000)
            .args([
                "-nostdin",
                "-loglevel",
                "error",
                "-protocol_whitelist",
                "file",
                "-format_whitelist",
                "mov,matroska,avi",
                "-stream_loop",
                "-1",
                "-i",
                path,
                "-an",
                "-sn",
                "-vf",
                &filter,
                "-pix_fmt",
                "bgra",
                "-f",
                "rawvideo",
                "pipe:1",
            ])
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .stdout(Stdio::piped())
            .spawn()
            .ok()?;
        Some(Self {
            child,
            buf: vec![0; 4 * w * h],
            key: (path.into(), w, h, speed),
        })
    }
    pub fn frame(&mut self, out: &mut [u32]) -> bool {
        if self
            .child
            .stdout
            .as_mut()
            .unwrap()
            .read_exact(&mut self.buf)
            .is_err()
        {
            return false;
        }
        for (p, v) in out.iter_mut().zip(self.buf.chunks_exact(4)) {
            *p = u32::from_le_bytes(v.try_into().unwrap());
        }
        true
    }
}
pub fn filter(pixels: &mut [u32], w: usize, style: u64, time: f32) {
    if style == 0 {
        return;
    }
    for (y, row) in pixels.chunks_exact_mut(w).enumerate() {
        if style == 5 && ((time * 6.) as usize * 71 + y / 9) % 47 < 3 {
            row.rotate_left((w / 38).min(w - 1));
        }
        if style == 3 {
            let d = (2. + 2. * (time * 4. + y as f32 * 0.017).sin()) as usize;
            row.rotate_right(d.min(w - 1));
        }
        for px in row {
            let r = (*px >> 16) & 255;
            let g = (*px >> 8) & 255;
            let b = *px & 255;
            let k = (r * 77 + g * 150 + b * 29) >> 8;
            *px = match style {
                1 => k * 0x010101,
                2 => ((k * 12 / 10).min(255) << 16) | (k << 8) | (k * 7 / 10),
                3 if y % 3 == 0 => ((*px & 0xfefefe) >> 1) + ((*px & 0xfcfcfc) >> 2),
                4 => ((r * 3 / 4) << 16) | (g << 8) | (b * 12 / 10).min(255),
                6 => {
                    ((r * 11 / 10).min(255) << 16)
                        | ((g * 9 / 10) << 8)
                        | (b * 9 / 10 + 19).min(255)
                }
                _ => *px,
            }
        }
    }
}
#[test]
fn monochrome() {
    let mut v = [0xff0000];
    filter(&mut v, 1, 1, 0.);
    assert_eq!(v[0], 0x4c4c4c);
}
#[test]
fn decode_local_example() {
    let path = Path::new("../Spectrum-Landscapes.mp4");
    if !path.is_file() {
        return;
    }
    let path = path.canonicalize().unwrap();
    let file = path.to_str().unwrap().trim_start_matches(r"\\?\");
    let mut clip = Video::start(file, 160, 90, 100).unwrap();
    let mut pixels = vec![0; 160 * 90];
    assert!(clip.frame(&mut pixels));
    let before = pixels.clone();
    for _ in 0..5 {
        assert!(clip.frame(&mut pixels));
    }
    assert_ne!(before, pixels);
}
