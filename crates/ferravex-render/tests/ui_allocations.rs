#[global_allocator]
static ALLOCATOR: ferravex_core::telemetry::LocalAllocCounter =
    ferravex_core::telemetry::LocalAllocCounter;
#[test]
fn shared_hud_layout_formatting_clipping_and_paint_allocate_nothing_after_warmup() {
    use ferravex_render::{
        input::host_frame,
        ui::{ButtonStyle, TextStyle, Ui, UiRect, Viewport},
    };
    let mut ui = Ui::new();
    let viewport = Viewport::fit([1280., 720.], [960., 540.], [12., 8., 12., 8.]).unwrap();
    let reserved = ui.reserved_bytes();
    let mut draw = |frame: usize| {
        host_frame(1. / 60., 1280, 720, || {
            ui.begin(viewport);
            ui.push_clip(UiRect {
                min: [20.; 2],
                size: [920., 500.],
            })
            .unwrap();
            for row in 0..16 {
                ui.text_fmt(
                    UiRect {
                        min: [24., 24. + row as f32 * 24.],
                        size: [400., 22.],
                    },
                    TextStyle {
                        shadow: true,
                        ..Default::default()
                    },
                    format_args!("PLAYER {row:02} / HP {:03}", frame % 101),
                )
                .unwrap();
            }
            for id in 0..6 {
                ui.button(
                    id,
                    UiRect {
                        min: [500., 24. + id as f32 * 52.],
                        size: [180., 44.],
                    },
                    "RESUME",
                    id != 2,
                    ButtonStyle::default(),
                )
                .unwrap();
            }
            ui.finish(true);
            ui.paint();
        })
    };
    for frame in 0..4 {
        draw(frame);
    }
    let _alloc_scope = ferravex_core::telemetry::ThreadAllocScope::begin();
    for frame in 0..1000 {
        draw(frame);
    }
    let _alloc_calls = _alloc_scope.finish();
    assert_eq!(_alloc_calls, 0);
    assert_eq!(ui.reserved_bytes(), reserved);
}
