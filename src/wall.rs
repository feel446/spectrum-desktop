use super::*;
use std::f32::consts::TAU;
pub const NAMES: [&str; 10] = [
    "Северное сияние",
    "Лунная сакура",
    "Янтарные долины",
    "Солнечные глубины",
    "Планета с кольцами",
    "Ночной мегаполис",
    "Шёлковые волны",
    "Лавовые потоки",
    "Лесной туман",
    "Спектральные ленты",
];
fn blend(a: u32, b: u32, k: f32) -> u32 {
    let f = (k.clamp(0., 1.) * 256.) as u32;
    let ch = |mask| (((a & mask) * (256 - f) + (b & mask) * f) >> 8) & mask;
    ch(0xff00ff) | ch(0xff00)
}
fn noise(k: f32) -> f32 {
    (k.sin() * 1973.17).fract().abs()
}
const ART: [&[u8]; 10] = [
    include_bytes!("../landscapes/0.png"),
    include_bytes!("../landscapes/1.png"),
    include_bytes!("../landscapes/2.png"),
    include_bytes!("../landscapes/3.png"),
    include_bytes!("../landscapes/4.png"),
    include_bytes!("../landscapes/5.png"),
    include_bytes!("../landscapes/6.png"),
    include_bytes!("../landscapes/7.png"),
    include_bytes!("../landscapes/8.png"),
    include_bytes!("../landscapes/9.png"),
];
pub fn still(i: usize, w: u32, h: u32) -> image::RgbImage {
    image::load_from_memory(ART[i])
        .unwrap()
        .resize_to_fill(w, h, image::imageops::FilterType::Lanczos3)
        .into_rgb8()
}
thread_local! {static CACHE:std::cell::RefCell<std::collections::HashMap<(usize,usize,usize),Vec<u32>>>=Default::default();}
pub fn paint(out: &mut [u32], w: usize, i: usize, time: f32) {
    let h = out.len() / w;
    CACHE.with(|cache| {
        let mut c = cache.borrow_mut();
        if c.len() > 10 {
            c.clear();
        }
        let im = c.entry((w, h, i)).or_insert_with(|| {
            still(i, w as u32, h as u32)
                .pixels()
                .map(|p| u32::from_be_bytes([0, p[0], p[1], p[2]]))
                .collect()
        });
        out.copy_from_slice(im);
    });
    let phase = time * TAU / 24.;
    let wave: Vec<_> = (0..w)
        .map(|j| {
            let x = j as f32 / w as f32;
            match i {
                0 => {
                    0.5 + 0.29 * (x * 25. - phase * 4.).sin() + 0.21 * (x * 77. + phase * 7.).sin()
                }
                6 => {
                    let k = (x * 1.6 - phase * 2. / TAU).rem_euclid(1.) - 0.5;
                    1. / (1. + k * k * 110.)
                }
                _ => 0.5 + 0.5 * (x * 13. - phase * 4.).cos(),
            }
        })
        .collect();
    let water = [0.58, 0.69, 0.67, 1., 0.76, 0.76, 1., 1., 0.68, 0.80][i];
    let mut rays = [0.; 2048];
    for (j, v) in rays.iter_mut().enumerate() {
        *v = (j as f32 * TAU / 2048.).sin();
    }
    let sin = |a: f32| rays[((a * 325.9493) as i32 & 2047) as usize];
    for (v, row) in out.chunks_exact_mut(w).enumerate() {
        let y = v as f32 / h as f32;
        let rip = sin(y * 310. - phase * 13.) * 0.55 + sin(y * 610. + phase * 19.) * 0.45;
        let ray = 54. / (y + 0.6);
        let shift = sin(y * 5. + phase * 3.) * 0.9;
        let fall = sin(y * 78. - phase * 34.);
        for (j, p) in row.iter_mut().enumerate() {
            let x = j as f32 / w as f32;
            let r = (*p >> 16) as f32;
            let g = ((*p >> 8) & 255) as f32;
            let b = (*p & 255) as f32;
            let lum = r.max(g).max(b);
            let s = wave[j];
            let mut amount = match i {
                0 => (g - r).max(0.) * 0.003 * (s - 0.45),
                1 | 2 => 0.075 * (s - 0.5) * r / 190.,
                3 => {
                    0.22 * (sin((x - 0.78) * ray + shift)
                        + 0.4 * sin((x - 0.78) * ray * 2.7 - shift))
                        * (1. - y)
                        * b
                        / 200.
                }
                4 => 0.13 * (s - 0.5) * (b - g).max(0.) / 85.,
                5 => 0.16 * (s - 0.45) * (r - b).abs() / 150.,
                6 => 0.53 * (s - 0.22) * lum / 180.,
                7 => {
                    0.38 * (r - b).max(0.) / 220.
                        * (0.55 * sin(x * 22. + y * 49. - phase * 15.)
                            + 0.45 * sin(y * 25. + phase * 8.))
                }
                8 if x > 0.67 && x < 0.92 && y < 0.64 && y > 0.13 => {
                    0.17 * (fall + sin(y * 132. + x * 83. - phase * 41.)) * b / 220.
                }
                8 => 0.08 * (s - 0.5),
                9 => 0.45 * (s - 0.45) * lum / 195.,
                _ => 0.,
            };
            if y > water && x < if i == 0 || i == 2 || i == 8 { 0.79 } else { 1. } {
                amount += 0.19 * rip * (s + 0.1) * lum / 195.;
            }
            if amount.abs() > 0.008 {
                let amp = 1. + amount;
                *p = ((r * amp).min(255.) as u32) << 16
                    | ((g * amp).min(255.) as u32) << 8
                    | (b * amp).min(255.) as u32;
            }
        }
    }
    let mut spot = |x: f32, y: f32, rx: f32, ry: f32, c: u32, alpha: f32| {
        let (x, y, rx, ry) = (
            x * w as f32,
            y * h as f32,
            (rx * h as f32).max(1.),
            (ry * h as f32).max(1.),
        );
        for b in (y - ry).max(0.) as usize..=((y + ry) as usize).min(h - 1) {
            for a in (x - rx).max(0.) as usize..=((x + rx) as usize).min(w - 1) {
                let d = ((a as f32 - x) / rx).powi(2) + ((b as f32 - y) / ry).powi(2);
                if d < 1. {
                    let p = &mut out[b * w + a];
                    *p = blend(*p, c, alpha * (1. - d));
                }
            }
        }
    };
    for n in 0..[145, 54, 46, 74, 182, 285, 0, 148, 72, 0][i] {
        let k = n as f32 + 1.;
        let a = noise(k * 21.3);
        let b = noise(k * 38.1);
        let depth = noise(k * 17.73);
        let travel = (b + phase / TAU * (1. + (depth * 3.).floor())).fract();
        let drift = 0.029 * (phase * 3. + k).sin();
        let x = (a + drift).rem_euclid(1.);
        let pulse = 0.5 + 0.5 * (phase * 4. + k).sin();
        let rad = 0.0015 + depth * 0.004;
        match i {
            0 => spot(x, travel, rad, rad, 0xe9fbff, 0.38 + depth * 0.5),
            1 | 2 => {
                let x = (a + drift - 0.32 * travel).rem_euclid(1.);
                let col = if i == 1 {
                    0xffb7db
                } else if n % 2 == 0 {
                    0xffb443
                } else {
                    0xe75519
                };
                let angle = k + phase * 6.;
                for j in -2..=2 {
                    let u = j as f32 * rad * 0.46;
                    spot(
                        x + u * angle.cos(),
                        travel + u * angle.sin(),
                        rad * 1.18,
                        rad * 0.78,
                        col,
                        0.65,
                    );
                }
            }
            3 => {
                spot(x, 1. - travel, rad, rad, 0x82eaff, 0.42);
                spot(
                    x,
                    1. - travel - rad * 0.4,
                    rad * 0.45,
                    rad * 0.45,
                    0xffffff,
                    0.78,
                );
            }
            4 if b < 0.62 => {
                spot(a, b, rad * 0.66, rad * 0.66, 0xffffff, pulse);
                if n % 9 == 0 {
                    spot(a, b, rad * 2., 0.001, 0xdecaff, pulse.powi(4));
                    spot(a, b, 0.001, rad * 2., 0xdecaff, pulse.powi(4));
                }
            }
            5 => {
                let y = (b + phase / TAU * (18. + (depth * 15.).floor())).fract();
                spot(a - y * 0.034, y, 0.0012, rad * 4., 0x9fe5ff, 0.33);
            }
            7 => {
                let y = 1. - travel;
                let x = 0.77 + (a - 0.5) * (0.37 + travel) + drift;
                spot(x, y, rad * 0.66, rad * 1.4, 0xff9637, (1. - travel) * 0.95);
            }
            8 => {
                let y = 0.34 + b * 0.55 + 0.038 * (phase * 2. + k).cos();
                spot(x, y, rad * 3., rad * 3., 0xbfff3b, pulse * 0.29);
                spot(x, y, rad, rad, 0xffff94, pulse);
            }
            _ => {}
        }
    }
    if i == 4 {
        let u = (time / 8.).fract() * 4.;
        if u < 1. {
            for j in 0..70 {
                let v = u - j as f32 * 0.002;
                spot(
                    0.58 - v * 0.64,
                    0.06 + v * 0.37,
                    0.003,
                    0.002,
                    0xecdfff,
                    (1. - j as f32 / 70.) * (u * 3.14).sin(),
                );
            }
        }
    }
}
use std::ptr::{null, null_mut};
use windows_sys::Win32::{Foundation::*, Graphics::Gdi::*, UI::WindowsAndMessaging::*};
pub fn index(v: &Value) -> usize {
    v["wall_scene"]
        .as_u64()
        .filter(|n| *n < 10)
        .map(|n| n as usize)
        .unwrap_or_else(|| themes::index(v))
}
unsafe fn host() -> HWND {
    let root = GetShellWindow();
    if root.is_null() {
        return null_mut();
    }
    let w = system::wide("WorkerW");
    let view = FindWindowExW(
        root,
        null_mut(),
        system::wide("SHELLDLL_DefView").as_ptr(),
        null(),
    );
    if view.is_null() {
        return null_mut();
    }
    FindWindowExW(root, view, w.as_ptr(), null())
}
const STATE: &str = "wall-playback.json";
fn lock_file() -> std::io::Result<fs::File> {
    fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(prefs().join("wall-player.lock"))
}
pub fn sync(config: &Value, paused: bool) -> Result<(), String> {
    let enabled = !paused && config["live_wall"] == true && config["slideshow"] != true;
    let desired = enabled.then(|| index(config));
    save(STATE, &json!(desired))?;
    if enabled {
        let lock = lock_file().map_err(|e| e.to_string())?;
        match lock.try_lock() {
            Ok(()) => {
                drop(lock);
                Command::new(std::env::current_exe().map_err(|e| e.to_string())?)
                    .arg("--wallpaper")
                    .spawn()
                    .map_err(|e| e.to_string())?;
            }
            Err(std::fs::TryLockError::WouldBlock) => (),
            Err(std::fs::TryLockError::Error(e)) => return Err(e.to_string()),
        }
    }
    Ok(())
}
fn scene() -> Option<usize> {
    load(STATE)
        .as_u64()
        .filter(|v| *v < ART.len() as u64)
        .map(|v| v as usize)
}
pub fn run_background() -> std::io::Result<()> {
    loop {
        let lock = lock_file()?;
        match lock.try_lock() {
            Ok(()) => (),
            Err(std::fs::TryLockError::WouldBlock) => return Ok(()),
            Err(std::fs::TryLockError::Error(e)) => return Err(e),
        }
        play();
        drop(lock);
        // A quick off/on can arrive while the old window is closing.
        if scene().is_none() {
            return Ok(());
        }
    }
}
fn play() {
    unsafe {
        let mut i;
        let mut check = Instant::now();
        let mut cfg = load("settings.json");
        type Track = (Option<video::Video>, Option<(String, usize, usize, u64)>);
        let mut tracks = std::collections::HashMap::<String, Track>::new();
        let mut screens = Vec::<displays::Screen>::new();
        let mut refresh = Instant::now();
        let (mut sx, mut sy) = (0.5_f32, 0.5_f32);
        let mut photos = std::collections::HashMap::new();
        let mut pixels = vec![];
        let mut info: BITMAPINFO = std::mem::zeroed();
        let head = &mut info.bmiHeader;
        head.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
        head.biPlanes = 1;
        head.biBitCount = 32;
        let start = Instant::now();
        loop {
            let Some(current) = scene() else { return };
            i = current;
            let parent = host();
            if parent.is_null() {
                std::thread::sleep(Duration::from_secs(2));
                continue;
            }
            let hwnd = CreateWindowExW(
                WS_EX_NOACTIVATE | WS_EX_TRANSPARENT,
                system::wide("STATIC").as_ptr(),
                system::wide("Spectrum Live Wallpaper").as_ptr(),
                WS_CHILD | WS_VISIBLE,
                0,
                0,
                1,
                1,
                parent,
                null_mut(),
                null_mut(),
                null(),
            );
            if hwnd.is_null() {
                std::thread::sleep(Duration::from_secs(2));
                continue;
            }
            let mut last = (0, 0);
            while IsWindow(hwnd) != 0 && GetParent(hwnd) == parent {
                if check.elapsed() >= Duration::from_millis(300) {
                    check = Instant::now();
                    let Some(current) = scene() else {
                        DestroyWindow(hwnd);
                        return;
                    };
                    let next = load("settings.json");
                    if cfg["photo"] != next["photo"] || next["photo_on"] != true || photos.len() > 8
                    {
                        photos.clear();
                    }
                    cfg = next;
                    if current != i {
                        i = current;
                        last = (0, 0);
                    }
                }
                let mut msg: MSG = std::mem::zeroed();
                while PeekMessageW(&mut msg, null_mut(), 0, 0, PM_REMOVE) != 0 {
                    TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
                let mut rect: RECT = std::mem::zeroed();
                if GetClientRect(parent, &mut rect) == 0 {
                    break;
                }
                let (w, h) = (rect.right, rect.bottom);
                if w <= 0 || h <= 0 {
                    break;
                }
                let changed = last != (w, h);
                if changed {
                    SetWindowPos(hwnd, HWND_TOP, 0, 0, w, h, SWP_NOACTIVATE | SWP_SHOWWINDOW);
                    last = (w, h);
                }
                let visible = system::visibility();
                if changed || visible.0 || visible.1 {
                    if changed || screens.is_empty() || refresh.elapsed().as_secs() >= 3 {
                        screens = displays::targets(w, h);
                        refresh = Instant::now();
                        tracks.retain(|k, _| screens.iter().any(|d| d.key == *k));
                    }
                    for screen in &screens {
                        let (w, h) = (screen.w, screen.h);
                        let (clip, failed) = tracks.entry(screen.key.clone()).or_default();
                        let custom = &cfg["monitors"][&screen.key];
                        let choice = custom["choice"].as_u64().unwrap_or(0);
                        let i = if (1..=10).contains(&choice) {
                            choice as usize - 1
                        } else {
                            i
                        };
                        let width = w.min(1672) as usize;
                        let height = ((width * h as usize / w as usize).clamp(1, 1440)) as usize;
                        pixels.resize(width * height, 0u32);
                        let path = if choice == 11 {
                            txt(&custom["file"])
                        } else {
                            txt(&cfg["video_path"])
                        };
                        let speed = cfg["video_speed"].as_u64().unwrap_or(100);
                        let mut rendered = false;
                        if (choice == 11 || choice == 0 && cfg["video_on"] == true)
                            && !path.is_empty()
                        {
                            let key = (path.to_owned(), width, height, speed);
                            if clip.as_ref().map(|v| &v.key) != Some(&key)
                                && failed.as_ref() != Some(&key)
                            {
                                *clip = video::Video::start(path, width, height, speed);
                            }
                            if let Some(v) = clip.as_mut() {
                                rendered = v.frame(&mut pixels);
                            }
                            if !rendered {
                                *clip = None;
                                *failed = Some(key);
                            }
                        } else {
                            *clip = None;
                            *failed = None;
                        }
                        if !rendered && choice == 0 && cfg["photo_on"] == true {
                            let photo = txt(&cfg["photo"]);
                            if !photo.is_empty() {
                                let key = (photo.to_string(), width, height);
                                let img = photos.entry(key).or_insert_with(|| {
                                    let img = image::open(photo)
                                        .ok()?
                                        .resize_to_fill(
                                            width as u32,
                                            height as u32,
                                            image::imageops::FilterType::Lanczos3,
                                        )
                                        .into_rgb8();
                                    Some(
                                        img.pixels()
                                            .map(|p| u32::from_be_bytes([0, p[0], p[1], p[2]]))
                                            .collect::<Vec<_>>(),
                                    )
                                });
                                if let Some(data) = img {
                                    pixels.copy_from_slice(data);
                                    rendered = true;
                                }
                            }
                        }
                        let elapsed = start.elapsed().as_secs_f32();
                        if !rendered {
                            paint(&mut pixels, width, i, elapsed);
                        }
                        video::filter(
                            &mut pixels,
                            width,
                            cfg["wall_filter"].as_u64().unwrap_or(0),
                            elapsed,
                        );
                        info.bmiHeader.biWidth = width as i32;
                        info.bmiHeader.biHeight = -(height as i32);
                        let dc = GetDC(hwnd);
                        if !dc.is_null() {
                            SetStretchBltMode(dc, COLORONCOLOR);
                            let zoom =
                                cfg["parallax"].as_f64().unwrap_or(0.).clamp(0., 10.) as f32 / 100.;
                            let damp = cfg["smoothing"].as_f64().unwrap_or(80.).clamp(0., 97.)
                                as f32
                                / 100.;
                            let (mx, my) = system::pointer();
                            sx = sx * damp + (1. - damp) * (mx as f32 / w as f32).clamp(0., 1.);
                            sy = sy * damp + (1. - damp) * (my as f32 / h as f32).clamp(0., 1.);
                            let dw = (w as f32 * zoom) as i32;
                            let dh = (h as f32 * zoom) as i32;
                            let saved = SaveDC(dc);
                            IntersectClipRect(dc, screen.x, screen.y, screen.x + w, screen.y + h);
                            StretchDIBits(
                                dc,
                                screen.x - ((dw as f32 * sx) as i32),
                                screen.y - ((dh as f32 * sy) as i32),
                                w + dw,
                                h + dh,
                                0,
                                0,
                                width as i32,
                                height as i32,
                                pixels.as_ptr().cast(),
                                &info,
                                DIB_RGB_COLORS,
                                SRCCOPY,
                            );
                            RestoreDC(dc, saved);
                            ReleaseDC(hwnd, dc);
                        }
                    }
                }
                std::thread::sleep(Duration::from_millis(
                    if visible.0 && tracks.values().any(|t| t.0.is_some()) {
                        50
                    } else if visible.0 {
                        44
                    } else if visible.1 {
                        90
                    } else {
                        330
                    },
                ));
            }
            DestroyWindow(hwnd);
            std::thread::sleep(Duration::from_millis(500));
        }
    }
}
#[test]
#[ignore]
fn showcase_walls() {
    let mut buf = vec![0u32; 320 * 180];
    let mut prev = vec![0u32; 320 * 180];
    for k in 0..120 {
        let mut sheet = image::RgbImage::new(640, 900);
        for i in 0..10 {
            paint(&mut buf, 320, i, k as f32 * 0.2);
            if k == 0 {
                paint(&mut prev, 320, i, 1.);
                assert_ne!(buf, prev);
            }
            for (j, c) in buf.iter().enumerate() {
                sheet.put_pixel(
                    (j % 320 + i % 2 * 320) as u32,
                    (j / 320 + i / 2 * 180) as u32,
                    image::Rgb([(c >> 16) as u8, (c >> 8) as u8, *c as u8]),
                );
            }
        }
        sheet.save(format!("target/wall-{k:02}.png")).unwrap();
    }
}
