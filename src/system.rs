use super::*;
use std::ptr::{null, null_mut};
use windows_sys::Win32::{
    Foundation::*,
    System::{SystemInformation::GetTickCount, Threading::*},
    UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
};
use winreg::{enums::*, RegKey, RegValue};
pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}
pub fn window(class: &str, title: &str) -> HWND {
    let class = wide(class);
    unsafe {
        FindWindowW(
            if class.len() == 1 {
                null()
            } else {
                class.as_ptr()
            },
            wide(title).as_ptr(),
        )
    }
}
pub fn screen() -> (i32, i32, i32) {
    unsafe {
        let mut rect: RECT = std::mem::zeroed();
        SystemParametersInfoW(SPI_GETWORKAREA, 0, (&mut rect as *mut RECT).cast(), 0);
        (GetSystemMetrics(0), GetSystemMetrics(1), rect.bottom)
    }
}
pub fn idle() -> u32 {
    unsafe {
        let mut info = LASTINPUTINFO {
            cbSize: std::mem::size_of::<LASTINPUTINFO>() as u32,
            dwTime: 0,
        };
        if GetLastInputInfo(&mut info) == 0 {
            return 0;
        }
        GetTickCount().wrapping_sub(info.dwTime) / 1000
    }
}
pub fn visibility() -> (bool, bool) {
    unsafe {
        let hwnd = GetForegroundWindow();
        let mut buf = [0; 128];
        let n = GetClassNameW(hwnd, buf.as_mut_ptr(), 128);
        let class = String::from_utf16_lossy(&buf[..n as usize]);
        if matches!(class.as_str(), "Progman" | "WorkerW") || hwnd.is_null() {
            return (true, true);
        }
        let mut r: RECT = std::mem::zeroed();
        GetWindowRect(hwnd, &mut r);
        (
            false,
            r.left > 0
                || r.top > 0
                || r.right < GetSystemMetrics(0)
                || r.bottom < GetSystemMetrics(1),
        )
    }
}
pub fn pointer() -> (i32, i32) {
    unsafe {
        let mut p: POINT = std::mem::zeroed();
        GetCursorPos(&mut p);
        (p.x, p.y)
    }
}
pub fn alive(id: u32) -> bool {
    unsafe {
        let p = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, id);
        if p.is_null() {
            return false;
        }
        let mut status = 0;
        GetExitCodeProcess(p, &mut status);
        CloseHandle(p);
        status == 259
    }
}
pub fn key(path: &str) -> std::io::Result<RegKey> {
    RegKey::predef(HKEY_CURRENT_USER).open_subkey_with_flags(path, KEY_READ | KEY_WRITE)
}
pub const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
pub const ADV: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced";
pub const PERSONAL: &str = r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize";
pub fn startup(on: bool) -> std::io::Result<()> {
    let reg = key(RUN)?;
    if on {
        reg.set_value(
            "SpectrumDesktop",
            &format!("\"{}\" --autostart", std::env::current_exe()?.display()),
        )
    } else {
        reg.delete_value("SpectrumDesktop")
    }
}
fn broadcast() {
    unsafe {
        SendMessageTimeoutW(
            HWND_BROADCAST,
            WM_SETTINGCHANGE,
            0,
            wide("ImmersiveColorSet").as_ptr() as isize,
            SMTO_ABORTIFHUNG,
            100,
            null_mut(),
        );
    }
}
pub fn setting(path: &str, name: &str, on: bool) -> std::io::Result<()> {
    key(path)?.set_value(name, &(on as u32))?;
    broadcast();
    Ok(())
}
pub fn accent(p: &Value) -> std::io::Result<()> {
    let standard = p[0] == "standard";
    let rgb = p[2]
        .as_array()
        .map(|a| {
            [
                a[0].as_u64().unwrap() as u8,
                a[1].as_u64().unwrap() as u8,
                a[2].as_u64().unwrap() as u8,
            ]
        })
        .unwrap_or([12, 109, 49]);
    let [r, g, b] = rgb;
    let color = u32::from_le_bytes([r, g, b, 255]);
    let glass = u32::from_le_bytes([b, g, r, 196]);
    let mut palette = vec![];
    for (scale, bias) in [
        (0.4f32, 153.),
        (0.6, 102.),
        (0.8, 51.),
        (1.25, 0.),
        (1., 0.),
        (0.75, 0.),
        (0.5, 0.),
    ] {
        for v in rgb {
            palette.push((v as f32 * scale + bias).round_ties_even() as u8)
        }
        palette.push(0)
    }
    palette.extend([136, 136, 136, 0]);
    if standard {
        palette = hex("93c9a80063b28100389d5e0010893e000c6d3100095225000636180088888800")
    }
    let dwm = key(r"Software\Microsoft\Windows\DWM")?;
    let explorer = key(r"Software\Microsoft\Windows\CurrentVersion\Explorer\Accent")?;
    dwm.set_value("AccentColor", &color)?;
    dwm.set_value("ColorizationColor", &glass)?;
    dwm.set_value("ColorizationAfterglow", &glass)?;
    explorer.set_value("AccentColorMenu", &color)?;
    explorer.set_value(
        "StartColorMenu",
        &if standard {
            0xff255209
        } else {
            u32::from_le_bytes([palette[20], palette[21], palette[22], 255])
        },
    )?;
    explorer.set_raw_value(
        "AccentPalette",
        &RegValue {
            bytes: palette,
            vtype: REG_BINARY,
        },
    )?;
    setting(PERSONAL, "ColorPrevalence", !standard)
}
pub fn wallpaper(file: &Path) -> std::io::Result<()> {
    let path = wide(&file.to_string_lossy());
    if unsafe { SystemParametersInfoW(SPI_SETDESKWALLPAPER, 0, path.as_ptr() as *mut _, 3) } == 0 {
        return Err(std::io::Error::last_os_error());
    }
    Ok(())
}
pub fn icons(layout: &str) -> Result<(), String> {
    unsafe {
        let child =
            |parent, name: &str| FindWindowExW(parent, null_mut(), wide(name).as_ptr(), null());
        let mut host = FindWindowW(wide("Progman").as_ptr(), null());
        let mut view = child(host, "SHELLDLL_DefView");
        host = null_mut();
        while view.is_null() {
            host = FindWindowExW(null_mut(), host, wide("WorkerW").as_ptr(), null());
            if host.is_null() {
                return Err("Рабочий стол недоступен".into());
            }
            view = child(host, "SHELLDLL_DefView")
        }
        let list = child(view, "SysListView32");
        if GetWindowLongW(list, GWL_STYLE) & 256 != 0 {
            return Err("Отключи автоматическое упорядочивание значков".into());
        }
        let n = SendMessageW(list, 0x1004, 0, 0) as i32;
        if n < 1 {
            return Err("Нет видимых значков".into());
        }
        let spacing = SendMessageW(list, 0x1033, 0, 0) as i32;
        let dx = (spacing & 65535).max(85);
        let dy = (spacing >> 16).max(105);
        let (w, _, h) = screen();
        let cols = if layout == "center" {
            ((n as f32 * 1.6).sqrt().ceil() as i32).min(w / dx)
        } else {
            w / dx
        }
        .max(1);
        let rows = ((h - 16) / dy).max(1);
        if n > rows * cols {
            return Err("Недостаточно места для раскладки".into());
        }
        for i in 0..n {
            let col = i % cols;
            let row = i / cols;
            let (x, y) = if layout == "left" {
                (15 + i / rows * dx, 10 + i % rows * dy)
            } else {
                (
                    (w - (n - row * cols).min(cols) * dx) / 2 + col * dx,
                    row * dy
                        + if layout == "center" {
                            (h - ((n + cols - 1) / cols) * dy) / 2
                        } else {
                            12
                        },
                )
            };
            if SendMessageW(list, 0x100f, i as usize, (x | (y << 16)) as isize) == 0 {
                return Err("Проводник отклонил позицию".into());
            }
        }
        Ok(())
    }
}
