use super::*;
use windows_sys::Win32::{Foundation::*, Graphics::Gdi::*};
#[derive(Clone, Debug)]
pub struct Screen {
    pub key: String,
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}
unsafe extern "system" fn collect(mon: HMONITOR, _: HDC, _: *mut RECT, arg: LPARAM) -> BOOL {
    let mut info: MONITORINFOEXW = std::mem::zeroed();
    info.monitorInfo.cbSize = std::mem::size_of_val(&info) as u32;
    if GetMonitorInfoW(mon, &mut info.monitorInfo) != 0 {
        let r = info.monitorInfo.rcMonitor;
        let key = String::from_utf16_lossy(&info.szDevice)
            .trim_end_matches('\0')
            .to_string();
        (*(arg as *mut Vec<Screen>)).push(Screen {
            key,
            x: r.left,
            y: r.top,
            w: r.right - r.left,
            h: r.bottom - r.top,
        });
    }
    1
}
pub fn list() -> Vec<Screen> {
    let mut screens: Vec<Screen> = vec![];
    unsafe {
        EnumDisplayMonitors(
            std::ptr::null_mut(),
            std::ptr::null(),
            Some(collect),
            &mut screens as *mut _ as isize,
        );
    }
    screens.sort_by_key(|s| (s.x, s.y));
    screens
}
pub fn targets(w: i32, h: i32) -> Vec<Screen> {
    let mut screens = list();
    let x = screens.iter().map(|v| v.x).min().unwrap_or(0);
    let y = screens.iter().map(|v| v.y).min().unwrap_or(0);
    for s in &mut screens {
        s.x -= x;
        s.y -= y;
    }
    if screens.is_empty()
        || screens
            .iter()
            .any(|s| s.x + s.w > w || s.y + s.h > h || s.w <= 0 || s.h <= 0)
    {
        return vec![Screen {
            key: String::new(),
            x: 0,
            y: 0,
            w,
            h,
        }];
    }
    screens
}
pub fn ui(ui: &mut Ui, s: &mut Value) {
    ui.collapsing("Отдельные обои по мониторам",|ui|{
 for screen in list(){
 let key=&screen.key;
 ui.label(format!("{}  ·  {} × {}",key.trim_start_matches(r"\\.\"),screen.w,screen.h));
 let mut choice=s["monitors"][key]["choice"].as_u64().unwrap_or(0).min(11)as usize;
 let label=|n:usize|match n{0=>"Общие обои",11=>"Своё видео",_=>wall::NAMES[n-1]};
 ComboBox::from_id_salt(key).selected_text(label(choice)).show_ui(ui,|ui|{
 for n in 0..=11{ui.selectable_value(&mut choice,n,label(n));}
 });
 if choice==11{
 if ui.button(format!("Видео для {}",key.trim_start_matches(r"\\.\"))).clicked(){
 let _com=icon_editor::init();
 if let Ok(Some(path))=unsafe{icon_editor::pick_kind(2)}{s["monitors"][key]["file"]=json!(path);}
 }
 ui.small(txt(&s["monitors"][key]["file"]));
 }
 s["monitors"][key]["choice"]=json!(choice);
 }
 ui.small("Работает при включённых живых обоях. Выбери «Общие обои», чтобы вернуться к общей теме.");
 });
}
#[test]
#[ignore]
fn detect() {
    let monitors = list();
    assert!(!monitors.is_empty());
    println!("{monitors:?}");
}
