use std::{hint::black_box, rc::Rc, sync::Arc, time::Duration};

use gpui::{
    BenchAppContext, Bounds, Context, Corners, ImageFrame, IntoElement, Render, RenderImage,
    Styled, Window, canvas, point, px, size,
};

struct ImagePage(Rc<[Arc<RenderImage>]>);

impl Render for ImagePage {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let images = self.0.clone();
        canvas(
            |_, _, _| (),
            move |_, _, window, _| {
                for (i, image) in images.iter().enumerate() {
                    let origin = point(px((i % 10 * 64) as f32), px((i / 10 * 64) as f32));
                    let bounds = Bounds::new(origin, size(px(64.), px(64.)));
                    window
                        .paint_image(bounds, bounds, Corners::default(), image.clone(), 0, false)
                        .unwrap();
                }
            },
        )
        .size_full()
    }
}

#[gpui::bench(inputs = [100usize, 10_000], input_name = "images", group = "atlas_cleanup_100_updates")]
fn updates_after_scroll(count: &usize, cx: &mut BenchAppContext) {
    assert!(!cfg!(debug_assertions), "use cargo bench");
    let images = (0..*count)
        .map(|index| {
            let pixels = [index as u8, (index >> 8) as u8, 0, 255].repeat(64 * 64);
            let frame = ImageFrame::from_bgra(64, 64, pixels, Duration::ZERO).unwrap();
            Arc::new(RenderImage::from_frames([frame]))
        })
        .collect::<Vec<_>>();
    let mut window = cx.add_empty_window();
    window.simulate_resize(size(px(640.), px(640.)));
    for page in images.chunks(100) {
        window.update(|window, cx| {
            window.replace_root(cx, |_, _| ImagePage(page.into()));
        });
        cx.run_until_idle();
        window.update(|window, _| {
            let counts = window.rendered_scene().primitive_counts();
            assert_eq!(counts.polychrome_sprites, page.len());
        });
    }
    cx.bench_iter(|cx| {
        for _ in 0..100 {
            cx.update(|_| ());
        }
    });
    black_box(&images);
}

gpui::bench_group! {
    name = benches;
    config = criterion::Criterion::default()
        .sample_size(20)
        .warm_up_time(Duration::from_millis(400))
        .measurement_time(Duration::from_secs(1))
        .without_plots();
    targets = updates_after_scroll
}
gpui::bench_main!(benches);
