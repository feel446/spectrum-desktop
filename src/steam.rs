use super::*;
use std::{
    io::{Read, Write},
    os::windows::process::CommandExt,
    process::Stdio,
    sync::mpsc::{channel, Receiver},
};
type Res<T> = Result<T, String>;
fn app_id() -> Option<u32> {
    let raw = fs::read_to_string(base().join("Steam/steam_appid.txt")).ok()?;
    raw.trim()
        .parse::<u32>()
        .ok()
        .filter(|n| !matches!(n, 0 | 480 | 4940750))
}
fn subscriptions() -> Vec<(u64, PathBuf)> {
    use winreg::{enums::HKEY_CURRENT_USER, RegKey};
    let mut list = vec![];
    let Ok(steam) = RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey("Software\\Valve\\Steam")
        .and_then(|k| k.get_value::<String, _>("SteamPath"))
    else {
        return list;
    };
    let mut paths = vec![PathBuf::from(&steam)];
    if let Ok(vdf) = fs::read_to_string(paths[0].join("steamapps/libraryfolders.vdf")) {
        for row in vdf.lines() {
            let mut parts = row.split('"');
            if parts.nth(1) == Some("path") {
                if let Some(p) = parts.nth(1) {
                    let path = PathBuf::from(p.replace("\\\\", "\\"));
                    if path.is_absolute() {
                        paths.push(path)
                    }
                }
            }
        }
    }
    for p in paths {
        let root = p.join("steamapps/workshop/content/4940750");
        for folder in root.read_dir().into_iter().flatten().flatten() {
            let Ok(id) = folder.file_name().to_string_lossy().parse::<u64>() else {
                continue;
            };
            if folder.path().is_symlink() {
                continue;
            }
            for file in folder.path().read_dir().into_iter().flatten().flatten() {
                let path = file.path();
                if !path.is_symlink()
                    && path
                        .extension()
                        .is_some_and(|x| x.eq_ignore_ascii_case("vealo"))
                    && !list.iter().any(|(i, _)| *i == id)
                {
                    list.push((id, path));
                }
            }
        }
    }
    list
}
fn picture(path: &Path) -> Res<Vec<u8>> {
    let file = fs::File::open(path).map_err(|e| e.to_string())?;
    let mut archive = zip::ZipArchive::new(file).map_err(|_| "Неизвестный формат подписки")?;
    for name in ["wall.jpg", "wall.jpeg", "wall.png"] {
        if let Ok(entry) = archive.by_name(name) {
            let mut data = vec![];
            entry
                .take(32 * 1024 * 1024 + 1)
                .read_to_end(&mut data)
                .map_err(|e| e.to_string())?;
            if data.len() > 32 * 1024 * 1024 {
                return Err("Обои больше 32 МБ".into());
            }
            let reader = image::ImageReader::new(std::io::Cursor::new(&data))
                .with_guessed_format()
                .map_err(|e| e.to_string())?;
            let (w, h) = reader.into_dimensions().map_err(|e| e.to_string())?;
            if w as u64 * h as u64 > 50_000_000 {
                return Err("Слишком большое разрешение".into());
            }
            image::load_from_memory(&data).map_err(|e| e.to_string())?;
            return Ok(data);
        }
    }
    Err("В этой подписке нет поддерживаемой картинки JPG или PNG".into())
}
fn launch(app: u32, mut msg: Value, dir: &Path) -> Res<Value> {
    msg["app"] = json!(app);
    let mut child = Command::new(base().join("Steam/spectrum-workshop.exe"))
        .current_dir(dir)
        .creation_flags(0x08000000)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| e.to_string())?;
    child
        .stdin
        .take()
        .ok_or("Нет канала Steam")?
        .write_all(msg.to_string().as_bytes())
        .map_err(|e| e.to_string())?;
    let out = child.wait_with_output().map_err(|e| e.to_string())?;
    let result = String::from_utf8_lossy(&out.stdout)
        .lines()
        .rev()
        .find_map(|s| serde_json::from_str::<Value>(s).ok())
        .ok_or("Проверь запуск Steam и модуль Steamworks")?;
    if let Some(e) = result["error"].as_str() {
        return Err(e.to_string());
    }
    if let Some(folder) = result["folder"].as_str() {
        let path = PathBuf::from(folder).join("theme.spectrum");
        if !path.is_absolute() || path.is_symlink() {
            return Err("Недопустимый путь к набору".into());
        }
        let name = workshop::store(&workshop::read(&path)?)?;
        return Ok(json!({"saved":name}));
    }
    Ok(result)
}
fn package(dir: &Path, look: &Value) -> Res<()> {
    fs::create_dir(dir).map_err(|e| e.to_string())?;
    let content = dir.join("content");
    fs::create_dir(&content).map_err(|e| e.to_string())?;
    let data = workshop::clean(look)?;
    fs::write(
        content.join("theme.spectrum"),
        json!({"spectrum":1,"look":data}).to_string(),
    )
    .map_err(|e| e.to_string())?;
    wall::still(wall::index(&data), 640, 360)
        .save(dir.join("preview.jpg"))
        .map_err(|e| e.to_string())
}
#[derive(Default)]
pub struct Browser {
    files: Option<Vec<(u64, PathBuf)>>,
    status: String,
    query: String,
    title: String,
    page: u32,
    public: bool,
    confirm: bool,
    results: Value,
    published: Value,
    rx: Option<Receiver<Res<Value>>>,
    draft: Option<(Value, TextureHandle)>,
}
impl Browser {
    fn request(&mut self, app: u32, msg: Value, look: Option<Value>) {
        if self.rx.is_some() {
            return;
        }
        self.status = "Запрос в Steam…".into();
        let (tx, rx) = channel();
        self.rx = Some(rx);
        std::thread::spawn(move || {
            let result = if let Some(look) = look {
                let dir = prefs().join(format!(
                    "Upload-{}-{}",
                    std::process::id(),
                    Local::now().timestamp_millis()
                ));
                package(&dir, &look).and_then(|_| launch(app, msg, &dir))
            } else {
                launch(app, msg, &prefs())
            };
            let _ = tx.send(result);
        });
    }
    fn search(&mut self, app: u32, page: u32) {
        self.page = page;
        self.request(
            app,
            json!({"command":"browse","page":page,"query":self.query}),
            None,
        );
    }
    pub fn view(&mut self, ui: &mut Ui) -> Option<PathBuf> {
        let mut wallpaper = None;
        if let Some(rx) = &self.rx {
            ui.ctx().request_repaint_after(Duration::from_millis(150));
            if let Ok(res) = rx.try_recv() {
                self.rx = None;
                self.status = match res {
                    Err(e) => e,
                    Ok(v) if v["items"].is_array() => {
                        self.results = v;
                        format!("Найдено {} · страница {}", self.results["total"], self.page)
                    }
                    Ok(v) if v["saved"].is_string() => format!(
                        "Скачано · {}. В студии обнови список наборов.",
                        txt(&v["saved"])
                    ),
                    Ok(v) => {
                        self.published = v;
                        "Набор загружен в Steam".into()
                    }
                };
            }
        }
        studio::card().show(ui,|ui|{
 ui.set_min_width(ui.available_width());
 ui.heading("Подписки Vealo");
 ui.label("Подпишись на странице Steam, дождись загрузки в клиенте и обнови список. Из .vealo можно взять только обои JPG или PNG.");
 ui.horizontal_wrapped(|ui|{
 ui.hyperlink_to("Открыть мастерскую Vealo","https://steamcommunity.com/app/4940750/workshop/");
 if ui.button("Обновить подписки").clicked(){self.files=None;}
 });
 let files=self.files.get_or_insert_with(subscriptions);
 if files.is_empty(){ui.small("В библиотеках Steam пока нет загруженных тем Vealo.");}
 for (id,path) in files{
 ui.horizontal_wrapped(|ui|{
 ui.hyperlink_to(path.file_stem().unwrap_or_default().to_string_lossy(),format!("https://steamcommunity.com/sharedfiles/filedetails/?id={id}"));
 if ui.button("Использовать обои").clicked(){
 match picture(path){Ok(bytes)=>{
 let file=prefs().join(format!("workshop-{id}.{}",if bytes.starts_with(b"\x89PNG"){"png"}else{"jpg"}));
 match fs::write(&file,bytes){Ok(())=>{wallpaper=Some(file);self.status="Обои скопированы локально".into()},Err(e)=>self.status=e.to_string()}
 },Err(e)=>self.status=e}
 }
 });
 }
 });
        ui.add_space(10.);
        ui.colored_label(MINT, &self.status);
        studio::card().show(ui,|ui|{
 ui.set_min_width(ui.available_width());
 ui.heading("Steam Workshop · Спектр");
 let app=app_id();
 if let Some(a)=app{ui.hyperlink_to(format!("Открыть мастерскую · {a}"),format!("https://steamcommunity.com/app/{a}/workshop/"));}
 else{
 ui.label("Собственная мастерская пока не подключена. Для поиска и публикации нужен AppID Спектра с включённым ISteamUGC.");
 ui.hyperlink_to("Настройка Steamworks","https://partner.steamgames.com/doc/features/workshop/implementation");
 }
 if app.is_some(){ui.add_enabled_ui(self.rx.is_none(),|ui|{
 ui.horizontal_wrapped(|ui|{
 ui.add(TextEdit::singleline(&mut self.query).hint_text("Найти оформление").char_limit(64));
 if ui.button("Поиск").clicked(){self.search(app.unwrap_or_default(),1);}
 if self.page>1&&ui.button("Назад").clicked(){self.search(app.unwrap_or_default(),self.page-1);}
 if self.results["total"].as_u64().unwrap_or(0)>self.page as u64*50 &&ui.button("Далее").clicked(){self.search(app.unwrap_or_default(),self.page+1);}
 });
 if let Some(items)=self.results["items"].as_array().cloned(){
 ScrollArea::vertical().id_salt("steam_list").max_height(240.).show(ui,|ui|{
 for item in items{
 if let Some(id)=item["id"].as_u64(){
 ui.horizontal_wrapped(|ui|{
 ui.hyperlink_to(txt(&item["title"]),format!("https://steamcommunity.com/sharedfiles/filedetails/?id={id}"));
 if ui.button("Подписаться и скачать").clicked(){self.request(app.unwrap_or_default(),json!({"command":"download","id":id}),None);}
 });
 }
 }
 });
 }
 });
 }
 ui.separator();
 ui.heading("Обмен темами");
 if ui.button("Импортировать .spectrum…").clicked(){
 let _init=icon_editor::init();
 match unsafe{icon_editor::pick_kind(3)}{
 Ok(Some(p))=>self.status=workshop::read(&p).and_then(|v|workshop::store(&v)).map(|n|format!("Добавлено в мастерскую студии · {n}")).unwrap_or_else(|e|e),
 Err(e)=>self.status=e.to_string(),_=>()
 }
 }
 ui.label("В набор войдут встроенная сцена, цвета темы, эффекты и расположение виджетов. Личные файлы, заметки и город не отправляются.");
 if ui.button("Подготовить предпросмотр").clicked(){
 match workshop::clean(&load("settings.json")){Ok(look)=>{
 let img=wall::still(wall::index(&look),640,360);
 self.draft=Some((look,ui.ctx().load_texture("steam_cover",ColorImage::from_rgb([640,360],img.as_raw()),TextureOptions::LINEAR)));
 self.confirm=false;self.public=false;
 },Err(e)=>self.status=e}
 }
 if let Some((look,tex))=&self.draft{
 ui.image((tex.id(),vec2(320.,180.)));
 ui.horizontal_wrapped(|ui|{
 if ui.button("Сохранить тему и обложку").clicked(){
 let dir=prefs().join("Exports").join(Local::now().format("%Y-%m-%d_%H-%M-%S-%3f").to_string());
 let result=fs::create_dir_all(dir.parent().unwrap()).map_err(|e|e.to_string()).and_then(|_|package(&dir,look)).and_then(|_|{
 fs::rename(dir.join("content/theme.spectrum"),dir.join("theme.spectrum")).map_err(|e|e.to_string())?;
 let _=fs::remove_dir(dir.join("content"));
 let _=Command::new("explorer.exe").arg(dir).spawn();
 Ok("Готово · theme.spectrum и preview.jpg".to_string())
 });
 self.status=result.unwrap_or_else(|e|e);
 }
 });
 if app.is_some(){
 ui.add(TextEdit::singleline(&mut self.title).hint_text("Название набора").char_limit(48));
 ui.checkbox(&mut self.public,"Открыть доступ всем в Steam");
 ui.checkbox(&mut self.confirm,"Подтверждаю отправку этого набора");
 if ui.add_enabled(self.confirm&&app.is_some()&&self.rx.is_none()&&!self.title.trim().is_empty(),Button::new(if self.public{"Опубликовать для всех"}else{"Загрузить приватно"})).clicked(){
 let data=look.clone();self.confirm=false;
 self.request(app.unwrap_or_default(),json!({"command":"publish","title":self.title,"public":self.public}),Some(data));
 }
 }
 }
 if let Some(id)=self.published["published"].as_u64(){
 ui.hyperlink_to("Открыть страницу набора",format!("https://steamcommunity.com/sharedfiles/filedetails/?id={id}"));
 if self.published["terms"]==true{ui.hyperlink_to("Принять соглашение мастерской","https://steamcommunity.com/sharedfiles/workshoplegalagreement");}
 }
 });
        wallpaper
    }
}
#[test]
fn export_only() {
    let dir = std::env::temp_dir().join(format!(
        "spectrum-workshop-test-{}",
        Local::now().timestamp_micros()
    ));
    package(
        &dir,
        &json!({"theme":4,"note":"secret","video_path":"secret"}),
    )
    .unwrap();
    let v = workshop::read(&dir.join("content/theme.spectrum")).unwrap();
    assert!(!v.to_string().contains("secret"));
    assert_eq!(v["theme"], 4);
    assert!(dir.join("preview.jpg").metadata().unwrap().len() < 1024000);
}
#[test]
#[ignore]
fn local_pack() {
    let files = subscriptions();
    assert!(!files.is_empty());
    let data = picture(&files[0].1).unwrap();
    println!("{} bytes", data.len());
}
