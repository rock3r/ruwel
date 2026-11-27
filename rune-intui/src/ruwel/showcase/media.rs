//! The showcase's Media page: animated GIF and animated WebP (`rune::ImageCache`, decoded via
//! WebCodecs `ImageDecoder` on the web and native decoders on desktop), plus hardware/OS video
//! playback and progressive thumbnail extraction (`rune::Player`, `rune::Thumbnails`, `El::video`),
//! driven by runtime-loaded GStreamer 1.x on Linux and `HTMLVideoElement` + WebGPU on the web.
use crate::ruwel::button::button_tx;
use crate::ruwel::{
    ButtonKind, HasIx, Icons, Theme, checkbox, group_header, interactive, segmented_control,
};
use rune::{
    El, Image, ImageCache, Key, KeyEvent, MediaSource, Player, PlayerState, SurfaceFit,
    ThumbnailPrecision, Thumbnails, Tx, Waker, col, el, row, text,
};
use std::sync::OnceLock;
use std::time::Duration;

pub const ANIM_GIF: &[u8] = include_bytes!("media/anim_colors.gif");
pub const ANIM_WEBP: &[u8] = include_bytes!("media/anim_colors.webp");
const SAMPLE_MP4: &[u8] = include_bytes!("media/colors_30fps_h264.mp4");

const THUMB_TIMES: [f64; 4] = [0.15, 0.65, 1.15, 1.65];
const THUMB_KEYS: [&str; 4] = [
    "sc_media_thumb_0",
    "sc_media_thumb_1",
    "sc_media_thumb_2",
    "sc_media_thumb_3",
];
const SEEK_BUTTONS: [(&str, &str, f64); 4] = [
    ("sc_media_seek_0", "0.15s", 0.15),
    ("sc_media_seek_1", "0.75s", 0.75),
    ("sc_media_seek_2", "1.25s", 1.25),
    ("sc_media_seek_3", "1.75s", 1.75),
];
const RATES: [f32; 3] = [0.5, 1.0, 2.0];
const RATE_SEGMENTS: [(&str, &str); 3] = [
    ("sc_media_rate_half", "0.5×"),
    ("sc_media_rate_1x", "1×"),
    ("sc_media_rate_2x", "2×"),
];

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen::prelude::wasm_bindgen(
    inline_js = "export function ruwelMp4BlobUrl(bytes) { return URL.createObjectURL(new Blob([bytes], { type: 'video/mp4' })); }"
)]
extern "C" {
    #[wasm_bindgen(js_name = ruwelMp4BlobUrl)]
    fn mp4_blob_url(bytes: &[u8]) -> String;
}

/// A `MediaSource` pointing at the embedded 2-second 30 fps H.264 sample clip.
#[cfg(target_arch = "wasm32")]
pub fn video_source() -> MediaSource {
    static URL: OnceLock<String> = OnceLock::new();
    MediaSource::from(URL.get_or_init(|| mp4_blob_url(SAMPLE_MP4)).as_str())
}

/// A `MediaSource` pointing at the embedded 2-second 30 fps H.264 sample clip on disk.
#[cfg(not(target_arch = "wasm32"))]
pub fn video_source() -> MediaSource {
    use std::sync::atomic::{AtomicU64, Ordering};
    static PATH: OnceLock<std::path::PathBuf> = OnceLock::new();
    static SEQ: AtomicU64 = AtomicU64::new(0);
    let path = PATH.get_or_init(|| {
        let dir = std::env::temp_dir();
        let final_path = dir.join(format!("ruwel-showcase-colors-30fps-{}.mp4", SAMPLE_MP4.len()));
        if std::fs::metadata(&final_path).is_ok_and(|m| m.len() == SAMPLE_MP4.len() as u64) {
            return final_path;
        }
        let n = SEQ.fetch_add(1, Ordering::Relaxed);
        let tmp = dir.join(format!("ruwel-showcase-colors-{}-{n}.mp4.tmp", std::process::id()));
        if std::fs::write(&tmp, SAMPLE_MP4).is_ok() && std::fs::rename(&tmp, &final_path).is_err() {
            let _ = std::fs::remove_file(&tmp);
        }
        final_path
    });
    MediaSource::from(path.as_path())
}

