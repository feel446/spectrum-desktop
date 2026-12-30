use super::*;
use std::sync::mpsc::{channel, Receiver};
use windows::Win32::{
    Media::Audio::{
        eMultimedia, eRender, Endpoints::IAudioEndpointVolume, IMMDeviceEnumerator,
        MMDeviceEnumerator,
    },
    System::Com::{CoCreateInstance, CLSCTX_ALL},
};
use windows_sys::Win32::System::Power::*;
fn volume() -> windows::core::Result<(i32, bool)> {
    unsafe {
        let dev: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        let v: IAudioEndpointVolume = dev
            .GetDefaultAudioEndpoint(eRender, eMultimedia)?
            .Activate(CLSCTX_ALL, None)?;
        Ok((
            (v.GetMasterVolumeLevelScalar()? * 100.).round() as i32,
            v.GetMute()?.as_bool(),
        ))
    }
}
#[derive(Default)]
pub struct Island {
    rx: Option<Receiver<(String, i32)>>,
    event: Option<(Instant, String, i32)>,
}
impl Island {
    pub fn start(c: &Value) -> Self {
        if c["island"] != true {
            return Self::default();
        }
        let (tx, rx) = channel();
        let music = c["island_music"] != false;
        let power = c["island_power"] != false;
        let audio = c["island_volume"] != false;
        std::thread::spawn(move || {
            let _com = icon_editor::init();
            let mut previous = None;
            let mut battery = None;
            let mut title = String::new();
            for n in 0u64.. {
                if n % 6 == 0 {
                    if tx.send((String::new(), -1)).is_err() {
                        break;
                    }
                    if music {
                        if let Ok((song, artist, playing)) = media::info() {
                            if playing && !song.is_empty() && song != title {
                                title = song.clone();
                                let _ = tx.send((
                                    if artist.is_empty() {
                                        song
                                    } else {
                                        format!("{artist} · {song}")
                                    },
                                    -1,
                                ));
                            }
                        }
                    }
                    if power {
                        unsafe {
                            let mut v: SYSTEM_POWER_STATUS = std::mem::zeroed();
                            if GetSystemPowerStatus(&mut v) != 0 && v.BatteryLifePercent <= 100 {
                                let state = (v.ACLineStatus, v.BatteryLifePercent <= 20);
                                if battery.is_some_and(|b| b != state) {
                                    let _ = tx.send((
                                        if state.0 == 1 {
                                            "Питание подключено"
                                        } else if state.1 {
                                            "Низкий заряд"
                                        } else {
                                            "Питание от батареи"
                                        }
                                        .into(),
                                        v.BatteryLifePercent as i32,
                                    ));
                                }
                                battery = Some(state);
                            }
                        }
                    }
                }
                if audio {
                    if let Ok(v) = volume() {
                        if previous.is_some_and(|prev| prev != v) {
                            let _ = tx.send((
                                if v.1 {
                                    "Звук выключен"
                                } else {
                                    "Громкость"
                                }
                                .into(),
                                if v.1 { 0 } else { v.0 },
                            ));
                        }
                        previous = Some(v);
                    }
                }
                std::thread::sleep(Duration::from_millis(220));
            }
        });
        Self {
            rx: Some(rx),
            event: Some((
                Instant::now(),
                format!("Спектр · {}", themes::THEMES[themes::index(c)].0),
                -1,
            )),
        }
    }
    pub fn paint(&mut self, p: &Painter, r: Rect, c: &Value, visible: bool) -> bool {
        let Some(rx) = &self.rx else { return false };
        for (s, n) in rx.try_iter() {
            if !s.is_empty() {
                self.event = Some((Instant::now(), s, n))
            }
        }
        let Some((at, text, value)) = &self.event else {
            return false;
        };
        let t = at.elapsed().as_secs_f32();
        let span = c["island_time"].as_f64().unwrap_or(3.) as f32;
        if !visible || t >= span {
            return false;
        }
        let ease = 1. - (1. - (t.min(span - t) * 5.).clamp(0., 1.)).powi(3);
        let w = 330_f32.min(r.width() - 16.);
        let x = if c["island_right"] == true {
            r.right() - w / 2. - 16.
        } else {
            r.center().x
        };
        let rect = Rect::from_center_size(pos2(x, 40. - (1. - ease) * 82.), vec2(w, 54.));
        p.rect_filled(rect, 27, Color32::from_black_alpha(230));
        let ink = themes::color(themes::THEMES[themes::index(c)].4);
        p.circle_filled(rect.left_center() + vec2(22., 0.), 5., ink);
        let mut label = text.chars().take(30).collect::<String>();
        if label.len() < text.len() {
            label.push('…')
        }
        if *value >= 0 {
            label.push_str(&format!("   {value}%"));
            let start = rect.left_bottom() + vec2(36., -11.);
            for (f, color) in [(1., Color32::DARK_GRAY), (*value as f32 / 100., ink)] {
                p.rect_filled(
                    Rect::from_min_size(start, vec2((w - 72.) * f, 3.)),
                    2,
                    color,
                );
            }
        }
        p.with_clip_rect(rect.shrink(5.)).text(
            rect.center() + vec2(5., if *value >= 0 { -4. } else { 0. }),
            Align2::CENTER_CENTER,
            label,
            FontId::proportional(15.),
            Color32::WHITE,
        );
        true
    }
}
