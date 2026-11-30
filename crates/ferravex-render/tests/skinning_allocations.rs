#[global_allocator]
static ALLOCATOR: ferravex_core::telemetry::LocalAllocCounter =
    ferravex_core::telemetry::LocalAllocCounter;
#[test]
fn validated_palettes_bounds_and_recorded_skin_frames_allocate_nothing_after_warmup() {
    use ferravex_render::{
        Camera3D, GREEN, Mat4, Vec3, draw_skinned,
        input::host_frame,
        mesh::Mesh3d,
        set_camera,
        skinning::{SkinPalette, SkinWeights, SkinnedMesh},
    };
    let mesh = Mesh3d::cuboid(Vec3::ONE, GREEN).mesh;
    let skin =
        SkinnedMesh::new(&mesh, &vec![SkinWeights::rigid(0); mesh.vertices.len()], 32).unwrap();
    let mut matrices = [Mat4::IDENTITY.to_cols_array(); 32];
    let mut palette = SkinPalette::new(&matrices).unwrap();
    let mut run = |i: usize| {
        matrices[0] = Mat4::from_translation(Vec3::X * (i % 7) as f32 * 0.01).to_cols_array();
        palette.set(&matrices).unwrap();
        host_frame(1. / 60., 960, 600, || {
            set_camera(&Camera3D {
                position: Vec3::new(0., 2., 8.),
                target: Vec3::ZERO,
                ..Default::default()
            });
            for j in 0..16 {
                assert!(draw_skinned(
                    &skin,
                    Mat4::from_translation(Vec3::X * (j % 3) as f32 * 0.1),
                    &palette
                ));
            }
        });
    };
    for i in 0..4 {
        run(i);
    }
    let _alloc_scope = ferravex_core::telemetry::ThreadAllocScope::begin();
    for i in 0..1000 {
        run(i);
    }
    let _alloc_calls = _alloc_scope.finish();
    assert_eq!(_alloc_calls, 0);
}