/// Live media state for the showcase's Media page. Created lazily when the page opens so other
/// showcase sections and layout tests never spawn background media decoders.
pub struct MediaState {
    pub images: ImageCache,
    pub gif: Image,
    pub webp: Image,
    pub player: Player,
    pub thumbs: Thumbnails,
    pub rate_idx: usize,
    last_time: f64,
    last_presented: Option<f64>,
    last_seeking: bool,
    last_state_tag: u8,
    last_thumbs_done: usize,
    last_gif_ready: bool,
    last_webp_ready: bool,
}

fn state_tag(state: &PlayerState) -> u8 {
    match state {
        PlayerState::Loading => 0,
        PlayerState::Ready => 1,
        PlayerState::Playing => 2,
        PlayerState::Ended => 3,
        PlayerState::Failed(_) => 4,
        _ => 5,
    }
}

impl MediaState {
    pub fn new(waker: Waker) -> Self {
        let images = ImageCache::new(waker.clone());
        let gif = images.load(ANIM_GIF);
        let webp = images.load(ANIM_WEBP);
        let source = video_source();
        let player = Player::new(source.clone());
        player.set_looping(true);
        player.set_waker(waker.clone());
        let thumbs = Thumbnails::request(source)
            .times(THUMB_TIMES)
            .max_size(160)
            .precision(ThumbnailPrecision::Exact)
            .waker(waker)
            .start();
        #[cfg(not(target_arch = "wasm32"))]
        if std::env::args().any(|a| matches!(a.as_str(), "--snap" | "--video" | "--strip")) {
            let _ = gif.wait();
            let _ = webp.wait();
            thumbs.wait();
        }
        Self {
            images,
            gif,
            webp,
            player,
            thumbs,
            rate_idx: 1,
            last_time: -1.0,
            last_presented: None,
            last_seeking: false,
            last_state_tag: 255,
            last_thumbs_done: usize::MAX,
            last_gif_ready: false,
            last_webp_ready: false,
        }
    }

    /// Drives the playback readout and keeps the frame loop waking while video is playing or seeking.
    pub fn poll(&mut self, tx: &mut Tx) -> bool {
        let playing = self.player.is_playing();
        let seeking = self.player.is_seeking();
        if playing || seeking {
            tx.wake_after(Duration::from_millis(33));
        }
        let time = self.player.time();
        let presented = self.player.presented_time();
        let tag = state_tag(&self.player.state());
        let thumbs_done = self.thumbs.completed();
        let gif_ready = self.gif.is_ready();
        let webp_ready = self.webp.is_ready();
        let changed = (time - self.last_time).abs() > 1e-3
            || presented != self.last_presented
            || seeking != self.last_seeking
            || tag != self.last_state_tag
            || thumbs_done != self.last_thumbs_done
            || gif_ready != self.last_gif_ready
            || webp_ready != self.last_webp_ready;
        self.last_time = time;
        self.last_presented = presented;
        self.last_seeking = seeking;
        self.last_state_tag = tag;
        self.last_thumbs_done = thumbs_done;
        self.last_gif_ready = gif_ready;
        self.last_webp_ready = webp_ready;
        changed
    }
}

fn caption(t: &Theme, text_str: String) -> El {
    text(text_str).font(t.body()).rounded_lines().trim_lines().color(t.global_colors.text.info)
}

fn wake_poll(tx: &mut Tx) {
    tx.wake_after(Duration::ZERO);
}

