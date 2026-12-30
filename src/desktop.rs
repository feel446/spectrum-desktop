use super::*;
use windows::{
    core::{Interface, VARIANT},
    Win32::{
        Foundation::{POINT, SIZE},
        Graphics::Gdi::*,
        System::Com::*,
        UI::Shell::{self as sh, Common::ITEMIDLIST},
    },
};
const FILE: &str = "desktop-previous.json";
struct Apartment(bool);
impl Drop for Apartment {
    fn drop(&mut self) {
        if self.0 {
            unsafe { CoUninitialize() }
        }
    }
}
struct Id(*mut ITEMIDLIST);
impl Drop for Id {
    fn drop(&mut self) {
        unsafe { CoTaskMemFree(Some(self.0.cast())) }
    }
}
struct Item {
    id: Id,
    key: String,
    name: String,
    point: POINT,
}
struct Desktop {
    view: sh::IFolderView2,
    items: Vec<Item>,
    grid: Grid,
    _apt: Apartment,
}
#[derive(Clone, Copy, Default, PartialEq)]
struct Grid {
    w: i32,
    h: i32,
    dx: i32,
    dy: i32,
    size: i32,
}
pub const MODES: [(&str, &str); 9] = [
    ("top", "Сверху"),
    ("center", "По центру"),
    ("left", "Слева"),
    ("right", "Справа"),
    ("bottom", "Снизу"),
    ("sides", "По бокам"),
    ("frame", "Рамка"),
    ("diamond", "Ромб"),
    ("chess", "Шахматы"),
];
fn place(points: &mut [POINT], index: usize, to: POINT) {
    if let Some(other) = points.iter().position(|p| *p == to) {
        points.swap(index, other)
    } else {
        points[index] = to
    }
}
impl Grid {
    fn cell(self, x: i32, y: i32) -> POINT {
        POINT {
            x: x * self.dx + (self.dx - self.size) / 2,
            y: y * self.dy + 6,
        }
    }
    fn positions(self, n: usize, mode: &str) -> Result<Vec<POINT>, String> {
        let (w, h) = (self.w / self.dx, self.h / self.dy);
        if w < 1 || h < 1 || n > (w * h) as usize {
            return Err("Для всех значков не хватает места".into());
        }
        let mut cells = Vec::new();
        for y in 0..h {
            for x in 0..w {
                cells.push((x, y));
            }
        }
        let cols = ((n as f32 * 1.6).sqrt().ceil() as i32)
            .clamp((n as i32 + h - 1) / h, w)
            .max(1);
        let rows = (n as i32 + cols - 1) / cols;
        cells.sort_by_key(|&(x, y)| {
            let a = x.min(w - 1 - x);
            let b = y.min(h - 1 - y);
            let cx = (2 * x - w + 1).abs();
            let cy = (2 * y - h + 1).abs();
            match mode {
                "left" => (x, y, 0),
                "right" => (w - x, y, 0),
                "sides" => (a, y, x),
                "frame" => (a.min(b), y, x),
                "diamond" => (cx + cy, y, x),
                "chess" => ((x + y) % 2, y, x),
                "center" => (
                    (x < (w - cols) / 2
                        || x >= (w - cols) / 2 + cols
                        || y < (h - rows) / 2
                        || y >= (h - rows) / 2 + rows) as i32,
                    y,
                    cx,
                ),
                "bottom" => (h - y, cx, x),
                _ => (y, cx, x),
            }
        });
        cells.truncate(n);
        if !matches!(mode, "left" | "right" | "sides") {
            cells.sort_by_key(|&(x, y)| (y, x))
        }
        Ok(cells.into_iter().map(|(x, y)| self.cell(x, y)).collect())
    }
    fn nearest(self, points: &[POINT]) -> Result<Vec<POINT>, String> {
        let mut free = self.positions(((self.w / self.dx) * (self.h / self.dy)) as usize, "top")?;
        let mut out = vec![];
        for pt in points {
            let Some((i, _)) = free.iter().enumerate().min_by_key(|(_, p)| {
                (p.x - pt.x) as i64 * (p.x - pt.x) as i64
                    + (p.y - pt.y) as i64 * (p.y - pt.y) as i64
            }) else {
                return Err("На сетке недостаточно места".into());
            };
            out.push(free.swap_remove(i));
        }
        Ok(out)
    }
}
unsafe fn label(item: &sh::IShellItem, kind: sh::SIGDN) -> windows::core::Result<String> {
    let p = item.GetDisplayName(kind)?;
    let s = p.to_string();
    CoTaskMemFree(Some(p.0.cast()));
    Ok(s?)
}
pub unsafe fn picture(item: &sh::IShellItem) -> Option<ColorImage> {
    let factory = item.cast::<sh::IShellItemImageFactory>().ok()?;
    let bmp = factory
        .GetImage(SIZE { cx: 48, cy: 48 }, sh::SIIGBF_ICONONLY)
        .ok()?;
    take_bitmap(bmp)
}
pub unsafe fn take_bitmap(bmp: HBITMAP) -> Option<ColorImage> {
    let mut b = BITMAP::default();
    GetObjectW(
        bmp,
        std::mem::size_of::<BITMAP>() as i32,
        Some((&mut b as *mut BITMAP).cast()),
    );
    let (w, h) = (b.bmWidth, b.bmHeight);
    let mut result = None;
    if w > 0 && h > 0 && w <= 512 && h <= 512 {
        let mut info = BITMAPINFO::default();
        info.bmiHeader = BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: w,
            biHeight: -h,
            biPlanes: 1,
            biBitCount: 32,
            ..Default::default()
        };
        let mut data = vec![0u8; (w * h * 4) as usize];
        let dc = CreateCompatibleDC(None);
        if GetDIBits(
            dc,
            bmp,
            0,
            h as u32,
            Some(data.as_mut_ptr().cast()),
            &mut info,
            DIB_RGB_COLORS,
        ) > 0
        {
            for px in data.chunks_exact_mut(4) {
                px.swap(0, 2)
            }
            result = Some(ColorImage::from_rgba_premultiplied(
                [w as usize, h as usize],
                &data,
            ));
        }
        let _ = DeleteDC(dc);
    }
    let _ = DeleteObject(bmp);
    result
}
impl Desktop {
    unsafe fn open() -> windows::core::Result<Self> {
        let apt = Apartment(CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok());
        let shell: sh::IShellWindows = CoCreateInstance(&sh::ShellWindows, None, CLSCTX_ALL)?;
        let dispatch = shell.FindWindowSW(
            &VARIANT::from(0i32),
            &VARIANT::default(),
            sh::SWC_DESKTOP,
            &mut 0,
            sh::SWFO_NEEDDISPATCH,
        )?;
        let browser: sh::IShellBrowser = dispatch
            .cast::<IServiceProvider>()?
            .QueryService(&sh::SID_STopLevelBrowser)?;
        let view = browser.QueryActiveShellView()?.cast::<sh::IFolderView2>()?;
        let mut spacing = POINT::default();
        view.GetSpacing(&mut spacing)?;
        let (w, _, h) = system::screen();
        let mut size = 48;
        let _ = view.GetViewModeAndIconSize(&mut sh::FOLDERVIEWMODE::default(), &mut size);
        let grid = Grid {
            w,
            h,
            dx: spacing.x.max(1),
            dy: spacing.y.max(1),
            size: size.clamp(12, spacing.x.max(12)),
        };
        let mut items = Vec::new();
        for i in 0..view.ItemCount(sh::SVGIO_ALLVIEW)? {
            let id = Id(view.Item(i)?);
            let point = view.GetItemPosition(id.0)?;
            let obj: sh::IShellItem = sh::SHCreateItemFromIDList(id.0)?;
            let key = label(&obj, sh::SIGDN_DESKTOPABSOLUTEPARSING)?;
            let name = label(&obj, sh::SIGDN_NORMALDISPLAY).unwrap_or_else(|_| key.clone());
            items.push(Item {
                id,
                key,
                name,
                point,
            });
        }
        Ok(Self {
            view,
            items,
            grid,
            _apt: apt,
        })
    }
    fn snapshot(&self) -> Value {
        let mut data = json!({});
        for item in &self.items {
            data[&item.key] = json!([item.point.x, item.point.y]);
        }
        data
    }
    fn move_items(&self, points: &[POINT]) -> Result<(), String> {
        let ids: Vec<_> = self.items.iter().map(|v| v.id.0.cast_const()).collect();
        unsafe {
            self.view
                .SelectAndPositionItems(
                    ids.len() as u32,
                    ids.as_ptr(),
                    Some(points.as_ptr()),
                    sh::SVSI_POSITIONITEM.0 as u32,
                )
                .map_err(|e| e.to_string())
        }
    }
}
fn restore(keys: &[&str], data: &Value) -> Result<Vec<POINT>, String> {
    keys.iter().map(|k|serde_json::from_value::<[i32;2]>(data[*k].clone()).map(|[x,y]|POINT{x,y}).map_err(|_|"Состав рабочего стола изменился. Возврат отменён, чтобы не перекрыть новые значки.".to_string())).collect()
}
#[derive(Default)]
pub struct Preview {
    stale: bool,
    points: Vec<POINT>,
    original: Vec<POINT>,
    undo: Vec<Vec<POINT>>,
    grid: Grid,
    icons: Vec<(String, String, Option<TextureHandle>)>,
    pub error: String,
    pub saved: bool,
}
impl Preview {
    pub fn invalidate_icons(&mut self) {
        self.stale = true;
    }
    pub fn on_open(&mut self, ctx: &Context) {
        if self.count() == 0 {
            self.refresh(ctx);
        } else if self.stale {
            let mut fresh = Self::default();
            fresh.refresh(ctx);
            if self.grid == fresh.grid
                && self
                    .icons
                    .iter()
                    .map(|x| &x.0)
                    .eq(fresh.icons.iter().map(|x| &x.0))
            {
                self.icons = fresh.icons;
                self.stale = false;
            } else if self.points == self.original {
                *self = fresh
            } else {
                self.error =
                    "Список значков изменился. Обнови его после завершения редактирования.".into()
            }
        }
    }
    pub fn refresh(&mut self, ctx: &Context) {
        self.stale = false;
        self.saved = prefs().join(FILE).is_file();
        self.icons.clear();
        self.error.clear();
        match unsafe { Desktop::open() } {
            Ok(d) => {
                self.grid = d.grid;
                self.undo.clear();
                self.points = match self
                    .grid
                    .nearest(&d.items.iter().map(|item| item.point).collect::<Vec<_>>())
                {
                    Ok(v) => v,
                    Err(e) => {
                        self.error = e;
                        return;
                    }
                };
                self.original = self.points.clone();
                let settings = load("settings.json");
                let font = app_icons::font()
                    .ok()
                    .filter(|_| settings["desktop_live"] != false);
                for item in d.items {
                    let img = font
                        .as_ref()
                        .and_then(|f| artwork(&item, app_icons::icon_theme(&settings), f))
                        .or_else(|| unsafe {
                            sh::SHCreateItemFromIDList::<sh::IShellItem>(item.id.0)
                                .ok()
                                .and_then(|o| picture(&o))
                        });
                    self.icons.push((
                        item.key,
                        item.name,
                        img.map(|im| ctx.load_texture("desktop-icon", im, TextureOptions::LINEAR)),
                    ));
                }
            }
            Err(e) => self.error = format!("Проводник недоступен: {e}"),
        }
    }
    pub fn count(&self) -> usize {
        self.icons.len()
    }
    fn push(&mut self, points: Vec<POINT>) {
        if points != self.points {
            if self.undo.len() >= 60 {
                self.undo.remove(0);
            }
            self.undo.push(std::mem::replace(&mut self.points, points));
        }
    }
    pub fn tools(&mut self, ui: &mut Ui) {
        ui.horizontal_wrapped(|ui| {
            for (id, title) in MODES {
                if ui.button(title).clicked() {
                    if let Ok(points) = self.grid.positions(self.count(), id) {
                        self.push(points)
                    }
                }
            }
        });
    }
    pub fn controls(&mut self, ui: &mut Ui) -> bool {
        let mut apply = false;
        ui.horizontal_wrapped(|ui| {
            if ui
                .add_enabled(!self.undo.is_empty(), Button::new("Отменить шаг"))
                .clicked()
            {
                self.points = self.undo.pop().unwrap();
            }
            if ui.button("Сбросить").clicked() {
                self.push(self.original.clone());
            }
            apply = ui
                .add_enabled(
                    self.points != self.original && self.points.len() == self.count(),
                    Button::new(RichText::new("Применить").color(BG).strong()).fill(MINT),
                )
                .clicked();
        });
        apply
    }
    pub fn ratio(&self) -> f32 {
        self.grid.h as f32 / self.grid.w as f32
    }
    pub fn draw(&mut self, ui: &mut Ui, r: Rect) {
        if self.points.len() != self.count() {
            return;
        }
        let p = ui.painter_at(r);
        let g = self.grid;
        let s = r.width() / g.w as f32;
        let size = (s * g.size as f32).max(9.).min(g.dx as f32 * s * 0.84);
        let center = |pt: POINT| {
            r.min
                + vec2(
                    pt.x as f32 + g.size as f32 / 2.,
                    pt.y as f32 + g.size as f32 / 2.,
                ) * s
        };
        let target = |pt: Pos2| {
            let v = (pt - r.min) / s;
            g.cell(
                ((v.x / g.dx as f32) as i32).min(g.w / g.dx - 1),
                ((v.y / g.dy as f32) as i32).min(g.h / g.dy - 1),
            )
        };
        let paint = |pt: Pos2, img: &Option<TextureHandle>| {
            let tile = Rect::from_center_size(pt, Vec2::splat(size));
            if let Some(img) = img {
                p.image(
                    img.id(),
                    tile,
                    Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
                    Color32::WHITE,
                );
            } else {
                p.rect_filled(tile, 2., Color32::WHITE);
            }
        };
        let mut drop = None;
        let mut floating = None;
        let mut hint = None;
        for (i, ((_, name, img), pt)) in self.icons.iter().zip(&self.points).enumerate() {
            let c = center(*pt);
            let hit =
                Rect::from_center_size(c, vec2(g.dx as f32 * s * 0.95, g.dy as f32 * s * 0.72));
            let response = ui
                .interact(hit, ui.id().with(("icon", i)), Sense::drag())
                .on_hover_cursor(CursorIcon::Grab);
            if response.dragged() || response.drag_stopped() {
                if let Some(pos) = ui.input(|a| a.pointer.latest_pos()) {
                    if r.contains(pos) {
                        let to = target(pos);
                        if response.drag_stopped() {
                            drop = Some((i, to))
                        } else {
                            floating = Some((pos, to, img));
                        }
                    }
                }
                hint = Some(name);
            } else if response.hovered() {
                hint = Some(name);
                p.rect_filled(hit, 4., Color32::from_white_alpha(48));
            }
            if !response.dragged() {
                paint(c, img);
            }
        }
        if let Some((pos, to, img)) = floating {
            ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
            for x in 0..g.w / g.dx {
                for y in 0..g.h / g.dy {
                    p.circle_filled(center(g.cell(x, y)), 1.6, Color32::from_white_alpha(115));
                }
            }
            p.rect_stroke(
                Rect::from_center_size(center(to), Vec2::splat(size + 8.)),
                4.,
                Stroke::new(2_f32, MINT),
                StrokeKind::Inside,
            );
            paint(pos, img);
        }
        ui.label(hint.map(|s| s.as_str()).unwrap_or(
            "Перетащи значок на свободное место или на другой значок, чтобы поменять их местами.",
        ));
        if let Some((i, to)) = drop {
            let mut draft = self.points.clone();
            place(&mut draft, i, to);
            self.push(draft);
        }
    }
    pub fn change(&mut self, mode: &str) -> Result<(), String> {
        let d = unsafe { Desktop::open() }.map_err(|e| e.to_string())?;
        if unsafe { d.view.GetCurrentFolderFlags() }.map_err(|e| e.to_string())?
            & sh::FWF_AUTOARRANGE.0 as u32
            != 0
        {
            return Err("Отключи автоматическое упорядочивание значков".into());
        }
        if d.items.is_empty()
            || !d
                .items
                .iter()
                .map(|v| &v.key)
                .eq(self.icons.iter().map(|v| &v.0))
        {
            return Err("Обнови список значков перед применением".into());
        }
        let old = d.snapshot();
        if old.as_object().unwrap().len() != d.items.len() {
            return Err("Не удалось различить значки".into());
        }
        let points = if mode == "restore" {
            restore(
                &d.items.iter().map(|v| v.key.as_str()).collect::<Vec<_>>(),
                &load(FILE),
            )?
        } else {
            if self.points.len() != d.items.len() || self.grid != d.grid {
                return Err("Обнови список значков".into());
            }
            let p = self.points.clone();
            if d.items.iter().zip(&p).all(|(item, pos)| item.point == *pos) {
                return Ok(());
            }
            save(FILE, &old)?;
            self.saved = true;
            p
        };
        d.move_items(&points)
    }
}
#[test]
fn layouts() {
    let grid = Grid {
        w: 1920,
        h: 1020,
        dx: 95,
        dy: 122,
        size: 60,
    };
    for (mode, _) in MODES {
        let p = grid.positions(65, mode).unwrap();
        assert_eq!(p.len(), 65);
        assert!(p
            .iter()
            .all(|q| q.x >= 0 && q.x + 60 <= 1920 && q.y >= 0 && q.y + 60 <= 1020));
        assert_eq!(
            p.iter()
                .map(|p| (p.x, p.y))
                .collect::<std::collections::HashSet<_>>()
                .len(),
            65
        );
    }
    let data = json!({"B":[10,20],"A":[200,50]});
    let p = restore(&["A", "B"], &data).unwrap();
    assert_eq!((p[0].x, p[1].y), (200, 20));
    assert!(restore(&["C"], &data).is_err());
}
#[test]
#[ignore]
fn inspect_desktop() {
    let d = unsafe { Desktop::open() }.unwrap();
    let mut n = 0;
    for i in &d.items {
        unsafe {
            let obj: sh::IShellItem = sh::SHCreateItemFromIDList(i.id.0).unwrap();
            if picture(&obj).is_some() {
                n += 1
            }
        }
    }
    println!(
        "{} items {n} images {}x{} size {}",
        d.items.len(),
        d.grid.dx,
        d.grid.dy,
        d.grid.size
    );
    assert_eq!(d.snapshot().as_object().unwrap().len(), d.items.len());
}

