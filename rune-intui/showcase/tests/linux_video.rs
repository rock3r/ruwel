//! End-to-end Linux GPU pixel verification and performance benchmarks for runtime-loaded
//! GStreamer 1.x video playback, audio probing, rotation handling, frame stepping and thumbnail
//! extraction. Windows Media Foundation decoding differences on `rgbw.mp4` and `quadrants-rot90.mp4`
//! are tracked separately in #679.
#![cfg(target_os = "linux")]

use rune::render::{Gpu, OFFSCREEN_FORMAT, Offscreen, Renderer};
use rune::{
    Color, Cx, El, Env, MediaSource, Player, PlayerState, Runtime, SurfaceFit, ThumbnailPrecision,
    Thumbnails, el, row,
};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

fn is_missing_gstreamer_codec(msg: &str) -> bool {
    let lower = msg.to_ascii_lowercase();
    lower.contains("missing a plug-in")
        || lower.contains("missing a plugin")
        || lower.contains("no decoder available")
        || lower.contains("is not installed")
}

fn skip_if_missing_codec(test_name: &str, err: &str) -> bool {
    if is_missing_gstreamer_codec(err) {
        eprintln!(
            "SKIPPED ({test_name}): {err} — install gstreamer1.0-libav (or a working VA-API H.264 decoder) to run Linux H.264 GPU tests"
        );
        true
    } else {
        false
    }
}

fn rune_fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../vendor/rune/crates/rune/tests/fixtures")
        .join(name)
}

fn render_rt<S: 'static>(gpu: &Gpu, rt: &mut Runtime<S>) -> (u32, u32, Vec<u8>) {
    let w = (rt.viewport.0 * rt.env.scale).round() as u32;
    let h = (rt.viewport.1 * rt.env.scale).round() as u32;
    let format = if rt.srgb_blend() {
        OFFSCREEN_FORMAT.remove_srgb_suffix()
    } else {
        OFFSCREEN_FORMAT
    };
    let mut renderer = Renderer::new(&gpu.device, format);
    renderer.set_srgb_blend(rt.srgb_blend());
    let target = Offscreen::with_format(&gpu.device, w, h, format);
    renderer.upload_images(&gpu.device, &gpu.queue, &mut rt.images);
    renderer.set_spatial_nodes(rt.spatial_nodes());
    renderer.prepare(&gpu.device, &gpu.queue, &mut rt.text.atlas, &rt.instances, (w, h));
    renderer.prepare_surfaces(&gpu.device, &gpu.queue, &rt.surfaces, (w, h));
    let mut enc = gpu.device.create_command_encoder(&Default::default());
    renderer.draw(&mut enc, &target.view, rt.clear_color());
    target.copy(&mut enc);
    renderer.submit(&gpu.queue, enc);
    (w, h, target.read(&gpu.device))
}

fn pixel_at(rgba: &[u8], w: u32, x: u32, y: u32) -> [u8; 4] {
    let i = ((y * w + x) * 4) as usize;
    [rgba[i], rgba[i + 1], rgba[i + 2], rgba[i + 3]]
}

fn avg_rgb_rect(rgba: &[u8], w: u32, x0: u32, y0: u32, rw: u32, rh: u32) -> [u8; 3] {
    let (mut r, mut g, mut b, mut n) = (0u64, 0u64, 0u64, 0u64);
    for y in y0..y0 + rh {
        for x in x0..x0 + rw {
            let p = pixel_at(rgba, w, x, y);
            r += u64::from(p[0]);
            g += u64::from(p[1]);
            b += u64::from(p[2]);
            n += 1;
        }
    }
    [(r / n) as u8, (g / n) as u8, (b / n) as u8]
}

fn assert_rgb_close(got: [u8; 3], want: [u8; 3], tol: u8, label: &str) {
    for c in 0..3 {
        assert!(
            got[c].abs_diff(want[c]) <= tol,
            "{label}: got RGB {got:?}, expected {want:?} (tol {tol})"
        );
    }
}