fn animated_card(t: &Theme, key: &'static str, label: &'static str, title: &'static str, img: Option<&Image>) -> El {
    let placeholder = if t.is_dark { t.palette.gray(3) } else { t.palette.gray(12) };
    let mut preview = el()
        .key(key)
        .role("img")
        .label(label)
        .size(64.0, 64.0)
        .radius(4.0)
        .border(1.0, t.global_colors.borders.normal);
    if let Some(image) = img.filter(|i| i.is_ready() && i.error().is_none()) {
        preview = preview.pixels_fit(image.pixels(), SurfaceFit::Fit);
    } else {
        preview = preview.fill(placeholder);
    }
    let detail = match img {
        Some(i) => {
            if let Some(err) = i.error() {
                format!("Error: {}", err.0)
            } else {
                match i.size() {
                    Some([w, h]) => format!("{w}×{h} · 4 frames"),
                    None => "Decoding…".into(),
                }
            }
        }
        None => "128×128 · 4 frames".into(),
    };
    col()
        .w(210.0)
        .gap(4.0)
        .child(preview)
        .child(text(title).font(t.body()).rounded_lines().trim_lines().color(t.content_color))
        .child(caption(t, detail))
}

fn status_line(media: Option<&MediaState>) -> String {
    let Some(m) = media else {
        return "Paused · 0.00 / 2.00 s · 320×240 · 0/4 thumbs".into();
    };
    let state = match m.player.state() {
        PlayerState::Loading => "Loading".into(),
        PlayerState::Ready => "Paused".into(),
        PlayerState::Playing => "Playing".into(),
        PlayerState::Ended => "Ended".into(),
        PlayerState::Failed(err) => format!("Failed ({err})"),
        _ => "Idle".into(),
    };
    let time = m.player.time();
    let dur = m.player.duration().filter(|d| *d > 0.0).unwrap_or(2.0);
    let size = match m.player.natural_size() {
        Some((w, h)) => format!("{w}×{h}"),
        None => "320×240".into(),
    };
    let thumbs = m.thumbs.completed();
    let mut parts = vec![state, format!("{time:.2} / {dur:.2} s"), size];
    if let Some(pts) = m.player.presented_time() {
        parts.push(format!("pts {pts:.3}s"));
    }
    if let Some(fd) = m.player.frame_duration().filter(|d| *d > 0.0) {
        parts.push(format!("{:.0} fps", 1.0 / fd));
    }
    parts.push(format!("{thumbs}/4 thumbs"));
    parts.join(" · ")
}