#[test]
fn drag_swap() {
    let a = POINT { x: 10, y: 15 };
    let b = POINT { x: 45, y: 20 };
    let c = POINT { x: 100, y: 120 };
    let mut p = [a, b];
    place(&mut p, 0, b);
    assert!(p == [b, a]);
    place(&mut p, 1, c);
    assert!(p == [b, c]);
}

// Preserve edited and restored shortcuts; Explorer already draws our saved packs.
fn artwork(item: &Item, t: usize, font: &ab_glyph::FontArc) -> Option<ColorImage> {
    let path = Path::new(&item.key);
    let ext = path
        .extension()
        .unwrap_or_default()
        .to_string_lossy()
        .to_lowercase();
    if packs::NAMES.contains(&item.name.as_str()) && path.is_dir() {
        return None;
    }
    if matches!(ext.as_str(), "lnk" | "url")
        && app_icons::cache(&prefs().join("app-icons"), path)
            .join("before")
            .exists()
    {
        return None;
    }
    let drawn = {
        let name = if item.key.starts_with("::") && item.key.to_lowercase().contains("645ff040") {
            "Корзина"
        } else if path.is_dir() {
            &item.name
        } else {
            match ext.as_str() {
                "pdf" => "@pdf",
                "png" | "jpg" | "jpeg" | "bmp" | "gif" | "webp" => "@image",
                "txt" | "docx" | "doc" => "@doc",
                "exe" | "lnk" | "url" => path
                    .file_stem()
                    .and_then(|v| v.to_str())
                    .unwrap_or_default(),
                _ => "",
            }
        };
        app_icons::collection(t, name)
    };
    let art = if let Some(im) = drawn {
        im
    } else if path.is_dir() {
        if packs::NAMES.contains(&item.name.as_str()) {
            return None;
        }
        app_icons::hd(t, 0)
    } else {
        let ext = path
            .extension()
            .unwrap_or_default()
            .to_string_lossy()
            .to_ascii_lowercase();
        let system = item.key.starts_with("::");
        if !system && !matches!(ext.as_str(), "lnk" | "url" | "exe" | "appref-ms") {
            return None;
        }
        let dir = app_icons::cache(&prefs().join("app-icons"), path);
        if dir.join("before").exists()
            && (["before", "after"].iter().any(|file| {
                fs::read(dir.join(file))
                    .ok()
                    .is_some_and(|v| fs::read(path).ok() == Some(v))
            }))
        {
            return None;
        }
        let logo = if system {
            let obj = unsafe { sh::SHCreateItemFromIDList::<sh::IShellItem>(item.id.0).ok()? };
            let im = unsafe { picture(&obj)? };
            image::RgbaImage::from_fn(im.width() as u32, im.height() as u32, |x, y| {
                image::Rgba(im[(x as usize, y as usize)].to_srgba_unmultiplied())
            })
        } else {
            app_icons::source(path, &dir)?
        };
        app_icons::desktop_art(t, &item.name, Some(&logo), "", font)
    };
    let icon = image::imageops::resize(&art, 96, 96, image::imageops::FilterType::Lanczos3);
    Some(ColorImage::from_rgba_unmultiplied([96, 96], icon.as_raw()))
}
#[derive(Default)]
pub struct Live {
    motion: icon_motion::Motion,
    icons:
        std::collections::HashMap<String, (Option<std::time::SystemTime>, Option<TextureHandle>)>,
    points: Vec<(String, POINT)>,
    size: i32,
    next: f32,
    drag: bool,
    font: Option<ab_glyph::FontArc>,
}
fn exposed(pt: POINT, n: i32) -> bool {
    use windows_sys::Win32::{Foundation::POINT as Pt, UI::WindowsAndMessaging::*};
    unsafe {
        let at = |x, y| {
            WindowFromPoint(Pt {
                x: pt.x + x,
                y: pt.y + y,
            })
        };
        let hwnd = at(n / 2, n / 2);
        let mut name = [0u16; 64];
        let len = GetClassNameW(hwnd, name.as_mut_ptr(), 64);
        if String::from_utf16_lossy(&name[..len as usize]) != "SysListView32" {
            return false;
        }
        let root = GetAncestor(hwnd, GA_ROOT);
        let len = GetClassNameW(root, name.as_mut_ptr(), 64);
        matches!(
            String::from_utf16_lossy(&name[..len as usize]).as_str(),
            "Progman" | "WorkerW"
        ) && [0, n - 1]
            .into_iter()
            .all(|x| [0, n - 1].into_iter().all(|y| at(x, y) == hwnd))
    }
}
impl Live {
    pub fn paint(&mut self, ctx: &Context, p: &Painter, t: f32, theme: usize, animated: bool) {
        let down =
            unsafe { windows_sys::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState(1) < 0 };
        if down {
            self.drag = true;
        }
        if self.drag && !down {
            self.drag = false;
            self.next = 0.;
        }
        let scale = ctx.pixels_per_point();
        if t >= self.next {
            self.next = t + 1.;
            self.points.clear();
            let Ok(d) = (unsafe { Desktop::open() }) else {
                return;
            };
            if self.font.is_none() {
                self.font = app_icons::font().ok();
            }
            let Some(font) = &self.font else { return };
            self.size = ((d.grid.size as f32 * scale).round() as i32).min(d.grid.dx);
            self.icons
                .retain(|key, _| d.items.iter().any(|i| i.key == *key));
            for i in &d.items {
                let stamp = fs::metadata(&i.key).and_then(|m| m.modified()).ok();
                if self.icons.get(&i.key).is_none_or(|(s, _)| *s != stamp) {
                    let tex = artwork(i, theme, font)
                        .map(|im| ctx.load_texture("live-icon", im, TextureOptions::LINEAR));
                    self.icons.insert(i.key.clone(), (stamp, tex));
                }
                if animated || matches!(self.icons.get(&i.key), Some((_, Some(_)))) {
                    self.points.push((i.key.clone(), i.point));
                }
            }
        }
        for (i, (key, pt)) in self.points.iter().enumerate() {
            if !exposed(*pt, self.size) {
                continue;
            }

            let r = Rect::from_min_size(
                pos2(pt.x as f32 / scale, pt.y as f32 / scale),
                Vec2::splat(self.size as f32 / scale),
            );
            if let Some((_, Some(tex))) = self.icons.get(key) {
                p.image(
                    tex.id(),
                    r,
                    Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
                    Color32::WHITE,
                );
            }
            if animated {
                self.motion.draw(p, r, theme, icon_motion::phase(t, i));
            }
        }
    }
}
#[test]
#[ignore]
fn live_check() {
    let d = unsafe { Desktop::open() }.unwrap();
    let f = app_icons::font().unwrap();
    let mut count = 0;
    let mut visible = 0;
    let mut sheet = image::RgbaImage::new(480, 96 * (d.items.len() as u32).div_ceil(5));
    for i in &d.items {
        if exposed(i.point, 60) {
            visible += 1;
        }
        if let Some(im) = artwork(i, 0, &f) {
            for y in 0..96 {
                for x in 0..96 {
                    sheet.put_pixel(
                        (count % 5) * 96 + x,
                        (count / 5) * 96 + y,
                        image::Rgba(im[(x as usize, y as usize)].to_srgba_unmultiplied()),
                    );
                }
            }
            count += 1;
        }
    }
    println!(
        "{} total, {count} overlay, {visible} exposed",
        d.items.len()
    );
    sheet.save("target/live-check.png").unwrap();
}
