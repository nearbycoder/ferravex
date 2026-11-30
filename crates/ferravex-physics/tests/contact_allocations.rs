#![cfg(feature = "dim3")]
#[global_allocator]
static ALLOCATOR: ferravex_core::telemetry::LocalAllocCounter =
    ferravex_core::telemetry::LocalAllocCounter;
#[test]
fn steady_contact_steps_reuse_storage_awake_and_asleep() {
    use ferravex_physics::{SolverSettings, d3::PhysicsWorld};
    for sleep in [false, true] {
        let mut w = PhysicsWorld::new([0., -9.81, 0.]);
        w.set_solver_settings(SolverSettings {
            allow_sleep: sleep,
            ..Default::default()
        })
        .unwrap();
        w.add_box([0., -0.5, 0.], [10., 0.5, 10.], false);
        for i in 0..4 {
            w.add_box([0., 0.5 + i as f32 * 1.002, 0.], [0.5; 3], true);
        }
        for _ in 0..1200 {
            w.step(1. / 120.);
        }
        let _alloc_scope = ferravex_core::telemetry::ThreadAllocScope::begin();
        for _ in 0..120 {
            w.step(1. / 120.);
        }
        let _alloc_calls = _alloc_scope.finish();
        assert_eq!(
            _alloc_calls, 0,
            "steady step allocated with allow_sleep={sleep}"
        );
    }
}

#[test]
fn steady_joints_and_compounds_reuse_storage() {
    use ferravex_math::Vec3;
    use ferravex_physics::{
        JointMotor, SolverSettings,
        d3::{ColliderBuilder, JointBuilder, PhysicsWorld, RigidBodyBuilder},
    };
    let mut w = PhysicsWorld::default();
    w.set_solver_settings(SolverSettings {
        allow_sleep: false,
        ..Default::default()
    })
    .unwrap();
    let anchor = w.insert_body(RigidBodyBuilder::fixed()).unwrap();
    for i in 0..8 {
        let x = i as f32 * 4.;
        let body = w
            .insert_compound(
                RigidBodyBuilder::dynamic().translation(Vec3::new(x, 0., 0.)),
                [
                    ColliderBuilder::cuboid(0.7, 0.1, 0.1),
                    ColliderBuilder::ball(0.3).translation(Vec3::X * 0.7),
                    ColliderBuilder::ball(0.3).translation(-Vec3::X * 0.7),
                ],
            )
            .unwrap();
        w.insert_joint(
            anchor,
            body,
            JointBuilder::hinge()
                .local_anchor1(Vec3::new(x, 0., 0.))
                .motor(JointMotor::velocity(2., 5.)),
        )
        .unwrap();
    }
    for _ in 0..240 {
        w.step(1. / 120.);
    }
    let _alloc_scope = ferravex_core::telemetry::ThreadAllocScope::begin();
    for _ in 0..120 {
        w.step(1. / 120.);
    }
    let _alloc_calls = _alloc_scope.finish();
    assert_eq!(_alloc_calls, 0, "steady joint step allocated");
}
