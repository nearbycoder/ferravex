use ferravex_render::{
    Vec2,
    input::{PlayerInput, host_frame, touch, touch_event},
    ui::{ButtonStyle, Ui, UiInteraction, UiRect, Viewport},
};

#[global_allocator]
static ALLOCATOR: ferravex_core::telemetry::LocalAllocCounter =
    ferravex_core::telemetry::LocalAllocCounter;

#[test]
fn public_result_and_cancelled_tail_allocate_nothing_after_warmup() {
    let mut ui = Ui::new();
    let mut player = PlayerInput::transient("journey400-279-allocation");
    let viewport = Viewport::responsive([320., 240.], [0.; 4]).unwrap();
    let reserved = ui.reserved_bytes();
    let mut run = |cycle: usize| {
        let id = cycle as u64;
        touch_event(touch::Event {
            id,
            phase: touch::Phase::Start,
            position: Vec2::new(40., 40.),
        });
        host_frame(0., 320, 240, || {
            player.sample(true);
            ui.begin(viewport);
            ui.button(
                10,
                UiRect {
                    min: [20.; 2],
                    size: [100., 44.],
                },
                "BUY",
                cycle.is_multiple_of(2),
                ButtonStyle::default(),
            )
            .unwrap();
            ui.finish_player(&mut player, true);
            assert_eq!(
                ui.interaction(),
                UiInteraction {
                    pointer_consumed: true,
                    pointer_capture: Some(10),
                    ..Default::default()
                }
            );
            ui.cancel();
            ui.paint();
        });
        touch_event(touch::Event {
            id,
            phase: if cycle.is_multiple_of(3) {
                touch::Phase::Cancel
            } else {
                touch::Phase::End
            },
            position: Vec2::new(240., 180.),
        });
        host_frame(0., 320, 240, || {
            player.sample(true);
            ui.begin(viewport); // Removed button; cancelled tail still owned.
            ui.finish_player(&mut player, true);
            assert_eq!(
                ui.interaction(),
                UiInteraction {
                    pointer_consumed: true,
                    ..Default::default()
                }
            );
            ui.finish_player(&mut player, true);
            assert!(ui.interaction().pointer_consumed);
            ui.paint();
        });
        host_frame(0., 320, 240, || {
            player.sample(true);
            ui.begin(viewport);
            ui.finish_player(&mut player, true);
            assert_eq!(ui.interaction(), UiInteraction::default());
        });
    };
    for cycle in 0..6 {
        run(cycle);
    }
    let _alloc_scope = ferravex_core::telemetry::ThreadAllocScope::begin();
    for cycle in 6..506 {
        run(cycle);
    }
    let _alloc_calls = _alloc_scope.finish();
    assert_eq!(_alloc_calls, 0);
    assert_eq!(ui.reserved_bytes(), reserved);
}