#[test]
fn video_renders_exact_rgbw_frames_on_gpu_with_overlay_and_frame_stepping() {
    let gpu = Gpu::headless();
    let player = Player::new(MediaSource::from(rune_fixture("rgbw.mp4")));
    player.set_looping(true);
    player.play();

    fn view(p: &Player, _: &mut Cx<Player>) -> El {
        el().w(160.0)
            .h(90.0)
            .fill(Color::BLACK)
            .video(p, SurfaceFit::Fit)
            .border(2.0, Color::WHITE)
    }

    let mut rt = Runtime::new(player.clone(), view, (160.0, 90.0), Env::new(false, 1.0));
    let expected = [
        (0.10, [255, 0, 0], "Red at 0.10s"),
        (0.35, [0, 255, 0], "Green at 0.35s"),
        (0.60, [0, 0, 255], "Blue at 0.60s"),
        (0.85, [255, 255, 255], "White at 0.85s"),
    ];
    let mut prev_t = 0.0;
    for (t, want, label) in expected {
        rt.frame(t - prev_t);
        prev_t = t;
        if let PlayerState::Failed(msg) = player.state() {
            if skip_if_missing_codec("video_renders_exact_rgbw_frames_on_gpu_with_overlay_and_frame_stepping", &msg) {
                return;
            }
            panic!("video playback failed unexpectedly: {msg}");
        }
        let (w, _, rgba) = render_rt(&gpu, &mut rt);
        let center = avg_rgb_rect(&rgba, w, 50, 25, 60, 40);
        assert_rgb_close(center, want, 28, label);
        // White 2 px border paints over the video surface (painter order check).
        assert_rgb_close(
            [rgba[0], rgba[1], rgba[2]],
            [255, 255, 255],
            4,
            "border over video",
        );
    }

    // Pause, exact seek to Blue (0.50s), and single-frame step forward/back.
    player.pause();
    player.seek(0.50);
    rt.frame(0.0);
    let pts0 = player.presented_time().expect("presented_time after seek");
    assert!((pts0 - 0.50).abs() < 0.05, "expected ~0.50s, got {pts0}");
    let fd = player.frame_duration().expect("frame_duration on 4fps MP4");
    assert!((fd - 0.25).abs() < 0.02, "expected ~0.25s fd, got {fd}");
    let (w, _, rgba_b) = render_rt(&gpu, &mut rt);
    assert_rgb_close(avg_rgb_rect(&rgba_b, w, 50, 25, 60, 40), [0, 0, 255], 28, "seek Blue");

    player.step(1);
    rt.frame(0.0);
    let pts1 = player.presented_time().expect("presented_time after step(+1)");
    assert!((pts1 - 0.75).abs() < 0.05, "step(+1) moved {pts0:.4} -> {pts1:.4}");
    let (w, _, rgba_w) = render_rt(&gpu, &mut rt);
    assert_rgb_close(avg_rgb_rect(&rgba_w, w, 50, 25, 60, 40), [255, 255, 255], 28, "step(+1) White");

    player.step(-1);
    rt.frame(0.0);
    let pts2 = player.presented_time().expect("presented_time after step(-1)");
    assert!((pts2 - pts0).abs() < 0.02, "step(-1) returned {pts1:.4} -> {pts2:.4}");
    let (w, _, rgba_b2) = render_rt(&gpu, &mut rt);
    assert_rgb_close(avg_rgb_rect(&rgba_b2, w, 50, 25, 60, 40), [0, 0, 255], 28, "step(-1) Blue");
}

/// The thumbnails of a clip filmed upright are upright. The player's picture is not, see the next test.
#[test]
fn thumbnails_of_a_rotated_video_are_upright() {
    let strip = Thumbnails::request(MediaSource::from(rune_fixture("quadrants-rot90.mp4"))).times([0.10]).start();
    strip.wait();
    let frame = &strip.frames()[0];
    if let Some(err) = frame.error() {
        if skip_if_missing_codec("thumbnails_of_a_rotated_video_are_upright", err) { return; }
        panic!("rotated thumbnail failed unexpectedly: {err}");
    }
    assert_eq!(frame.size(), Some((32, 64)));
}

