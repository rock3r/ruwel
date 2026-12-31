//! End-to-end GPU pixel verification for animated GIF and WebP frame progression, reduced-motion
//! frame-0 freezing, and the Media showcase animated-images page in Light and Dark themes.

use rune::render::{Gpu, OFFSCREEN_FORMAT, Offscreen, Renderer};
use rune::{Cx, El, Env, Image, ImageCache, Runtime, SurfaceFit, col, el, row};
use ruwel::Theme;
use ruwel_showcase::media::{ANIM_GIF, ANIM_WEBP, MediaState};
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
fn animated_gif_and_webp_advance_frames_on_gpu_and_freeze_under_reduced_motion() {
    let gpu = Gpu::headless();
    let cache = ImageCache::new(Arc::new(|| {}));
    let gif = cache.load(ANIM_GIF);
    let webp = cache.load(ANIM_WEBP);
    assert_eq!(gif.wait(), Ok([128, 128]));
    assert_eq!(webp.wait(), Ok([128, 128]));

    struct Pair {
        gif: Image,
        webp: Image,
    }
    fn pair_view(s: &Pair, _: &mut Cx<Pair>) -> El {
        row()
            .child(el().size(64.0, 64.0).pixels_fit(s.gif.pixels(), SurfaceFit::Fit))
            .child(el().size(64.0, 64.0).pixels_fit(s.webp.pixels(), SurfaceFit::Fit))
    }

    let gif_want = [[255, 0, 0], [0, 255, 0], [0, 0, 255], [255, 255, 0]];
    let webp_want = [[0, 255, 255], [255, 0, 255], [255, 128, 0], [128, 0, 255]];

    // Normal motion: advances through all 4 frames (150 ms each).
    {
        let mut rt = Runtime::new(
            Pair { gif: gif.clone(), webp: webp.clone() },
            pair_view,
            (128.0, 64.0),
            Env::new(false, 1.0),
        );
        for (frame_idx, (&gw, &ww)) in gif_want.iter().zip(webp_want.iter()).enumerate() {
            let dt = if frame_idx == 0 { 0.0 } else { 0.15 };
            rt.frame(dt);
            let (w, _, rgba) = render_rt(&gpu, &mut rt);
            let g = avg_rgb_rect(&rgba, w, 16, 16, 32, 32);
            let wp = avg_rgb_rect(&rgba, w, 80, 16, 32, 32);
            assert_rgb_close(g, gw, 8, &format!("GIF frame {frame_idx}"));
            assert_rgb_close(wp, ww, 8, &format!("WebP frame {frame_idx}"));
        }
    }

    // Reduced motion: stays frozen on Frame 0 for both GIF and WebP.
    {
        let mut rt = ruwel::fonts::runtime(
            Pair { gif, webp },
            pair_view,
            (128.0, 64.0),
            Env::new(false, 1.0),
        );
        rt.set_system_reduced_motion(true);
        for step in 0..4 {
            rt.frame(if step == 0 { 0.0 } else { 0.15 });
            let (w, _, rgba) = render_rt(&gpu, &mut rt);
            let g = avg_rgb_rect(&rgba, w, 16, 16, 32, 32);
            let wp = avg_rgb_rect(&rgba, w, 80, 16, 32, 32);
            assert_rgb_close(g, gif_want[0], 8, &format!("reduced-motion GIF step {step}"));
            assert_rgb_close(wp, webp_want[0], 8, &format!("reduced-motion WebP step {step}"));
        }
    }
}

#[test]
fn showcase_animated_images_page_renders_in_both_themes() {
    use ruwel::{HasIx, Icons, Ix};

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
        let gif_rect = rt
            .elements()
            .into_iter()
            .find(|e| e.key.as_deref() == Some("sc_media_gif"))
            .expect("sc_media_gif")
            .rect;
        let webp_rect = rt
            .elements()
            .into_iter()
            .find(|e| e.key.as_deref() == Some("sc_media_webp"))
            .expect("sc_media_webp")
            .rect;
        let (w, _, rgba) = render_rt(&gpu, &mut rt);
        let g0 = avg_rgb_rect(&rgba, w, (gif_rect[0] + 16.0) as u32, (gif_rect[1] + 16.0) as u32, 32, 32);
        let w0 = avg_rgb_rect(&rgba, w, (webp_rect[0] + 16.0) as u32, (webp_rect[1] + 16.0) as u32, 32, 32);
        assert_rgb_close(g0, [255, 0, 0], 10, &format!("showcase GIF frame 0 dark={dark}"));
        assert_rgb_close(w0, [0, 255, 255], 10, &format!("showcase WebP frame 0 dark={dark}"));
    }
}
