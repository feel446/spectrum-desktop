use super::*;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    RegisterHotKey, UnregisterHotKey, MOD_ALT, MOD_CONTROL, MOD_NOREPEAT,
};
static HOT: AtomicBool = AtomicBool::new(false);
use std::{
    ptr::{null, null_mut},
    sync::atomic::{AtomicBool, AtomicU32, Ordering},
};
use windows_sys::Win32::{
    Foundation::*,
    System::LibraryLoader::GetModuleHandleW,
    UI::{Shell::*, WindowsAndMessaging::*},
};
const TITLE: &str = "Spectrum Tray Host";
const NOTICE: u32 = WM_APP + 43;
static CREATED: AtomicU32 = AtomicU32::new(0);
static BUSY: AtomicBool = AtomicBool::new(false);
pub const EFFECTS: [&str; 15] = [
    "snow",
    "fox",
    "tree",
    "snowman",
    "icicles",
    "garland",
    "perimeter",
    "cursor_trail",
    "fireworks",
    "stars",
    "lanterns",
    "rain",
    "countdown",
    "taskbar",
    "taskbar_garland",
];

pub fn ensure() -> Result<(), String> {
    if system::window("", TITLE).is_null() {
        Command::new(std::env::current_exe().map_err(|e| e.to_string())?)
            .arg("--tray")
            .spawn()
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}
pub fn toggle(s: &mut Value, id: u32) {
    let mut list = s["effects"].as_array().cloned().unwrap_or_default();
    if id == 2 {
        if list.is_empty() {
            list = s["tray_saved"]
                .as_array()
                .filter(|v| !v.is_empty())
                .cloned()
                .unwrap_or_else(|| vec![json!("stars")]);
        } else {
            s["tray_saved"] = json!(list);
            list.clear();
        }
    } else {
        let key = if id == 200 {
            format!("theme-{}", themes::index(s))
        } else if (201..216).contains(&id) {
            EFFECTS[(id - 201) as usize].to_string()
        } else {
            return;
        };
        if list.iter().any(|e| e == &key) {
            list.retain(|e| e != &key)
        } else {
            if key.starts_with("taskbar") {
                list.retain(|e| !txt(e).starts_with("taskbar"))
            }
            if key.starts_with("theme-") {
                list.retain(|e| !txt(e).starts_with("theme-"))
            }
            list.push(json!(key));
        }
    }
    s["effects"] = json!(list);
}
unsafe fn notify(h: HWND, action: u32) -> bool {
    let mut d: NOTIFYICONDATAW = std::mem::zeroed();
    d.cbSize = std::mem::size_of_val(&d) as u32;
    d.hWnd = h;
    d.uID = 1;
    d.uFlags = NIF_ICON | NIF_TIP | NIF_MESSAGE;
    d.uCallbackMessage = NOTICE;
    d.hIcon = LoadIconW(GetModuleHandleW(null()), 1usize as _);
    let name = system::wide("Спектр · Темы и эффекты");
    d.szTip[..name.len()].copy_from_slice(&name);
    Shell_NotifyIconW(action, &d) != 0
}
unsafe fn add(m: HMENU, id: usize, label: &str, checked: bool) {
    AppendMenuW(
        m,
        if checked { MF_CHECKED } else { MF_STRING },
        id,
        system::wide(label).as_ptr(),
    );
}
unsafe fn menu(s: &Value) -> HMENU {
    let m = CreatePopupMenu();
    if BUSY.load(Ordering::Acquire) {
        AppendMenuW(
            m,
            MF_GRAYED,
            0,
            system::wide("Применяем настройки…").as_ptr(),
        );
        return m;
    }
    let t = CreatePopupMenu();
    let fx = CreatePopupMenu();
    let i = themes::index(s);
    for (n, item) in themes::THEMES.iter().enumerate() {
        add(t, 100 + n, item.0, s["theme"] == n)
    }
    let catalog: Value = serde_json::from_str(include_str!("../catalog.json")).unwrap();
    let list = s["effects"].as_array().cloned().unwrap_or_default();
    if i != 6 {
        add(
            fx,
            200,
            themes::THEMES[i].1,
            list.contains(&json!(format!("theme-{i}"))),
        );
        AppendMenuW(fx, MF_SEPARATOR, 0, null());
    }
    for (n, key) in EFFECTS.iter().enumerate() {
        if n == 13 {
            AppendMenuW(fx, MF_SEPARATOR, 0, null());
        }
        add(
            fx,
            201 + n,
            txt(&catalog["EFFECT_MESSAGES"][*key][0]),
            list.contains(&json!(key)),
        );
    }
    AppendMenuW(
        m,
        MF_POPUP,
        t as usize,
        system::wide(&format!("Темы  ·  {}", themes::THEMES[i].0)).as_ptr(),
    );
    let walls = CreatePopupMenu();
    let still = CreatePopupMenu();
    let pointers = CreatePopupMenu();
    let fixed = CreatePopupMenu();
    let extra = CreatePopupMenu();
    let icons = CreatePopupMenu();
    let live = s["live_wall"] == true && s["slideshow"] != true;
    for (n, item) in themes::THEMES.iter().enumerate() {
        let label = format!("{} · {}", item.0, wall::NAMES[n]);
        add(walls, 300 + n, &label, live && wall::index(s) == n);
        add(
            still,
            320 + n,
            &label,
            !live && s["slideshow"] != true && s["tray_still"] == n,
        );
        let selected = s["pointer_id"] == item.5;
        add(
            pointers,
            400 + n,
            item.0,
            selected && s["pointer_motion"] != false,
        );
        add(
            fixed,
            420 + n,
            item.0,
            selected && s["pointer_motion"] == false,
        );
        add(icons, 500 + n, item.0, app_icons::icon_theme(s) == n);
    }
    AppendMenuW(still, MF_SEPARATOR, 0, null());
    for (n, item) in catalog["WALLPAPERS"].as_array().unwrap().iter().enumerate() {
        add(
            still,
            600 + n,
            txt(&item["title"]),
            !live && s["slideshow"] != true && s["tray_still"] == item["file"],
        );
    }
    for (n, item) in catalog["cursors"].as_array().unwrap().iter().enumerate() {
        if !txt(&item["id"]).starts_with("spectrum-") {
            add(
                extra,
                700 + n,
                txt(&item["title"]),
                s["pointer_id"] == item["id"],
            );
        }
    }
    AppendMenuW(walls, MF_SEPARATOR, 0, null());
    AppendMenuW(pointers, MF_SEPARATOR, 0, null());
    for (parent, child, title) in [
        (walls, still, "Статичные обои"),
        (pointers, fixed, "Без анимации"),
        (pointers, extra, "Другие наборы"),
        (m, walls, "Обои"),
        (m, pointers, "Курсоры"),
        (m, icons, "Значки"),
    ] {
        AppendMenuW(
            parent,
            MF_POPUP,
            child as usize,
            system::wide(title).as_ptr(),
        );
    }
    add(pointers, 450, "Стандартные курсоры Windows", false);
    AppendMenuW(m, MF_SEPARATOR, 0, null());
    AppendMenuW(
        m,
        MF_POPUP,
        fx as usize,
        system::wide(&format!("Эффекты  ·  {}", list.len())).as_ptr(),
    );
    add(
        m,
        2,
        if !list.is_empty() {
            "Выключить все эффекты"
        } else if s["tray_saved"].as_array().is_some_and(|a| !a.is_empty()) {
            "Вернуть эффекты"
        } else {
            "Включить падающие звёзды"
        },
        false,
    );
    AppendMenuW(m, MF_SEPARATOR, 0, null());
    let alpha = CreatePopupMenu();
    let (level, rgb, mode) = transparency::current();
    for n in 0..=10 {
        let label = match n {
            0 => "0% · Сплошной фон".into(),
            10 => "100% · Без оттенка".into(),
            _ => format!("{}%", n * 10),
        };
        add(alpha, 800 + n, &label, level == Some(n as u32 * 10));
    }
    let label = match level {
        Some(p) => format!("Прозрачность панели задач  ·  {p}%"),
        None => "Прозрачность панели задач".into(),
    };
    AppendMenuW(m, MF_POPUP, alpha as usize, system::wide(&label).as_ptr());
    let colors = CreatePopupMenu();
    for (n, (label, c)) in transparency::COLORS.iter().enumerate() {
        add(colors, 820 + n, label, rgb == Some(*c));
    }
    AppendMenuW(colors, MF_SEPARATOR, 0, null());
    add(colors, 839, "Свой цвет…", false);
    if let Some([bg, accent]) = transparency::palette() {
        AppendMenuW(colors, MF_SEPARATOR, 0, null());
        add(
            colors,
            832,
            &format!("Фон темы · #{bg:06X}"),
            rgb == Some(bg),
        );
        add(
            colors,
            833,
            &format!("Акцент темы · #{accent:06X}"),
            rgb == Some(accent),
        );
    }
    let color_label = rgb
        .map(|c| format!("Цвет панели задач  ·  #{c:06X}"))
        .unwrap_or_else(|| "Цвет панели задач".into());
    AppendMenuW(
        m,
        MF_POPUP,
        colors as usize,
        system::wide(&color_label).as_ptr(),
    );
    let modes = CreatePopupMenu();
    for (n, (label, _, _)) in transparency::MODES.iter().enumerate() {
        add(modes, 840 + n, label, mode == Some(n));
    }
    let blur_label = mode
        .map(|n| format!("Размытие панели  ·  {}", transparency::MODES[n].0))
        .unwrap_or_else(|| "Размытие панели".into());
    AppendMenuW(
        m,
        MF_POPUP,
        modes as usize,
        system::wide(&blur_label).as_ptr(),
    );
    AppendMenuW(m, MF_SEPARATOR, 0, null());
    let wm = CreatePopupMenu();
    for (i, (key, label)) in widgets::ITEMS.iter().enumerate() {
        add(wm, 900 + i, label, s["widgets"][*key] == true);
    }
    AppendMenuW(wm, MF_SEPARATOR, 0, null());
    add(wm, 910, "Расположить слева", s["widget_left"] == true);
    AppendMenuW(
        m,
        MF_POPUP,
        wm as usize,
        system::wide("Виджеты рабочего стола").as_ptr(),
    );
    let audio = CreatePopupMenu();
    for (n, name) in ["Предыдущий", "Пуск / пауза", "Следующий"]
        .iter()
        .enumerate()
    {
        add(audio, 920 + n, name, false);
    }
    AppendMenuW(
        m,
        MF_POPUP,
        audio as usize,
        system::wide("Управление плеером").as_ptr(),
    );
    add(m, 911, "Динамический остров", s["island"] == true);
    add(
        m,
        4,
        if HOT.load(Ordering::Relaxed) {
            "Панель приложений    Ctrl+Alt+Space"
        } else {
            "Панель приложений"
        },
        false,
    );
    add(m, 1, "Открыть Спектр", false);
    add(m, 3, "Убрать значок из трея", false);
    m
}
unsafe fn select(h: HWND) {
    let s = load("settings.json");
    let m = menu(&s);
    let mut p: POINT = std::mem::zeroed();
    GetCursorPos(&mut p);
    SetForegroundWindow(h);
    let id = TrackPopupMenu(m, TPM_RETURNCMD | TPM_RIGHTBUTTON, p.x, p.y, 0, h, null()) as u32;
    DestroyMenu(m);
    PostMessageW(h, WM_NULL, 0, 0);
    match id {
        0 => (),
        1 => {
            if let Ok(exe) = std::env::current_exe() {
                let _ = Command::new(exe).spawn();
            }
        }
        4 => {
            let _ = launch::start();
        }
        3 => {
            DestroyWindow(h);
        }
        _ => {
            if !BUSY.swap(true, Ordering::AcqRel) {
                std::thread::spawn(move || {
                    let result = std::panic::catch_unwind(|| {
                        if (920..=922).contains(&id) {
                            media::action(id)
                        } else if (800..=845).contains(&id) {
                            transparency::dispatch(id)
                        } else {
                            studio::tray_action(id)
                        }
                    });
                    BUSY.store(false, Ordering::Release);
                    if let Err(e) =
                        result.unwrap_or_else(|_| Err("Не удалось применить настройки".into()))
                    {
                        MessageBoxW(
                            null_mut(),
                            system::wide(&e).as_ptr(),
                            system::wide("Спектр").as_ptr(),
                            MB_ICONWARNING,
                        );
                    }
                });
            }
        }
    }
}
unsafe extern "system" fn proc(h: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    if msg == CREATED.load(Ordering::Relaxed) && msg != 0 {
        if !notify(h, NIM_ADD) {
            SetTimer(h, 1, 2000, None);
        }
        return 0;
    }
    match msg {
        WM_HOTKEY if w == 22 => {
            let _ = launch::start();
            0
        }
        WM_TIMER => {
            if notify(h, NIM_ADD) {
                KillTimer(h, 1);
            }
            0
        }
        NOTICE => {
            if matches!(l as u32, WM_LBUTTONUP | WM_RBUTTONUP | WM_CONTEXTMENU) {
                select(h)
            }
            0
        }
        WM_DESTROY => {
            UnregisterHotKey(h, 22);
            notify(h, NIM_DELETE);
            PostQuitMessage(0);
            0
        }
        _ => DefWindowProcW(h, msg, w, l),
    }
}
pub fn run() -> Result<(), String> {
    fs::create_dir_all(prefs()).map_err(|e| e.to_string())?;
    let lock = fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(prefs().join("tray.lock"))
        .map_err(|e| e.to_string())?;
    if lock.try_lock().is_err() {
        return Ok(());
    }
    unsafe {
        let name = system::wide(TITLE);
        let mut class: WNDCLASSW = std::mem::zeroed();
        class.hInstance = GetModuleHandleW(null());
        class.lpszClassName = name.as_ptr();
        class.lpfnWndProc = Some(proc);
        CREATED.store(
            RegisterWindowMessageW(system::wide("TaskbarCreated").as_ptr()),
            Ordering::Relaxed,
        );
        if RegisterClassW(&class) == 0 {
            return Err(std::io::Error::last_os_error().to_string());
        }
        let h = CreateWindowExW(
            WS_EX_TOOLWINDOW,
            name.as_ptr(),
            name.as_ptr(),
            WS_POPUP,
            0,
            0,
            0,
            0,
            null_mut(),
            null_mut(),
            class.hInstance,
            null(),
        );
        if h.is_null() {
            return Err(std::io::Error::last_os_error().to_string());
        }
        if !notify(h, NIM_ADD) {
            SetTimer(h, 1, 2000, None);
        }
        HOT.store(
            RegisterHotKey(h, 22, MOD_CONTROL | MOD_ALT | MOD_NOREPEAT, 32) != 0,
            Ordering::Relaxed,
        );
        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
    Ok(())
}
#[test]
fn tray_menu() {
    let mut v = json!({"theme":4,"effects":["theme-4","snow","taskbar"]});
    let original = v["effects"].clone();
    toggle(&mut v, 2);
    assert_eq!(v["effects"], json!([]));
    toggle(&mut v, 2);
    assert_eq!(v["effects"], original);
    toggle(&mut v, 215);
    assert_eq!(v["effects"], json!(["theme-4", "snow", "taskbar_garland"]));
    toggle(&mut v, 201);
    assert_eq!(v["effects"], json!(["theme-4", "taskbar_garland"]));
    unsafe {
        let m = menu(&v);
        assert_eq!(GetMenuItemCount(GetSubMenu(m, 0)), 10);
        assert_eq!(GetMenuItemCount(GetSubMenu(m, 5)), 18);
        assert_eq!(GetMenuItemID(GetSubMenu(m, 9), 13), 839);
        assert_eq!(GetMenuItemID(GetSubMenu(m, 10), 5), 845);
        let alpha = GetSubMenu(m, 8);
        assert_eq!(GetMenuItemCount(alpha), 11);
        assert_eq!(GetMenuItemID(alpha, 10), 810);
        for (pos, first) in [(1, 300), (2, 400), (3, 500)] {
            let sub = GetSubMenu(m, pos);
            for n in 0..10 {
                assert_eq!(GetMenuItemID(sub, n), first + n as u32);
            }
        }
        DestroyMenu(m);
    }
}
