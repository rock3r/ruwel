//! A cropped image draws the same pixels as that window of the whole image, also when the crop
//! starts between two texels, as Compose draws it (`rune-crop-origin.patch`).
use rune::render::{Gpu, OFFSCREEN_FORMAT, Offscreen, Renderer};
use rune::{Cx, El, Env, Pixels, Runtime, SurfaceFit, el};

struct Node { image: Pixels, size: (u32, u32) }

fn view(n: &Node, _: &mut Cx<Node>) -> El {
    el().size(n.size.0 as f32, n.size.1 as f32).pixels_fit(&n.image, SurfaceFit::Fill)
}

/// The RGBA pixels of `image` filling a node of `size`, centred.
fn draw(gpu: &Gpu, image: &Pixels, size: (u32, u32)) -> Vec<[u8; 4]> {
    let node = Node { image: image.clone(), size };
    let mut rt = Runtime::new(node, view, (size.0 as f32, size.1 as f32), Env::new(true, 1.0));
    rt.frame(0.0);
    let mut renderer = Renderer::new(&gpu.device, OFFSCREEN_FORMAT);
    renderer.set_srgb_blend(rt.srgb_blend());
    let target = Offscreen::new(&gpu.device, size.0, size.1);
    renderer.upload_images(&gpu.device, &gpu.queue, &mut rt.images);
    renderer.set_spatial_nodes(rt.spatial_nodes());
    renderer.prepare(&gpu.device, &gpu.queue, &mut rt.text.atlas, &rt.instances, size);
    let mut encoder = gpu.device.create_command_encoder(&Default::default());
    renderer.draw(&mut encoder, &target.view, [0.0, 0.0, 0.0, 1.0]);
    target.copy(&mut encoder);
    renderer.submit(&gpu.queue, encoder);
    target.read(&gpu.device).as_chunks::<4>().0.to_vec()
}

#[test]
fn a_crop_between_texels_is_a_window_of_the_whole_image() {
    let gpu = Gpu::test_headless().expect("a headless GPU");
    // Both images draw 4/3 larger, and the node cuts one pixel, 0.75 texels, off each end.
    for (image, whole, node, cut) in [((6, 3), (8, 4), (6, 4), (1, 0)), ((3, 6), (4, 8), (4, 6), (0, 1))] {
        let pixels = Pixels::new();
        let texels = (0..image.0 * image.1).flat_map(|i: u32| [(i * 97) as u8, (i * 53) as u8, (i * 151) as u8, 255]);
        pixels.set(image.0, image.1, texels.collect::<Vec<u8>>());
        let (all, cropped) = (draw(&gpu, &pixels, whole), draw(&gpu, &pixels, node));
        for (i, got) in cropped.iter().enumerate() {
            let (x, y) = (i as u32 % node.0, i as u32 / node.0);
            let want = all[((y + cut.1) * whole.0 + x + cut.0) as usize];
            assert!(got.iter().zip(want).all(|(a, b)| a.abs_diff(b) <= 1), "{image:?} at {x},{y}: {got:?}, the whole image has {want:?}");
        }
    }
}
