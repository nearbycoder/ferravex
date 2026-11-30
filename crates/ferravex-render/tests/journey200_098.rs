//! Allocation regression for the checked bitmap font measurement entry point.
use std::hint::black_box;

#[global_allocator]
static ALLOCATOR: ferravex_core::telemetry::LocalAllocCounter =
    ferravex_core::telemetry::LocalAllocCounter;

#[test]
fn checked_font_measurements_allocate_nothing_including_first_use_and_errors() {
    let label = "a☃. 1\r\n\n".repeat(1024);
    let _alloc_scope = ferravex_core::telemetry::ThreadAllocScope::begin();
    let metrics = ferravex_render::get_default_font()
        .try_metrics(16, 0.75)
        .unwrap();
    for _ in 0..32 {
        black_box(metrics.measure_line(black_box(&label)).unwrap());
        black_box(metrics.measure_multiline(black_box(&label)).unwrap());
        black_box(metrics.measure_multiline(black_box("")).unwrap());
        black_box(
            ferravex_render::get_default_font()
                .try_metrics(0, 1.0)
                .unwrap_err(),
        );
        black_box(
            ferravex_render::get_default_font()
                .try_metrics(8, f32::NAN)
                .unwrap_err(),
        );
        let huge = ferravex_render::get_default_font()
            .try_metrics(1, f32::MAX)
            .unwrap();
        black_box(huge.measure_line("AA").unwrap_err());
        black_box(huge.measure_multiline("\n").unwrap_err());
    }
    let _alloc_calls = _alloc_scope.finish();
    assert_eq!(_alloc_calls, 0);
}
