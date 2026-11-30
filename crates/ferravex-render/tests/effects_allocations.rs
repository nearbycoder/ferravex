#[global_allocator]
static ALLOCATOR: ferravex_core::telemetry::LocalAllocCounter =
    ferravex_core::telemetry::LocalAllocCounter;
#[test]
fn sorted_instanced_billboards_and_ribbon_recording_allocate_nothing_after_warmup() {
    use ferravex_play::particles::*;
    use ferravex_render::{
        Vec3,
        effects::{self, BillboardView, EffectBlend, EffectStyle, ParticleRenderer, ParticleStyle},
        input::host_frame,
    };
    let mut particles = ParticlePool::new(64);
    for i in 0..64 {
        particles
            .spawn(ParticleDesc {
                position: [i as f32 * 0.01, 0., 0.],
                lifetime: 30.,
                ..Default::default()
            })
            .unwrap();
    }
    let mut renderer = ParticleRenderer::new(64).unwrap();
    let view = BillboardView::new(Vec3::new(0., 2., 8.), Vec3::X, Vec3::Y).unwrap();
    let mut trail = Trail::new(TrailConfig {
        capacity: 128,
        lifetime: 30.,
        spacing: 0.1,
        teleport_distance: 10.,
        ..Default::default()
    })
    .unwrap();
    for i in 0..300 {
        trail
            .update(
                0.01,
                Some(TrailSample {
                    position: [i as f32 * 0.1, 0., 0.],
                    color: [1.; 4],
                    width: 0.1,
                }),
            )
            .unwrap();
    }
    let mut beams = BeamPool::new(32, OverflowPolicy::ReplaceOldest);
    for _ in 0..32 {
        beams
            .spawn(BeamDesc {
                lifetime: 30.,
                ..Default::default()
            })
            .unwrap();
    }
    let mut draw = || {
        host_frame(1. / 60., 960, 600, || {
            renderer
                .draw_3d(&particles, view, ParticleStyle::default())
                .unwrap();
            effects::draw_ribbon(
                &trail,
                RibbonFacing::Camera {
                    eye: view.eye.to_array(),
                    up: view.up.to_array(),
                },
                2.,
                EffectStyle::default(),
            )
            .unwrap();
            effects::draw_beams(
                &beams,
                RibbonFacing::Camera {
                    eye: view.eye.to_array(),
                    up: view.up.to_array(),
                },
                EffectStyle {
                    blend: EffectBlend::Additive,
                    ..Default::default()
                },
            )
            .unwrap();
        })
    };
    for _ in 0..4 {
        draw();
    }
    let _alloc_scope = ferravex_core::telemetry::ThreadAllocScope::begin();
    for _ in 0..1000 {
        draw();
    }
    let _alloc_calls = _alloc_scope.finish();
    assert_eq!(_alloc_calls, 0);
    assert!(effects::stats().vertices > 0);
}
