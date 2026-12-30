use super::*;
use std::sync::{Arc, Mutex};
use windows::{
    Media::Control::{
        GlobalSystemMediaTransportControlsSessionManager as Manager,
        GlobalSystemMediaTransportControlsSessionPlaybackStatus as Status,
    },
    Win32::{
        Media::Audio::{
            eMultimedia, eRender, Endpoints::IAudioMeterInformation, IMMDeviceEnumerator,
            MMDeviceEnumerator,
        },
        System::Com::{CoCreateInstance, CLSCTX_ALL},
    },
};
fn session(
) -> windows::core::Result<windows::Media::Control::GlobalSystemMediaTransportControlsSession> {
    Manager::RequestAsync()?.get()?.GetCurrentSession()
}
pub fn action(id: u32) -> Result<(), String> {
    let _com = icon_editor::init();
    let s = session().map_err(|_| "Нет активного плеера Windows")?;
    let result = match id {
        920 => s.TrySkipPreviousAsync(),
        921 => s.TryTogglePlayPauseAsync(),
        _ => s.TrySkipNextAsync(),
    };
    if result.and_then(|v| v.get()).unwrap_or(false) {
        Ok(())
    } else {
        Err("Плеер не поддерживает эту команду".into())
    }
}
pub fn info() -> windows::core::Result<(String, String, bool)> {
    let s = session()?;
    let data = s.TryGetMediaPropertiesAsync()?.get()?;
    Ok((
        data.Title()?.to_string(),
        data.Artist()?.to_string(),
        s.GetPlaybackInfo()?.PlaybackStatus()? == Status::Playing,
    ))
}
fn endpoint() -> windows::core::Result<IAudioMeterInformation> {
    unsafe {
        let dev: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        dev.GetDefaultAudioEndpoint(eRender, eMultimedia)?
            .Activate(CLSCTX_ALL, None)
    }
}
#[derive(Default)]
pub struct Player {
    info: Arc<Mutex<(String, String, bool)>>,
    started: bool,
    history: [f32; 28],
    meter: Option<IAudioMeterInformation>,
    last: Option<Instant>,
    com: Option<icon_editor::Init>,
}
impl Player {
    pub fn draw(&mut self, p: &Painter, r: Rect, scale: f32, accent: Color32) {
        if !self.started {
            self.started = true;
            let weak = Arc::downgrade(&self.info);
            std::thread::spawn(move || {
                let _com = icon_editor::init();
                while let Some(state) = weak.upgrade() {
                    let current = info()
                        .unwrap_or_else(|_| ("Нет активного плеера".into(), String::new(), false));
                    if let Ok(mut lock) = state.lock() {
                        *lock = current;
                    }
                    drop(state);
                    std::thread::sleep(Duration::from_secs(2));
                }
            });
        }
        if self.last.is_none_or(|t| t.elapsed().as_secs() > 5) {
            self.last = Some(Instant::now());
            self.com.get_or_insert_with(icon_editor::init);
            self.meter = endpoint().ok();
        }
        let peak = self
            .meter
            .as_ref()
            .and_then(|v| unsafe { v.GetPeakValue().ok() })
            .unwrap_or_default();
        self.history.rotate_left(1);
        self.history[27] = peak.sqrt().min(1.);
        let pos = |x, y| r.min + vec2(x, y) * scale;
        let (title, artist, playing) = self.info.lock().unwrap().clone();
        let p = p.with_clip_rect(r.shrink(5.));
        for (y, size, line, c) in [
            (21., 15., title, Color32::WHITE),
            (42., 12., artist, accent),
        ] {
            let mut job = eframe::egui::text::LayoutJob::simple(
                line,
                FontId::proportional(size * scale),
                c,
                194. * scale,
            );
            job.wrap.max_rows = 1;
            p.galley(pos(15., y - 9.), p.layout_job(job), c);
        }
        for (n, v) in self.history.iter().enumerate() {
            let x = 16. + n as f32 * 7.;
            p.line_segment(
                [pos(x, 80.), pos(x, 78. - v * 23.)],
                (
                    4. * scale,
                    if playing || peak > 0. {
                        accent
                    } else {
                        Color32::GRAY
                    },
                ),
            );
        }
    }
}
