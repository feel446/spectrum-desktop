use super::*;
use std::{io::Write, os::windows::process::CommandExt, process::Stdio, sync::mpsc};
const SITE: &str = "https://spectrum-desktop-studio.m-c-t-i-ki-u-0677.chatgpt.site";
type Reply = Result<Value, String>;
fn request(method: &str, path: &str, data: Value) -> Reply {
    let mut key = load("workshop-owner.json");
    if !prefs().join("workshop-owner.json").exists() {
        let guid = || {
            unsafe { windows::Win32::System::Com::CoCreateGuid() }
                .map(|g| g.to_u128())
                .map_err(|e| e.to_string())
        };
        key = json!(format!("{:032x}{:032x}", guid()?, guid()?));
        save("workshop-owner.json", &key)?;
    }
    let key = txt(&key);
    if key.len() != 64 || !key.bytes().all(|c| c.is_ascii_hexdigit()) {
        return Err("Повреждён ключ мастерской".into());
    }
    let mut cmd = Command::new(
        PathBuf::from(std::env::var_os("SystemRoot").ok_or("Нет Windows")?)
            .join("System32/curl.exe"),
    );
    cmd.creation_flags(0x08000000).args([
        "-q",
        "-sS",
        "--max-time",
        "18",
        "--max-filesize",
        "524288",
        "-H",
        "@-",
        "-H",
        "Content-Type: application/json",
        "-X",
        method,
    ]);
    if method == "POST" {
        cmd.arg("--data-binary").arg(data.to_string());
    }
    let io = |e: std::io::Error| e.to_string();
    let mut child = cmd
        .arg(format!("{SITE}/api/{path}"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .map_err(io)?;
    writeln!(child.stdin.take().unwrap(), "X-Spectrum-Key: {key}").map_err(io)?;
    let out = child.wait_with_output().map_err(io)?;
    if !out.status.success() {
        return Err("Проверь подключение и обнови каталог".into());
    }
    let v: Value = serde_json::from_slice(&out.stdout).map_err(|_| "Сервис временно недоступен")?;
    if let Some(e) = v["error"].as_str() {
        return Err(e.into());
    }
    if v["events"].is_array()
        || v["thread"].is_array()
        || v["updated"] == true
        || v["items"].is_array()
        || v["published"].is_string()
        || v["deleted"] == true
    {
        Ok(v)
    } else {
        Err("Неожиданный ответ сервера".into())
    }
}
#[derive(Default)]
pub struct Browser {
    rx: Option<mpsc::Receiver<Reply>>,
    started: bool,
    page: usize,
    mode: usize,
    profile: String,
    panel: usize,
    feed: Value,
    feed_rx: Option<mpsc::Receiver<Reply>>,
    last: Option<Instant>,
    feed_err: String,
    avatar: Option<usize>,
    discussion: String,
    comments: Value,
    comment: String,
    cp: usize,
    list: Value,
    msg: String,
    title: String,
    author: String,
    query: String,
    draft: Option<Value>,
    confirm: bool,
    remove: String,
    images: std::collections::HashMap<usize, TextureHandle>,
    saved: std::collections::HashSet<String>,
}
fn portrait(ui: &mut Ui, i: usize, size: f32) -> Response {
    let colors = [
        0x7ddaffu32,
        0xffabdb,
        0xfd9560,
        0x59e7ec,
        0xc2aaff,
        0xff60eb,
        0xd8e0ef,
        0xff6848,
        0x68eca8,
        0xe0fb68,
    ];
    let c = colors[i % 10];
    let color = Color32::from_rgb((c >> 16) as u8, (c >> 8) as u8, c as u8);
    let (rect, r) = ui.allocate_exact_size(Vec2::splat(size), Sense::click());
    let p = ui.painter();
    let center = rect.center();
    let a = size * 0.46;
    p.circle_filled(center, a, color);
    p.circle_filled(center + vec2(a * 0.31, -a * 0.33), a * 0.22, Color32::WHITE);
    p.add(Shape::convex_polygon(
        vec![
            center + vec2(-a * 0.89, a * 0.35),
            center + vec2(-a * 0.27, -a * 0.33),
            center + vec2(a * 0.78, a * 0.53),
            center + vec2(a * 0.2, a * 0.91),
            center + vec2(-a * 0.48, a * 0.8),
        ],
        Color32::from_rgb(32, 40, 65),
        Stroke::NONE,
    ));
    r
}
impl Browser {
    fn poll_feed(&mut self, ui: &mut Ui) {
        if let Some(rx) = &self.feed_rx {
            ui.ctx().request_repaint_after(Duration::from_millis(150));
            match rx.try_recv() {
                Ok(result) => {
                    self.feed_rx = None;
                    match result {
                        Ok(v) => {
                            self.feed_err.clear();
                            self.feed = v;
                        }
                        Err(e) => self.feed_err = e,
                    }
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.feed_rx = None;
                    self.feed_err = "Нет связи с мастерской".into()
                }
                _ => {}
            }
        }
        if self.last.is_none_or(|t| t.elapsed().as_secs() >= 60)
            && self.feed_rx.is_none()
            && self.rx.is_none()
        {
            let (tx, rx) = mpsc::channel();
            self.feed_rx = Some(rx);
            self.last = Some(Instant::now());
            std::thread::spawn(move || {
                let _ = tx.send(request("GET", "feed", Value::Null));
            });
            ui.ctx().request_repaint_after(Duration::from_millis(100));
        }
        ui.ctx().request_repaint_after(Duration::from_secs(60));
    }
    fn community(&mut self, ui: &mut Ui) -> bool {
        let feed = self.feed.clone();
        let events = feed["events"].as_array().cloned().unwrap_or_default();
        let seen = feed["seen"].as_i64().unwrap_or_default();
        let unread = events
            .iter()
            .filter(|e| e["stamp"].as_i64().unwrap_or_default() > seen)
            .count();
        ui.horizontal_wrapped(|ui| {
            for (i, label) in ["Темы", "Мой профиль", "Подписки", "Уведомления"]
                .iter()
                .enumerate()
            {
                let name = if i == 3 && unread > 0 {
                    format!("{label} · {unread}")
                } else {
                    label.to_string()
                };
                if ui.selectable_label(self.panel == i, name).clicked() {
                    self.panel = i;
                    self.last = None;
                    self.msg.clear();
                }
            }
            if self.panel != 0 && ui.small_button("Обновить").clicked() {
                self.last = None
            }
            if self.feed_rx.is_some() {
                ui.spinner();
            }
        });
        ui.separator();
        if self.panel == 0 {
            return false;
        }
        if !self.feed_err.is_empty() {
            ui.label(&self.feed_err);
        }
        if !feed.is_object() {
            return true;
        }
        let me = &feed["me"];
        match self.panel {
            1 => {
                let existing = me.is_object();
                let choice = self
                    .avatar
                    .unwrap_or(me["avatar"].as_u64().unwrap_or_default() as usize);
                ui.horizontal(|ui| {
                    portrait(ui, choice, 62.);
                    if existing {
                        if ui.link(txt(&me["nick"])).clicked() {
                            self.show_author(txt(&me["pid"]))
                        }
                    } else {
                        ui.add(
                            TextEdit::singleline(&mut self.author)
                                .hint_text("Публичный псевдоним")
                                .char_limit(48),
                        );
                    }
                });
                ui.strong("Аватар профиля");
                ui.horizontal_wrapped(|ui| {
                    for i in 0..10 {
                        let r = portrait(ui, i, 44.);
                        if i == choice {
                            ui.painter().circle_stroke(
                                r.rect.center(),
                                22.,
                                Stroke::new(2_f32, MINT),
                            );
                        }
                        if r.on_hover_text(themes::THEMES[i].0).clicked() {
                            self.avatar = Some(i)
                        }
                    }
                });
                ui.weak(
                    "Аватар и псевдоним видны всем. Профиль привязан к ключу этого компьютера.",
                );
                let nick = if existing {
                    txt(&me["nick"])
                } else {
                    self.author.trim()
                }
                .to_owned();
                if ui
                    .add_enabled(
                        !nick.is_empty(),
                        Button::new(if existing {
                            "Сохранить аватар"
                        } else {
                            "Создать публичный профиль"
                        }),
                    )
                    .clicked()
                {
                    self.send(
                        "POST",
                        "avatar".into(),
                        json!({"nick":nick,"avatar":choice}),
                    );
                }
            }
            2 => {
                ui.heading("Мои подписки");
                if let Some(authors) = feed["authors"].as_array() {
                    if authors.is_empty() {
                        ui.label("Нажми на имя автора в каталоге и выбери «Подписаться».");
                    }
                    for a in authors {
                        ui.horizontal(|ui| {
                            portrait(ui, a["avatar"].as_u64().unwrap_or(0) as usize, 34.);
                            let pid = txt(&a["pid"]);
                            if ui.link(txt(&a["nick"])).clicked() {
                                self.show_author(pid)
                            }
                            if ui.button("Отписаться").clicked() {
                                self.send("DELETE", format!("follow/{pid}"), Value::Null)
                            }
                        });
                    }
                }
            }
            _ => {
                ui.heading("Уведомления");
                ui.weak(
                    "Последние 50 событий · новые темы по подпискам и комментарии к твоим темам",
                );
                if unread > 0 && ui.button("Отметить все прочитанными").clicked()
                {
                    self.send("POST", format!("seen?stamp={}", feed["now"]), json!({}));
                }
                if events.is_empty() {
                    ui.label("Пока нет событий.");
                }
                for e in events {
                    ui.group(|ui| {
                        ui.horizontal_wrapped(|ui| {
                            if e["stamp"].as_i64().unwrap_or(0) > seen {
                                ui.colored_label(MINT, "Новое");
                            }
                            portrait(ui, e["avatar"].as_u64().unwrap_or(0) as usize, 28.);
                            if ui.link(txt(&e["nick"])).clicked() {
                                self.show_author(txt(&e["pid"]))
                            }
                            ui.label(if e["kind"] == "theme" {
                                "Новая тема"
                            } else {
                                "Новый комментарий"
                            });
                            if ui.link(txt(&e["title"])).clicked() {
                                self.panel = 0;
                                self.discussion = txt(&e["id"]).into();
                                self.cp = 0;
                                self.comments = Value::Null;
                                self.comment.clear();
                                self.refresh();
                            }
                            if let Some(dt) = chrono::DateTime::from_timestamp_millis(
                                e["stamp"].as_i64().unwrap_or(0),
                            ) {
                                ui.weak(dt.with_timezone(&Local).format("%d.%m %H:%M").to_string());
                            }
                        });
                    });
                }
            }
        }
        true
    }

    fn send(&mut self, method: &'static str, path: String, data: Value) {
        let (tx, rx) = mpsc::channel();
        self.rx = Some(rx);
        std::thread::spawn(move || {
            let _ = tx.send(request(method, &path, data));
        });
    }
    fn show_author(&mut self, pid: &str) {
        if pid.len() != 32 || !pid.bytes().all(|b| b.is_ascii_hexdigit()) {
            return;
        }
        self.discussion.clear();
        self.panel = 0;
        self.profile = pid.into();
        self.page = 0;
        self.mode = 0;
        self.query.clear();
        self.list = Value::Null;
        self.refresh()
    }
    fn refresh(&mut self) {
        if !self.discussion.is_empty() {
            self.send(
                "GET",
                format!("theme/{}/comments?offset={}", self.discussion, self.cp * 20),
                Value::Null,
            );
            return;
        }
        self.remove.clear();
        self.send(
            "GET",
            format!(
                "themes?offset={}&mode={}&profile={}",
                self.page * 24,
                ["new", "top", "favorites"][self.mode],
                self.profile
            ),
            Value::Null,
        )
    }
    fn preview(&mut self, ui: &mut Ui, v: &Value) {
        let i = wall::index(v);
        let tex = self.images.entry(i).or_insert_with(|| {
            let img = wall::still(i, 320, 180);
            ui.ctx().load_texture(
                format!("online-{i}"),
                ColorImage::from_rgb([320, 180], img.as_raw()),
                TextureOptions::LINEAR,
            )
        });
        ui.image((tex.id(), vec2(144., 81.)));
    }
    pub fn view(&mut self, ui: &mut Ui, s: &Value) -> Option<Value> {
        if !self.started {
            self.started = true;
            self.refresh()
        }
        if let Some(rx) = &self.rx {
            ui.ctx().request_repaint_after(Duration::from_millis(100));
            let reply = match rx.try_recv() {
                Ok(r) => Some(r),
                Err(mpsc::TryRecvError::Disconnected) => Some(Err("Запрос прерван".into())),
                _ => None,
            };
            if let Some(r) = reply {
                self.rx = None;
                if r.as_ref()
                    .is_ok_and(|v| v["updated"] == true || v["published"].is_string())
                {
                    self.last = None;
                    self.feed_rx = None;
                }
                match r {
                    Err(e) => self.msg = e,
                    Ok(v) if v["thread"].is_array() => {
                        if !txt(&v["me"]).is_empty() {
                            self.author = txt(&v["me"]).into()
                        }
                        self.comments = v;
                    }
                    Ok(v) if v["updated"] == true => {
                        if v["posted"] == true {
                            self.comment.clear();
                            self.cp = 0;
                        }
                        self.msg.clear();
                        self.refresh()
                    }
                    Ok(v) if v["items"].is_array() => {
                        if self.page > 0 && v["items"].as_array().unwrap().is_empty() {
                            self.page -= 1;
                            self.refresh()
                        } else {
                            if !txt(&v["me"]).is_empty() {
                                self.author = txt(&v["me"]).into()
                            }
                            self.list = v
                        }
                    }
                    Ok(v) => {
                        self.msg = if v["deleted"] == true {
                            "Публикация удалена".into()
                        } else {
                            self.draft = None;
                            self.confirm = false;
                            self.title.clear();
                            self.profile.clear();
                            self.mode = 0;
                            "Тема опубликована".into()
                        };
                        self.page = 0;
                        self.query.clear();
                        self.refresh()
                    }
                }
            }
        }
        self.poll_feed(ui);
        let mut apply = None;
        ui.horizontal_wrapped(|ui| {
            ui.hyperlink_to("Открыть сайт", SITE);
            if self.rx.is_some() {
                ui.spinner();
                ui.label("Связь с мастерской…");
            }
            ui.colored_label(MINT, &self.msg);
        });
        ui.add_enabled_ui(self.rx.is_none(),|ui|{
if self.draft.is_none()&&self.discussion.is_empty()&&self.community(ui){return}
if !self.discussion.is_empty(){
ui.horizontal(|ui|{
if ui.button("Назад к темам").clicked(){self.discussion.clear();self.refresh()}
if ui.button("Обновить").clicked(){self.refresh()}
});
let c=self.comments.clone();
if !c["thread"].is_array(){return}
ui.heading(format!("Обсуждение · {}",txt(&c["title"])));
ui.label("Комментарий будет виден всем. Первый псевдоним закрепится за профилем этого компьютера.");
ui.add_enabled(txt(&c["me"]).is_empty(),TextEdit::singleline(&mut self.author).hint_text("Псевдоним").char_limit(48));
ui.add(TextEdit::singleline(&mut self.comment).desired_width(520.).hint_text("Оставь отзыв о теме…").char_limit(400));
if ui.add_enabled(!self.comment.trim().is_empty()&&!self.author.trim().is_empty(),Button::new("Опубликовать комментарий")).clicked(){
self.send("POST",format!("theme/{}/comments",self.discussion),json!({"nick":self.author,"text":self.comment}));}
ui.separator();
let rows=c["thread"].as_array().unwrap();
if rows.is_empty(){ui.weak("Здесь пока нет комментариев.");}
for m in rows{
ui.group(|ui|{
ui.horizontal_wrapped(|ui|{
portrait(ui,m["avatar"].as_u64().unwrap_or(0)as usize,25.);if ui.link(txt(&m["nick"])).clicked(){self.show_author(txt(&m["pid"]))}
if m["creator"]==1{ui.colored_label(MINT,"Автор темы");}
if let Some(dt)=chrono::DateTime::from_timestamp_millis(m["stamp"].as_i64().unwrap_or_default()){ui.weak(dt.with_timezone(&Local).format("%d.%m.%Y %H:%M").to_string());}
let mid=txt(&m["id"]);
if m["mine"]==1&&mid.len()==36&&mid.bytes().all(|b|b.is_ascii_hexdigit()||b==b'-'){
if self.remove==mid{
if ui.small_button("Да, удалить").clicked(){self.send("DELETE",format!("comments/{mid}"),Value::Null);self.remove.clear()}
if ui.small_button("Отмена").clicked(){self.remove.clear()}
}else if ui.small_button("Удалить").clicked(){self.remove=mid.into()}
}
});ui.label(txt(&m["body"]));});
}
ui.horizontal(|ui|{
if ui.add_enabled(self.cp>0,Button::new("Новее")).clicked(){self.cp-=1;self.refresh()}
if ui.add_enabled(c["more"]==true,Button::new("Старее")).clicked(){self.cp+=1;self.refresh()}
});return
}
if let Some(v)=self.draft.clone(){
ui.group(|ui|{
ui.heading("Новая публикация");
ui.horizontal(|ui|{self.preview(ui,&v);ui.vertical(|ui|{
ui.add(TextEdit::singleline(&mut self.title).hint_text("Название темы").char_limit(48));
ui.add_enabled(txt(&self.list["me"]).is_empty(),TextEdit::singleline(&mut self.author).hint_text("Псевдоним").char_limit(48));});});
ui.label("Первый псевдоним закрепится за профилем. Всем будут видны название, псевдоним и настройки оформления. Личные файлы и текст заметок останутся на компьютере.");
ui.collapsing("Какие настройки отправятся",|ui|{ui.monospace(serde_json::to_string_pretty(&v).unwrap());});
ui.checkbox(&mut self.confirm,"Разрешаю опубликовать этот набор для всех");
ui.horizontal(|ui|{
if ui.add_enabled(self.confirm&&!self.title.trim().is_empty()&&!self.author.trim().is_empty(),Button::new("Опубликовать")).clicked(){self.send("POST","themes".into(),json!({"title":self.title,"author":self.author,"look":v}));}
if ui.button("Отмена").clicked(){self.draft=None;self.confirm=false;}
});});return;
}
ui.horizontal_wrapped(|ui|{
if !self.profile.is_empty()&&ui.button("Все авторы").clicked(){self.profile.clear();self.list=Value::Null;self.mode=0;self.page=0;self.query.clear();self.refresh()}
if ui.button("Поделиться текущей темой").clicked(){match workshop::clean(s){Ok(v)=>self.draft=Some(v),Err(e)=>self.msg=e}}
if ui.button("Обновить").clicked(){self.msg.clear();self.refresh()}
ui.add(TextEdit::singleline(&mut self.query).hint_text("Поиск на странице").desired_width(170.));
});
ui.separator();
ui.horizontal_wrapped(|ui|{
for (idx,name) in ["Новые","Популярные","Избранное"].iter().enumerate(){
if ui.selectable_label(self.mode==idx,*name).clicked()&&self.mode!=idx{
self.mode=idx;self.page=0;self.query.clear();self.msg.clear();self.list=Value::Null;self.refresh();}}
});
let p=self.list["profile"].clone();
if p.is_object(){
ui.group(|ui|{
ui.horizontal_wrapped(|ui|{
portrait(ui,p["avatar"].as_u64().unwrap_or(0)as usize,42.);
ui.label(format!("Подписчиков: {}",p["followers"]));
if p["own"]!=1{
let active=p["following"]==1;
if ui.button(if active{"Отписаться"}else{"Подписаться"}).clicked(){self.send(if active{"DELETE"}else{"PUT"},format!("follow/{}",self.profile),Value::Null);}
}
});
ui.heading(format!("{}  ·  #{}",txt(&p["nick"]),self.profile.get(..8).unwrap_or_default()));
if p["official"]==1{ui.colored_label(MINT,"Официальный профиль");}
ui.label(format!("Тем: {}     Лайков: {}     Скачиваний: {}",p["total"],p["likes"],p["downloads"]));
});}
if self.mode==1{ui.weak("По числу лайков за всё время. При равенстве выше более свежая тема.");}
if self.mode==2{ui.weak("Личная подборка на этом компьютере");}
if self.rx.is_some(){return;}
let mut rows=self.list["items"].as_array().cloned().unwrap_or_default();
if rows.is_empty()&&self.mode==2{if self.list["items"].is_array(){ui.label("Здесь появятся темы, которые ты добавишь в избранное.");}return}
if rows.is_empty()&&!self.profile.is_empty(){ui.weak("У автора пока нет тем.");return}
if rows.is_empty()&&self.page==0{
if self.list["items"].is_array(){ui.label("Публикаций пока нет. Стань первым автором!");}
ui.strong("Стартовая коллекция · доступна офлайн");
for (i,title,fx) in [(3,"Тихая бухта","rain"),(4,"Звёздная ночь","stars"),(0,"Северное сияние","snow")]{
rows.push(json!({"title":title,"author":"Спектр","id":format!("local-{i}"),"look":{"theme":i,"effects":[fx],"pointer_motion":true,"animate_desktop":true,"animate_bar":true}}));}
}
for (rank,row) in rows.into_iter().enumerate(){
let id=txt(&row["id"]);let title=txt(&row["title"]);let author=txt(&row["author"]);
if !format!("{title} {author}").to_lowercase().contains(&self.query.to_lowercase()){continue}
let Ok(mut v)=workshop::clean(&row["look"])else{continue};
ui.push_id(id,|ui|{ui.group(|ui|{ui.horizontal(|ui|{
self.preview(ui,&v);ui.vertical(|ui|{
ui.horizontal_wrapped(|ui|{
if self.mode==1 {ui.colored_label(MINT,format!("№ {}",self.page*24+rank+1));}
ui.strong(title);
if row["pid"].is_string(){portrait(ui,row["avatar"].as_u64().unwrap_or(0)as usize,23.);if ui.link(author).clicked(){self.show_author(txt(&row["pid"]))}}else{ui.weak(author);}});
if row["downloads"].is_number(){ui.horizontal_wrapped(|ui|{
ui.weak(format!("Скачиваний: {}",row["downloads"]));
if ui.link(format!("Комментарии · {}",row["comments"])).clicked()&&id.len()==36&&id.bytes().all(|b|b.is_ascii_hexdigit()||b==b'-'){
self.discussion=id.into();self.comments=Value::Null;self.cp=0;self.comment.clear();self.msg.clear();self.refresh()
}
});}
ui.horizontal_wrapped(|ui|{
if id.len()==36&&id.bytes().all(|b|b.is_ascii_hexdigit()||b==b'-'){
let liked=row["liked"]==1;let fav=row["favorite"]==1;
for (kind,active,label) in [
("like",liked,format!("{}  {}",if liked{"Нравится"}else{"Лайк"},row["likes"].as_u64().unwrap_or(0))),
("favorite",fav,if fav{"В избранном"}else{"В избранное"}.to_owned())]{
if ui.selectable_label(active,RichText::new(label).color(if active{MINT}else{Color32::WHITE})).on_hover_text(match (kind,active){("like",true)=>"Убрать лайк",("like",false)=>"Поставить лайк",(_,true)=>"Убрать из избранного",_=>"Сохранить в избранное"}).clicked(){
self.send(if active{"DELETE"}else{"PUT"},format!("theme/{id}/{kind}"),Value::Null);
}}
}
if self.saved.contains(id){
if ui.button("Применить").clicked(){for k in ["match_taskbar_icons","desktop_live","cosmic_art"]{v[k]=s[k].clone()}apply=Some(v.clone());}
}else if ui.button("Скачать").clicked(){match workshop::store(&v){Ok(file)=>{self.saved.insert(id.into());self.msg=format!("Сохранено · {file}");if id.len()==36&&id.bytes().all(|b|b.is_ascii_hexdigit()||b==b'-'){self.send("POST",format!("theme/{id}/download"),json!({}));}},Err(e)=>self.msg=e}}
if row["mine"]==1{
if self.remove==id{
if ui.button("Да, удалить").clicked()&&id.len()==36&&id.bytes().all(|b|b.is_ascii_hexdigit()||b==b'-'){self.send("DELETE",format!("theme/{id}"),Value::Null)}
if ui.button("Отмена").clicked(){self.remove.clear()}
}else if ui.button("Снять с публикации").clicked(){self.remove=id.into()}
}
});});});});});
}
ui.horizontal(|ui|{
if ui.add_enabled(self.page>0,Button::new("Назад")).clicked(){self.page-=1;self.refresh()}
ui.label(format!("Страница {}",self.page+1));
if ui.add_enabled(self.list["more"]==true,Button::new("Далее")).clicked(){self.page+=1;self.refresh()}
});
});
        apply
    }
}