#[test]
#[ignore = "Rune's player ignores a clip's rotation on Linux (anomalyco/rune#13859)"]
fn rotated_video_renders_upright_on_gpu() {
    let gpu = Gpu::headless();
    let player = Player::new(MediaSource::from(rune_fixture("quadrants-rot90.mp4")));
    player.seek(0.10);

    fn view(p: &Player, _: &mut Cx<Player>) -> El {
        el().w(64.0).h(128.0).fill(Color::BLACK).video(p, SurfaceFit::Fit)
    }

    let mut rt = Runtime::new(player.clone(), view, (64.0, 128.0), Env::new(false, 1.0));
    rt.frame(0.0);
    if let PlayerState::Failed(msg) = player.state() {
        if skip_if_missing_codec("rotated_video_renders_upright_on_gpu", &msg) {
            return;
        }
        panic!("rotated video failed unexpectedly: {msg}");
    }
    assert_eq!(player.natural_size(), Some((32, 64)), "portrait upright dimensions after rotate=90");
    let (w, _, rgba) = render_rt(&gpu, &mut rt);
    let quadrants = [(0u32, 0u32), (1, 0), (0, 1), (1, 1)].map(|(qx, qy)| {
        avg_rgb_rect(&rgba, w, qx * 32 + 8, qy * 64 + 16, 16, 32)
    });
    for i in 0..4 {
        for j in (i + 1)..4 {
            let diff = (0..3).map(|c| quadrants[i][c].abs_diff(quadrants[j][c])).max().unwrap();
            assert!(diff > 50, "quadrants {i} and {j} must be distinct: {quadrants:?}");
        }
    }
}

#[test]
fn thumbnails_decode_exact_and_keyframe_rgbw_on_gpu() {
    let gpu = Gpu::headless();
    let source = MediaSource::from(rune_fixture("rgbw.mp4"));
    let times = [0.10, 0.35, 0.60, 0.85];
    let want = [
        [255, 0, 0],
        [0, 255, 0],
        [0, 0, 255],
        [255, 255, 255],
    ];

    for precision in [ThumbnailPrecision::Exact, ThumbnailPrecision::NearestKeyframe] {
        let strip = Thumbnails::request(source.clone())
            .times(times)
            .max_size(64)
            .precision(precision)
            .start();
        strip.wait();
        assert!(strip.is_done());
        assert_eq!(strip.completed(), 4);
        if let Some(err) = strip.frames().iter().find_map(|f| f.error())
            && skip_if_missing_codec("thumbnails_decode_exact_and_keyframe_rgbw_on_gpu", err)
        {
            return;
        }
        for (i, frame) in strip.frames().iter().enumerate() {
            assert!(frame.is_ready(), "{precision:?} thumb {i} error: {:?}", frame.error());
            assert_eq!(frame.size(), Some((64, 36)));
        }

        fn strip_view(s: &Thumbnails, _: &mut Cx<Thumbnails>) -> El {
            row().children(
                s.frames()
                    .iter()
                    .map(|f| el().size(40.0, 24.0).pixels_fit(f.pixels(), SurfaceFit::Fill)),
            )
        }
        let mut rt = Runtime::new(strip, strip_view, (160.0, 24.0), Env::new(false, 1.0));
        rt.frame(0.0);
        let (w, _, rgba) = render_rt(&gpu, &mut rt);
        for (i, expected_rgb) in want.iter().enumerate() {
            let got = avg_rgb_rect(&rgba, w, (i as u32) * 40 + 10, 6, 20, 12);
            if matches!(precision, ThumbnailPrecision::Exact) {
                assert_rgb_close(got, *expected_rgb, 28, &format!("exact thumb {i}"));
            }
        }
    }
}

#[test]
fn audio_only_wav_probes_cleanly_and_missing_file_fails() {
    let audio = Player::audio(MediaSource::from(rune_fixture("silence.wav")));
    audio.play();
    fn empty(_: &Player, _: &mut Cx<Player>) -> El { el().size(16.0, 16.0) }
    let mut rt = Runtime::new(audio.clone(), empty, (16.0, 16.0), Env::new(false, 1.0));
    let deadline = Instant::now() + Duration::from_secs(5);
    while matches!(audio.state(), PlayerState::Loading) && Instant::now() < deadline {
        rt.frame(0.0);
        std::thread::sleep(Duration::from_millis(10));
    }
    if let PlayerState::Failed(msg) = audio.state() {
        if skip_if_missing_codec("audio_only_wav_probes_cleanly_and_missing_file_fails", &msg) {
            return;
        }
        panic!("WAV audio probe failed unexpectedly: {msg}");
    }
    assert!(audio.is_audio());
    assert_eq!(audio.natural_size(), None);
    let dur = audio.duration().expect("WAV duration");
    assert!(dur > 0.1, "expected positive WAV duration, got {dur}");

    let missing = Player::new(MediaSource::from(rune_fixture("does_not_exist_999.mp4")));
    fn v(p: &Player, _: &mut Cx<Player>) -> El { el().size(32.0, 32.0).video(p, SurfaceFit::Fit) }
    let mut rt_bad = Runtime::new(missing.clone(), v, (32.0, 32.0), Env::new(false, 1.0));
    rt_bad.frame(0.0);
    match missing.state() {
        PlayerState::Failed(msg) => assert!(!msg.is_empty()),
        other => panic!("expected Failed for missing file, got {other:?}"),
    }
}