/// The Media showcase page.
pub fn page<S: HasIx>(
    s: &S,
    media: Option<&MediaState>,
    t: &Theme,
    icons: &Icons,
    scale: f32,
    get: fn(&mut S) -> Option<&mut MediaState>,
) -> El {
    let placeholder = if t.is_dark { t.palette.gray(3) } else { t.palette.gray(12) };
    let playing = media.is_some_and(|m| m.player.is_playing());
    let muted = media.is_none_or(|m| m.player.muted());
    let looping = media.is_none_or(|m| m.player.looping());
    let rate_idx = media.map_or(1, |m| m.rate_idx);

    let anim_row = row()
        .gap(16.0)
        .child(animated_card(t, "sc_media_gif", "Animated GIF", "Animated GIF", media.map(|m| &m.gif)))
        .child(animated_card(t, "sc_media_webp", "Animated WebP", "Animated WebP", media.map(|m| &m.webp)));

    let mut video_box = el()
        .key("sc_media_video")
        .role("img")
        .label("Video player")
        .size(280.0, 210.0)
        .radius(4.0)
        .border(1.0, t.global_colors.borders.normal);
    if let Some(m) = media {
        video_box = video_box.video(&m.player, SurfaceFit::Fit);
    } else {
        video_box = video_box.fill(placeholder);
    }

    let strip = row()
        .key("sc_media_strip")
        .role("group")
        .label("Video filmstrip")
        .gap(4.0)
        .children(THUMB_TIMES.iter().enumerate().map(|(i, &seek_t)| {
            let key = THUMB_KEYS[i];
            let st = s.ix().state(key, true);
            let border_color = if st.focused {
                t.global_colors.outlines.focused
            } else if st.hovered {
                t.global_colors.borders.normal
            } else {
                t.global_colors.borders.disabled
            };
            let mut tile = el()
                .key(key)
                .role("button")
                .label(format!("Seek to {seek_t:.2} s"))
                .focusable(true)
                .no_focus_ring()
                .size(67.0, 50.0)
                .radius(3.0)
                .border(1.0, border_color)
                .on_press_tx(move |s: &mut S, tx| {
                    tx.instant();
                    if let Some(m) = get(s) {
                        m.player.seek(seek_t);
                        wake_poll(tx);
                    }
                })
                .on_key(move |s: &mut S, e: &KeyEvent, tx| {
                    if matches!(e.key, Key::Enter) || matches!(&e.key, Key::Text(t) if t == " ") {
                        tx.instant();
                        if let Some(m) = get(s) {
                            m.player.seek(seek_t);
                            wake_poll(tx);
                        }
                        true
                    } else {
                        false
                    }
                });
            if let Some(thumb) = media.and_then(|m| m.thumbs.frame(i)).filter(|f| f.is_ready()) {
                tile = tile.pixels_fit(thumb.pixels(), SurfaceFit::Fill);
            } else {
                tile = tile.fill(placeholder);
            }
            interactive::<S>(tile, key, true)
        }));

    let transport = row()
        .gap(8.0)
        .center_y()
        .child(button_tx(
            s,
            t,
            "sc_media_play",
            if playing { "Pause" } else { "Play" },
            ButtonKind::Default,
            true,
            move |s: &mut S, tx| {
                if let Some(m) = get(s) {
                    if m.player.is_playing() {
                        m.player.pause();
                    } else {
                        m.player.play();
                    }
                    wake_poll(tx);
                }
            },
        ))
        .child(button_tx(
            s,
            t,
            "sc_media_mute",
            if muted { "Unmute" } else { "Mute" },
            ButtonKind::Outlined,
            true,
            move |s: &mut S, tx| {
                if let Some(m) = get(s) {
                    m.player.set_muted(!m.player.muted());
                    wake_poll(tx);
                }
            },
        ))
        .child(button_tx(
            s,
            t,
            "sc_media_step_back",
            "-1f",
            ButtonKind::SlimOutlined,
            true,
            move |s: &mut S, tx| {
                if let Some(m) = get(s) {
                    m.player.step(-1);
                    wake_poll(tx);
                }
            },
        ))
        .child(button_tx(
            s,
            t,
            "sc_media_step_fwd",
            "+1f",
            ButtonKind::SlimOutlined,
            true,
            move |s: &mut S, tx| {
                if let Some(m) = get(s) {
                    m.player.step(1);
                    wake_poll(tx);
                }
            },
        ))
        .child(checkbox(
            s,
            t,
            icons,
            scale,
            "sc_media_loop",
            "Loop",
            looping,
            true,
            move |s: &mut S| {
                if let Some(m) = get(s) {
                    m.player.set_looping(!m.player.looping());
                }
            },
        ));

    let seeks = row().gap(8.0).center_y().children(SEEK_BUTTONS.into_iter().map(|(key, label, target)| {
        button_tx(s, t, key, label, ButtonKind::SlimOutlined, true, move |s: &mut S, tx| {
            if let Some(m) = get(s) {
                m.player.seek(target);
                wake_poll(tx);
            }
        })
    }));

    let rate_row = row()
        .gap(8.0)
        .center_y()
        .child(segmented_control(
            s,
            t,
            "sc_media_rate",
            &RATE_SEGMENTS,
            rate_idx,
            true,
            move |s: &mut S, idx| {
                if let Some(m) = get(s) {
                    m.rate_idx = idx;
                    m.player.set_rate(RATES[idx]);
                }
            },
        ))
        .child(caption(t, "Playback rate".into()));

    col()
        .gap(12.0)
        .child(group_header(t, "Animated images", true, None, None).w(460.0))
        .child(anim_row)
        .child(caption(t, "Both animate at 150 ms/frame using Rune's image cache.".into()).wrap().w(460.0))
        .child(group_header(t, "Video playback and thumbnails", true, None, None).w(460.0))
        .child(video_box)
        .child(strip)
        .child(transport)
        .child(seeks)
        .child(rate_row)
        .child(caption(t, status_line(media)).key("sc_media_status").wrap().w(460.0))
}
