use super::*;
const KEYS: &[&str] = &[
    "theme",
    "island",
    "island_music",
    "island_power",
    "island_volume",
    "island_time",
    "island_right",
    "wall_scene",
    "live_wall",
    "slideshow",
    "slideshow_interval",
    "monitors",
    "photo",
    "photo_on",
    "video_path",
    "video_on",
    "video_speed",
    "wall_filter",
    "effects",
    "widget_scale",
    "widget_alpha",
    "widget_style",
    "glow",
    "mono",
    "parallax",
    "smoothing",
    "widget_positions",
    "widget_left",
    "clock_seconds",
    "widgets",
    "fx_speed",
    "fx_density",
    "fx_wind",
    "fx_fps",
    "pointer_id",
    "pointer_motion",
    "icon_theme",
    "animate_bar",
    "animate_desktop",
    "desktop_live",
    "match_taskbar_icons",
    "cosmic_art",
    "tray_still",
];
fn snapshot(s: &Value) -> Value {
    let mut v = json!({});
    for k in KEYS {
        if let Some(value) = s.get(*k) {
            v[*k] = value.clone();
        }
    }
    v
}
pub fn restore(s: &mut Value, v: &Value) {
    for k in KEYS {
        s[*k] = v[*k].clone();
    }
}
fn slider(
    ui: &mut Ui,
    s: &mut Value,
    key: &str,
    name: &str,
    default: i64,
    range: std::ops::RangeInclusive<i64>,
) {
    let mut val = s[key].as_i64().unwrap_or(default);
    if ui.add(Slider::new(&mut val, range).text(name)).changed() {
        s[key] = json!(val)
    }
}
fn check(ui: &mut Ui, s: &mut Value, key: &str, name: &str, default: bool) {
    let mut val = s[key].as_bool().unwrap_or(default);
    if ui.checkbox(&mut val, name).changed() {
        s[key] = json!(val)
    }
}
pub fn view(ui: &mut Ui, s: &mut Value, status: &mut String) -> Option<Value> {
    let mut apply = None;
    studio::card().show(ui,|ui|{
 ui.set_min_width(ui.available_width());
 ui.horizontal_wrapped(|ui|{
 if studio::button(ui,"Панель приложений"){if let Err(e)=launch::start(){*status=e;}}
 ui.label("Поиск, папки и избранное · также в трее");
 });
 ui.separator();
 ui.heading("Карточки рабочего стола");
 if !s["widgets"].is_object(){s["widgets"]=json!({});}
 ui.horizontal_wrapped(|ui|{for (key,label) in widgets::ITEMS{check(ui,&mut s["widgets"],key,label,false);}});
 ui.horizontal_wrapped(|ui|{check(ui,s,"widget_left","Слева",false);check(ui,s,"clock_seconds","Секунды",true);});
 slider(ui,s,"widget_scale","Масштаб, %",100,60..=180);
 slider(ui,s,"widget_alpha","Плотность фона",193,0..=255);
 ui.horizontal_wrapped(|ui|{
 for (n,title) in ["Стекло","Неон","Без фона","Контур"].iter().enumerate(){
 if ui.selectable_label(s["widget_style"].as_u64().unwrap_or(0)==n as u64,*title).clicked(){s["widget_style"]=json!(n);}
 }
 check(ui,s,"mono","Моноширинный шрифт",false);
 });
 if s["widget_style"]==1{slider(ui,s,"glow","Свечение, %",60,0..=100);}
 let mut note=txt(&s["note"]).to_owned();
 if ui.add(TextEdit::multiline(&mut note).desired_rows(2).desired_width(f32::INFINITY).hint_text("Заметка на рабочем столе").char_limit(320)).changed(){s["note"]=json!(note);}
 ui.horizontal_wrapped(|ui|{
 ui.label("Погода · город");
 let mut city=txt(&s["weather_city"]).to_string();
 if ui.add(TextEdit::singleline(&mut city).hint_text("Введи город").char_limit(80)).changed(){s["weather_city"]=json!(city);}
 ui.hyperlink_to("Open-Meteo","https://open-meteo.com/");
 });
 ui.small("При включённой погоде название города отправляется в Open-Meteo. Обновление каждые 30 минут. Заметка общая для всех профилей.");
 });
    studio::card().show(ui,|ui|{
 ui.set_min_width(ui.available_width());
 ui.heading("Динамический остров");
 check(ui,s,"island","Показывать уведомления поверх окон",false);
 ui.horizontal_wrapped(|ui|{
 check(ui,s,"island_music","Смена трека",true);
 check(ui,s,"island_volume","Звук",true);
 check(ui,s,"island_power","Питание",true);
 check(ui,s,"island_right","Справа",false);
 });
 slider(ui,s,"island_time","Длительность, с",3,1..=10);
 ui.separator();
 ui.heading("Подсветка устройств");
 check(ui,s,"rgb_sync","Передавать цвет темы всем устройствам OpenRGB",false);
 slider(ui,s,"rgb_power","Яркость, %",60,0..=100);
 if ui.button("Проверить подключение OpenRGB").clicked(){*status=rgb::sync(s,false).unwrap_or_else(|e|e);}
 ui.small("Сервер OpenRGB на этом компьютере · порт 6742. Выключение останавливает синхронизацию.");

 });
    ui.add_space(10.);
    studio::card().show(ui,|ui|{
 ui.set_min_width(ui.available_width());ui.heading("Видеообои и фильтры");
 displays::ui(ui,s);
 if ui.button("Выбрать изображение…").clicked(){
 let _init=icon_editor::init();
 match unsafe{icon_editor::pick_kind(1)}{
 Ok(Some(path))=>{
 if image::image_dimensions(&path).is_ok(){s["photo"]=json!(path);s["photo_on"]=json!(true);s["video_on"]=json!(false);}
 else{*status="Не удалось прочитать изображение".into();}
 }
 Err(e)=>*status=e.to_string(),_=>()
 }
 }
 if !txt(&s["photo"]).is_empty(){
 ui.small(txt(&s["photo"]));
 check(ui,s,"photo_on","Моё изображение вместо сцены",false);
 if s["photo_on"]==true{s["video_on"]=json!(false);}
 } if ui.button("Выбрать видео…").clicked(){
 let _init=icon_editor::init();
 match unsafe{icon_editor::pick_kind(2)}{
 Ok(Some(path))=>{s["photo_on"]=json!(false);s["video_path"]=json!(path);s["video_on"]=json!(true);}
 Ok(None)=>(),Err(e)=>*status=e.to_string()
 }
 }
 if !txt(&s["video_path"]).is_empty(){
 ui.label(txt(&s["video_path"]));
 check(ui,s,"video_on","Повторять видео без звука",false);
 if s["video_on"]==true{s["photo_on"]=json!(false);}
 slider(ui,s,"video_speed","Скорость видео, %",100,25..=200);
 }
 ui.horizontal_wrapped(|ui|{
 for (n,title) in ["Оригинал","Моно","Сепия","VHS","Холодный","Глитч","Кино"].iter().enumerate(){
 if ui.selectable_label(s["wall_filter"].as_u64().unwrap_or(0)==n as u64,*title).clicked(){s["wall_filter"]=json!(n);}
 }
 });
 ui.small("Фильтры работают на живых обоях и локальных видео. Если видео недоступно, появится сцена темы.");
 slider(ui,s,"parallax","Параллакс, %",0,0..=10);
 slider(ui,s,"smoothing","Плавность, %",80,0..=97);
 ui.separator();ui.heading("Движение эффектов");
 slider(ui,s,"fx_speed","Скорость, %",100,25..=250);
 slider(ui,s,"fx_fps","Кадры в секунду",30,10..=60);
 slider(ui,s,"fx_density","Количество частиц дождя и снега",148,10..=500);
 slider(ui,s,"fx_wind","Ветер для дождя и снега",0,-180..=180);
 });
    if studio::button(ui, "Применить к рабочему столу") {
        if s["video_on"] == true {
            s["live_wall"] = json!(true);
            s["slideshow"] = json!(false);
        }
        apply = Some(Value::Null);
    }
    ui.add_space(10.);
    studio::card().show(ui,|ui|{
 ui.set_min_width(ui.available_width());ui.heading("Профили оформления");
 ui.small("Сначала примени изменения. При перезаписи заменяются только настройки выбранного профиля.");
 let mut profiles=load("looks.json");
 for i in 1..=5{
 let key=i.to_string();
 ui.horizontal_wrapped(|ui|{
 let mut name=profiles[&key]["name"].as_str().map(str::to_string).unwrap_or_else(||format!("Профиль {i}"));
 let exists=profiles[&key]["data"].is_object();
 let name_id=ui.id().with(("profile",i));
 name=ui.data(|d|d.get_temp::<String>(name_id)).unwrap_or(name);
 if ui.add(TextEdit::singleline(&mut name).desired_width(145.).char_limit(28)).changed(){ui.data_mut(|d|d.insert_temp(name_id,name.clone()));}
 if ui.button(if exists{"Перезаписать"}else{"Сохранить"}).clicked(){
 profiles[&key]=json!({"name":name,"data":snapshot(&load("settings.json"))});
 *status=save("looks.json",&profiles).err().unwrap_or_else(||"Профиль сохранён".into());
 }
 if exists{
 let data=&profiles[&key]["data"];
 ui.label(themes::THEMES[themes::index(data)].0);
 if ui.button("Восстановить").clicked(){apply=Some(data.clone());}
 }
 });
 }
 });
    if let Some(v) = workshop::ui(ui, s, status) {
        apply = Some(v);
    }
    apply
}
#[test]
fn separate_profiles() {
    let mut s = json!({"wall_scene":3,"note":"test","theme":4,"effects":["fox"]});
    let c = snapshot(&s);
    s["note"] = json!("new");
    s["theme"] = json!(0);
    restore(&mut s, &c);
    assert_eq!(s["theme"], 4);
    assert_eq!(s["note"], "new");
    assert_eq!(s["wall_scene"], 3);
}