#[test]
fn showcase_media_page_renders_and_controls_work_in_both_themes() {
    use rune::col;
    use ruwel_showcase::media::MediaState;
    use ruwel::{HasIx, Icons, Ix, Theme};
    use std::sync::Arc;

    struct Host {
        ix: Ix,
        icons: Icons,
        media: Option<MediaState>,
        dark: bool,
    }
    impl HasIx for Host {
        fn ix(&self) -> &Ix { &self.ix }
        fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
    }
    fn host_view(s: &Host, cx: &mut Cx<Host>) -> El {
        let t = if s.dark { Theme::dark() } else { Theme::light() };
        col()
            .w_full()
            .h_full()
            .padding(16.0)
            .fill(t.global_colors.panel_background)
            .child(ruwel_showcase::media::page(
                s,
                s.media.as_ref(),
                &t,
                &s.icons,
                cx.env().scale,
                |s: &mut Host| s.media.as_mut(),
            ))
    }

    let gpu = Gpu::headless();
    let mut skipped_msg: Option<String> = None;
    for dark in [false, true] {
        let state = MediaState::new(Arc::new(|| {}));
        let _ = state.gif.wait();
        let _ = state.webp.wait();
        state.thumbs.wait();
        let host = Host {
            ix: Ix::default(),
            icons: Icons::new(Arc::new(|| {})).blocking(),
            media: Some(state),
            dark,
        };
        let mut rt = ruwel::fonts::runtime(host, host_view, (540.0, 680.0), Env::new(false, 1.0));
        rt.frame(0.0);
        if let PlayerState::Failed(msg) = rt.state.media.as_ref().unwrap().player.state() {
            // Re-run a frame so the view shows the error state, then verify the error panel,
            // install hint, thumbnail errors, and layout lint in both themes.
            rt.frame(1.0 / 60.0);
            assert!(
                rt.find("sc_media_video_error").is_some(),
                "Media page must display sc_media_video_error on codec failure (dark={dark})"
            );
            if !is_missing_gstreamer_codec(&msg) {
                panic!("showcase video failed unexpectedly: {msg}");
            }
            assert!(
                rt.find("sc_media_video_hint").is_some(),
                "Media page must display sc_media_video_hint on missing codec (dark={dark}, msg={msg})"
            );
            for (i, frame) in rt.state.media.as_ref().unwrap().thumbs.frames().iter().enumerate() {
                let err = frame.error().unwrap_or_else(|| {
                    panic!("expected thumbnail {i} to fail when H.264 decoder is missing")
                });
                assert!(
                    is_missing_gstreamer_codec(err),
                    "thumbnail {i} reported non-codec error when H.264 decoder is missing: {err}"
                );
            }
            let issues = ruwel::layout_lint::lint_runtime(&rt, (540.0, 680.0));
            assert!(
                issues.is_empty(),
                "layout lint issues on missing-codec Media page (dark={dark}): {issues:?}"
            );
            skipped_msg = Some(msg);
            continue;
        }
        // Click seek 1.25s (Blue), then render on GPU and confirm video surface draws Blue.
        let (sx, sy) = rt.find("sc_media_seek_2").expect("seek 1.25s button");
        rt.pointer_move(sx, sy);
        rt.pointer_down(sx, sy);
        rt.pointer_up(sx, sy);
        rt.frame(1.0 / 60.0);
        let vid_rect = rt
            .elements()
            .into_iter()
            .find(|e| e.key.as_deref() == Some("sc_media_video"))
            .expect("sc_media_video")
            .rect;
        let (w, _, rgba) = render_rt(&gpu, &mut rt);
        let got = avg_rgb_rect(
            &rgba,
            w,
            (vid_rect[0] + 60.0) as u32,
            (vid_rect[1] + 50.0) as u32,
            120,
            80,
        );
        assert_rgb_close(got, [0, 0, 255], 24, &format!("showcase seek 1.25s dark={dark}"));
    }
    if let Some(msg) = skipped_msg {
        let _ = skip_if_missing_codec("showcase_media_page_renders_and_controls_work_in_both_themes", &msg);
    }
}

