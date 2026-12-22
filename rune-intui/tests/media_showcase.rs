//! GPU integration verification for the Media showcase page in both Int UI Light and Dark themes.
//! On platforms with native desktop video playback (macOS, Windows, or Linux with runtime GStreamer)
//! this also clicks the 1.25 s seek button and verifies the rendered Blue video frame pixels.

use rune::render::{Gpu, OFFSCREEN_FORMAT, Offscreen, Renderer};
use rune::{Cx, El, Env, PlayerState, Runtime, col};
use ruwel::showcase::media::MediaState;
use ruwel::{HasIx, Icons, Ix, Theme};
use std::sync::Arc;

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

fn avg_rgb_rect(rgba: &[u8], w: u32, x0: u32, y0: u32, rw: u32, rh: u32) -> [u8; 3] {
    let (mut r, mut g, mut b, mut n) = (0u64, 0u64, 0u64, 0u64);
    for y in y0..y0 + rh {
        for x in x0..x0 + rw {
            let i = ((y * w + x) * 4) as usize;
            r += u64::from(rgba[i]);
            g += u64::from(rgba[i + 1]);
            b += u64::from(rgba[i + 2]);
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
fn showcase_media_page_renders_and_controls_work_in_both_themes() {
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
            .child(ruwel::showcase::media::page(
                s,
                s.media.as_ref(),
                &t,
                &s.icons,
                cx.env().scale,
                |s: &mut Host| s.media.as_mut(),
            ))
    }

    let gpu = Gpu::headless();
    for dark in [false, true] {
        let state = MediaState::new(Arc::new(|| {}));
        assert_eq!(state.gif.wait(), Ok([128, 128]));
        assert_eq!(state.webp.wait(), Ok([128, 128]));
        state.thumbs.wait();
        let host = Host {
            ix: Ix::default(),
            icons: Icons::new(Arc::new(|| {})).blocking(),
            media: Some(state),
            dark,
        };
        let mut rt = ruwel::fonts::runtime(host, host_view, (540.0, 620.0), Env::new(false, 1.0));
        rt.frame(0.0);

        // Click seek 1.25s (Blue) and verify controls handle presses cleanly on every platform.
        let (sx, sy) = rt.find("sc_media_seek_2").expect("seek 1.25s button");
        rt.pointer_move(sx, sy);
        rt.pointer_down(sx, sy);
        rt.pointer_up(sx, sy);
        rt.frame(1.0 / 60.0);

        let gif_rect = rt
            .elements()
            .into_iter()
            .find(|e| e.key.as_deref() == Some("sc_media_gif"))
            .expect("sc_media_gif")
            .rect;
        let vid_rect = rt
            .elements()
            .into_iter()
            .find(|e| e.key.as_deref() == Some("sc_media_video"))
            .expect("sc_media_video")
            .rect;
        let (w, _, rgba) = render_rt(&gpu, &mut rt);

        // Animated GIF frame 0 renders exact Red in both Light and Dark themes.
        let gif_px = avg_rgb_rect(
            &rgba,
            w,
            (gif_rect[0] + 16.0) as u32,
            (gif_rect[1] + 16.0) as u32,
            32,
            32,
        );
        assert_rgb_close(gif_px, [255, 0, 0], 12, &format!("showcase GIF dark={dark}"));

        // On platforms where native video playback is enabled (macOS, Windows, or Linux with
        // rune-linux-video.patch), verify the seeked video frame draws exact Blue.
        let player_state = rt.state.media.as_ref().unwrap().player.state();
        if !matches!(player_state, PlayerState::Failed(_)) {
            let vid_px = avg_rgb_rect(
                &rgba,
                w,
                (vid_rect[0] + 60.0) as u32,
                (vid_rect[1] + 50.0) as u32,
                120,
                80,
            );
            assert_rgb_close(vid_px, [0, 0, 255], 24, &format!("showcase seek 1.25s dark={dark}"));
        } else {
            // Without a native desktop backend (e.g. Linux before #676 merges), Player reports a
            // clean Failed state rather than panicking.
            #[cfg(any(target_os = "macos", target_os = "windows"))]
            panic!("expected native desktop video playback to succeed, got {player_state:?}");
        }
    }
}