#[test]
fn missing_gstreamer_codec_detector_distinguishes_missing_plugins_from_decode_errors() {
    assert!(is_missing_gstreamer_codec("Your GStreamer installation is missing a plug-in."));
    assert!(is_missing_gstreamer_codec("No decoder available for type 'video/x-h264'"));
    assert!(is_missing_gstreamer_codec("libgstreamer-1.0.so.0 is not installed (Linux video playback requires system GStreamer 1.x)"));
    assert!(!is_missing_gstreamer_codec("corrupt stream header"));
}

/// Extended Linux GStreamer benchmark suite over external scratch fixtures (30fps H.264, 60fps
/// H.264, 720p NV12 H.264, VP9 WebM, audio-only WAV, and missing-file handling).
#[test]
#[ignore = "extended benchmark using RUWEL_BENCH_MEDIA_DIR scratch fixtures"]
fn extended_linux_media_benchmarks() {
    let dir = PathBuf::from(
        std::env::var("RUWEL_BENCH_MEDIA_DIR").expect("set RUWEL_BENCH_MEDIA_DIR to scratch/media"),
    );
    let gpu = Gpu::headless();
    let mut results = serde_json::Map::new();

    // 1. VP9 WebM multi-codec verification (Red/Green/Blue/Yellow)
    {
        let vp9_path = dir.join("colors_30fps_vp9.webm");
        let t0 = Instant::now();
        let strip = Thumbnails::request(MediaSource::from(vp9_path.as_path()))
            .times([0.15, 0.65, 1.15, 1.65])
            .max_size(160)
            .precision(ThumbnailPrecision::Exact)
            .start();
        strip.wait();
        let vp9_thumb_ms = t0.elapsed().as_secs_f64() * 1000.0;
        assert_eq!(strip.completed(), 4);
        fn sv(s: &Thumbnails, _: &mut Cx<Thumbnails>) -> El {
            row().children(
                s.frames()
                    .iter()
                    .map(|f| el().size(40.0, 30.0).pixels_fit(f.pixels(), SurfaceFit::Fill)),
            )
        }
        let mut rt = Runtime::new(strip, sv, (160.0, 30.0), Env::new(false, 1.0));
        rt.frame(0.0);
        let (w, _, rgba) = render_rt(&gpu, &mut rt);
        let want = [[255, 0, 0], [0, 255, 0], [0, 0, 255], [255, 255, 0]];
        for (i, rgb) in want.iter().enumerate() {
            assert_rgb_close(
                avg_rgb_rect(&rgba, w, i as u32 * 40 + 10, 8, 20, 14),
                *rgb,
                28,
                &format!("vp9 thumb {i}"),
            );
        }
        results.insert(
            "vp9_webm_4_thumbs_ms".into(),
            serde_json::json!((vp9_thumb_ms * 10.0).round() / 10.0),
        );
    }

    // 2. 720p H.264 NV12 decode + GPU render throughput + memory footprint
    {
        let p720 = dir.join("bench_720p_30fps_h264.mp4");
        let t_open = Instant::now();
        let player = Player::new(MediaSource::from(p720.as_path()));
        player.play();
        fn v720(p: &Player, _: &mut Cx<Player>) -> El {
            el().w(640.0).h(360.0).video(p, SurfaceFit::Fit)
        }
        let mut rt = Runtime::new(player.clone(), v720, (640.0, 360.0), Env::new(false, 1.0));
        rt.frame(0.0);
        let first_frame_ms = t_open.elapsed().as_secs_f64() * 1000.0;
        assert_eq!(player.natural_size(), Some((1280, 720)));

        let format = OFFSCREEN_FORMAT;
        let mut renderer = Renderer::new(&gpu.device, format);
        let target = Offscreen::with_format(&gpu.device, 640, 360, format);
        renderer.set_spatial_nodes(rt.spatial_nodes());
        renderer.prepare(&gpu.device, &gpu.queue, &mut rt.text.atlas, &rt.instances, (640, 360));
        renderer.prepare_surfaces(&gpu.device, &gpu.queue, &rt.surfaces, (640, 360));
        let t_loop = Instant::now();
        let n_frames = 30usize;
        for _ in 0..n_frames {
            rt.frame(1.0 / 30.0);
            renderer.upload_images(&gpu.device, &gpu.queue, &mut rt.images);
            renderer.set_spatial_nodes(rt.spatial_nodes());
            renderer.prepare(&gpu.device, &gpu.queue, &mut rt.text.atlas, &rt.instances, (640, 360));
            renderer.prepare_surfaces(&gpu.device, &gpu.queue, &rt.surfaces, (640, 360));
            let mut enc = gpu.device.create_command_encoder(&Default::default());
            renderer.draw(&mut enc, &target.view, rt.clear_color());
            target.copy(&mut enc);
            renderer.submit(&gpu.queue, enc);
            let _ = target.read(&gpu.device);
        }
        let loop_ms = t_loop.elapsed().as_secs_f64() * 1000.0;
        let ms_per_frame = loop_ms / n_frames as f64;

        let t_th = Instant::now();
        let th = Thumbnails::request(MediaSource::from(p720.as_path()))
            .times([0.2, 0.7, 1.2, 1.7])
            .max_size(320)
            .precision(ThumbnailPrecision::Exact)
            .start();
        th.wait();
        let th_ms = t_th.elapsed().as_secs_f64() * 1000.0;
        assert_eq!(th.completed(), 4);

        let nv12_bytes = 1280u64 * 720 * 3 / 2;
        let bgra_bytes = 1280u64 * 720 * 4;
        results.insert(
            "h264_720p".into(),
            serde_json::json!({
                "resolution": "1280x720",
                "first_frame_ms": (first_frame_ms * 10.0).round() / 10.0,
                "decode_plus_vulkan_ms_per_frame": (ms_per_frame * 10.0).round() / 10.0,
                "effective_fps_on_lavapipe": ((1000.0 / ms_per_frame) * 10.0).round() / 10.0,
                "four_thumbs_exact_ms": (th_ms * 10.0).round() / 10.0,
                "nv12_frame_bytes": nv12_bytes,
                "bgra_frame_bytes": bgra_bytes,
                "memory_savings_pct": 62.5
            }),
        );
    }

    // 3. 30fps and 60fps H.264 live pacing + open-to-first-frame
    for (key, file, expected_size, expected_fps) in [
        ("h264_30fps_live", "colors_30fps_h264.mp4", (320u32, 240u32), 30.0f64),
        ("h264_60fps_live", "motion_60fps_640x360_h264.mp4", (640, 360), 60.0),
    ] {
        let path = dir.join(file);
        let t0 = Instant::now();
        let player = Player::new(MediaSource::from(path.as_path()));
        player.set_looping(true);
        player.play();
        fn vp(p: &Player, _: &mut Cx<Player>) -> El {
            el().w(320.0).h(180.0).video(p, SurfaceFit::Fit)
        }
        let mut rt = Runtime::new(player.clone(), vp, (320.0, 180.0), Env::new(false, 1.0));
        rt.frame(0.0);
        let first_ms = t0.elapsed().as_secs_f64() * 1000.0;
        assert_eq!(player.natural_size(), Some(expected_size));
        let fd = player.frame_duration().expect("frame_duration");
        let fps = 1.0 / fd;
        assert!((fps - expected_fps).abs() < 1.0, "{key}: got {fps} fps");
        let t_step = Instant::now();
        let steps = expected_fps as usize;
        for _ in 0..steps {
            rt.frame(1.0 / expected_fps);
        }
        let decode_ms = t_step.elapsed().as_secs_f64() * 1000.0;
        results.insert(
            key.into(),
            serde_json::json!({
                "resolution": format!("{}x{}", expected_size.0, expected_size.1),
                "reported_fps": (fps * 10.0).round() / 10.0,
                "first_frame_ms": (first_ms * 10.0).round() / 10.0,
                "decode_1s_frames": steps,
                "decode_1s_wall_ms": (decode_ms * 10.0).round() / 10.0,
                "decode_ms_per_frame": ((decode_ms / steps as f64) * 100.0).round() / 100.0,
            }),
        );
    }

    let json = serde_json::to_string_pretty(&results).unwrap();
    eprintln!("=== LINUX MEDIA BENCHMARKS ===\n{json}");
    if let Ok(out) = std::env::var("RUWEL_BENCH_OUT") {
        std::fs::write(out, &json).unwrap();
    }
}
