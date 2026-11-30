use crate::{Camera, ClipDepth, Color, MeshCache, RenderItem, Vec3, Vec4, vec2};

/// Resource bounds prevent accidental allocations or unbounded raster loops.
pub const MAX_DIMENSION: u32 = 8192;
pub const MAX_PIXELS: usize = 16_777_216;
const CLIP_VERTEX_CAPACITY: usize = 12;
const MAX_STRIPS: usize = 32;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RenderError {
    InvalidDimensions,
    InvalidCamera,
    InvalidSettings,
}
impl std::fmt::Display for RenderError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "software renderer: {self:?}")
    }
}
impl std::error::Error for RenderError {}

pub struct Framebuffer {
    pub(crate) width: u32,
    pub(crate) height: u32,
    pixels: Vec<[u8; 4]>,
    depth: Vec<f32>,
}
impl Framebuffer {
    pub fn new(width: u32, height: u32) -> Result<Self, RenderError> {
        let count = (width as usize)
            .checked_mul(height as usize)
            .ok_or(RenderError::InvalidDimensions)?;
        if width == 0
            || height == 0
            || width > MAX_DIMENSION
            || height > MAX_DIMENSION
            || count > MAX_PIXELS
        {
            return Err(RenderError::InvalidDimensions);
        }
        Ok(Self {
            width,
            height,
            pixels: vec![[0, 0, 0, 255]; count],
            depth: vec![f32::INFINITY; count],
        })
    }
    pub const fn width(&self) -> u32 {
        self.width
    }
    pub const fn height(&self) -> u32 {
        self.height
    }
    /// Mutable color storage for 2D rasterizers; dimensions and depth storage remain fixed.
    pub fn pixels_mut(&mut self) -> &mut [[u8; 4]] {
        &mut self.pixels
    }
    pub fn pixels(&self) -> &[[u8; 4]] {
        &self.pixels
    }
    pub fn depths(&self) -> &[f32] {
        &self.depth
    }
    pub fn pixel(&self, x: u32, y: u32) -> Option<[u8; 4]> {
        if x >= self.width || y >= self.height {
            None
        } else {
            Some(self.pixels[(y * self.width + x) as usize])
        }
    }
    pub fn clear(&mut self, color: Color) {
        self.pixels.fill(color.to_rgba());
        self.depth.fill(f32::INFINITY);
    }
}
#[derive(Clone, Copy, Debug)]
pub struct Fog {
    pub color: Color,
    pub start: f32,
    pub end: f32,
}
#[derive(Clone, Copy, Debug)]
pub struct RenderSettings {
    pub look: crate::Look,
    pub clear_color: Color,
    /// Direction from the surface toward the light; normalized once each frame.
    pub light_direction: Vec3,
    pub ambient: f32,
    pub diffuse: f32,
    pub fog: Option<Fog>,
    pub cull_backfaces: bool,
}
impl Default for RenderSettings {
    fn default() -> Self {
        Self {
            look: crate::Look::Authored,
            clear_color: Color::from_hex(0x293945),
            light_direction: Vec3::new(-0.4, 0.8, 0.3),
            ambient: 0.35,
            diffuse: 0.65,
            fog: None,
            cull_backfaces: true,
        }
    }
}
impl RenderSettings {
    fn valid(self) -> bool {
        self.clear_color.to_vec().is_finite()
            && self.light_direction.is_finite()
            && self.ambient.is_finite()
            && self.diffuse.is_finite()
            && self.ambient >= 0.0
            && self.diffuse >= 0.0
            && self.fog.is_none_or(|f| {
                f.color.to_vec().is_finite()
                    && f.start.is_finite()
                    && f.end.is_finite()
                    && f.start >= 0.0
                    && f.end > f.start
            })
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RenderStats {
    pub submitted_instances: u64,
    pub visible_instances: u64,
    pub culled_instances: u64,
    pub invalid_instances: u64,
    pub submitted_triangles: u64,
    pub clipped_triangles: u64,
    pub rasterized_triangles: u64,
    pub shaded_pixels: u64,
}
#[derive(Clone, Copy, Default)]
struct ClipVertex {
    clip: Vec4,
    world: Vec3,
    color: Vec4,
    screen_x: f32,
    screen_y: f32,
    inv_w: f32,
    /// Bits 0..=6: clip plane outcodes; bit 7: non-finite vertex.
    mask: u8,
    /// Nonzero if this vertex lies beyond `fog.start`.
    fog_far: bool,
}
impl ClipVertex {
    #[inline]
    fn lerp(self, other: Self, t: f32) -> Self {
        Self {
            clip: self.clip.lerp(other.clip, t),
            world: self.world.lerp(other.world, t),
            color: if self.color == other.color {
                self.color
            } else {
                self.color.lerp(other.color, t)
            },
            screen_x: 0.0,
            screen_y: 0.0,
            inv_w: 0.0,
            mask: 0,
            fog_far: self.fog_far | other.fog_far,
        }
    }
}

#[derive(Clone, Copy)]
enum TriShading {
    FlatOpaque([u8; 4]),
    FlatFog(u32),
    Varying(u32),
}

#[derive(Clone, Copy)]
struct FlatFogData {
    rgba: [u8; 4],
    fog_rgba: [u8; 4],
    base_rgb255: [f32; 3],
    delta_rgb255: [f32; 3],
    q_base: f32,
    dq_dx: f32,
    dq_dy: f32,
    wq_base: Vec3,
    dwq_dx: Vec3,
    dwq_dy: Vec3,
}

#[derive(Clone, Copy)]
struct VaryingData {
    fog: bool,
    q_base: f32,
    dq_dx: f32,
    dq_dy: f32,
    cq_base: Vec4,
    dcq_dx: Vec4,
    dcq_dy: Vec4,
    wq_base: Vec3,
    dwq_dx: Vec3,
    dwq_dy: Vec3,
}

#[derive(Clone, Copy)]
struct ScreenTri {
    lx: [f64; 2],
    ldx: [f64; 2],
    rx: [f64; 2],
    rdx: [f64; 2],
    z_base: f64,
    dz_dy: f64,
    dz_dx: f32,
    min_x: i32,
    max_x: i32,
    min_y: u16,
    max_y: u16,
    shading: TriShading,
    z_in_unit: bool,
}

struct SceneBuffers {
    /// `(min_z_order_bits << 32) | tri_idx` for front-to-back Early-Z ordering.
    order: Vec<u64>,
    tris: Vec<ScreenTri>,
    fog_tris: Vec<FlatFogData>,
    var_tris: Vec<VaryingData>,
    strip_bins: [Vec<u32>; MAX_STRIPS],
}
impl Default for SceneBuffers {
    fn default() -> Self {
        Self {
            order: Vec::new(),
            tris: Vec::new(),
            fog_tris: Vec::new(),
            var_tris: Vec::new(),
            strip_bins: std::array::from_fn(|_| Vec::new()),
        }
    }
}
impl SceneBuffers {
    fn clear(&mut self) {
        self.order.clear();
        self.tris.clear();
        self.fog_tris.clear();
        self.var_tris.clear();
    }

    fn sort_and_bin(&mut self, height: u32, num_strips: usize) -> u32 {
        let strip_h = height.div_ceil(num_strips as u32).max(1);
        for bin in &mut self.strip_bins[..num_strips] {
            bin.clear();
        }
        if self.order.len() > 1 {
            self.order.sort_unstable();
        }
        let last_strip = num_strips - 1;
        for &key in &self.order {
            let idx = key as u32;
            let tri = &self.tris[idx as usize];
            let s0 = (u32::from(tri.min_y) / strip_h) as usize;
            let s1 = ((u32::from(tri.max_y) / strip_h) as usize).min(last_strip);
            for bin in &mut self.strip_bins[s0..=s1] {
                bin.push(idx);
            }
        }
        strip_h
    }
}

#[derive(Clone, Copy)]
struct FogParams {
    color: Vec4,
    color_rgba: [u8; 4],
    color_rgb255: [f32; 3],
    start: f32,
    start_sq: f32,
    inv_range: f32,
    camera_pos: Vec3,
}

#[cfg(not(target_arch = "wasm32"))]
mod pool {
    use super::{FogParams, MAX_STRIPS, SceneBuffers, raster_strip};
    use std::sync::{
        Arc, Condvar, Mutex, RwLock,
        atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering},
    };
    use std::thread::{self, JoinHandle};

    const MAX_WORKERS: usize = 8;

    #[derive(Clone, Copy)]
    struct FrameMeta {
        width: usize,
        height: u32,
        strip_h: u32,
        num_strips: usize,
        clear_rgba: [u8; 4],
        fog_params: Option<FogParams>,
    }

    struct StripBuf {
        pixels: Vec<[u8; 4]>,
        depths: Vec<f32>,
        shaded: u64,
        rendered_by_worker: bool,
    }

    struct Shared {
        epoch: AtomicU64,
        next_strip: AtomicUsize,
        done: AtomicUsize,
        sleeping: AtomicUsize,
        shutdown: AtomicBool,
        wake_lock: Mutex<()>,
        wake_cv: Condvar,
        meta: RwLock<FrameMeta>,
        scene: RwLock<SceneBuffers>,
        strips: [Mutex<StripBuf>; MAX_STRIPS],
    }

    pub(super) struct RasterPool {
        total_workers: usize,
        shared: Arc<Shared>,
        handles: Vec<JoinHandle<()>>,
    }

    impl RasterPool {
        pub(super) fn new(total_workers: usize) -> Self {
            let total_workers = total_workers.clamp(1, MAX_WORKERS);
            let workers = total_workers.saturating_sub(1);
            let strips = std::array::from_fn(|_| {
                Mutex::new(StripBuf {
                    pixels: Vec::new(),
                    depths: Vec::new(),
                    shaded: 0,
                    rendered_by_worker: false,
                })
            });
            let shared = Arc::new(Shared {
                epoch: AtomicU64::new(0),
                next_strip: AtomicUsize::new(MAX_STRIPS),
                done: AtomicUsize::new(0),
                sleeping: AtomicUsize::new(0),
                shutdown: AtomicBool::new(false),
                wake_lock: Mutex::new(()),
                wake_cv: Condvar::new(),
                meta: RwLock::new(FrameMeta {
                    width: 0,
                    height: 0,
                    strip_h: 1,
                    num_strips: 0,
                    clear_rgba: [0; 4],
                    fog_params: None,
                }),
                scene: RwLock::new(SceneBuffers::default()),
                strips,
            });
            let mut handles = Vec::with_capacity(workers);
            for _ in 0..workers {
                let s = Arc::clone(&shared);
                handles.push(thread::spawn(move || worker_loop(s)));
            }
            Self {
                total_workers,
                shared,
                handles,
            }
        }

        #[allow(clippy::too_many_arguments)]
        pub(super) fn render(
            &self,
            pixels: &mut [[u8; 4]],
            depths: &mut [f32],
            width: u32,
            height: u32,
            clear_rgba: [u8; 4],
            fog_params: Option<FogParams>,
            scene_buf: &mut SceneBuffers,
        ) -> u64 {
            let stride = width as usize;
            let num_strips = (self.total_workers * 4)
                .clamp(1, MAX_STRIPS)
                .min(height as usize);
            let strip_h = scene_buf.sort_and_bin(height, num_strips);
            {
                let mut meta = self.shared.meta.write().unwrap();
                *meta = FrameMeta {
                    width: stride,
                    height,
                    strip_h,
                    num_strips,
                    clear_rgba,
                    fog_params,
                };
            }
            {
                let mut scene = self.shared.scene.write().unwrap();
                std::mem::swap(&mut *scene, scene_buf);
            }
            let workers = self.total_workers - 1;
            self.shared.next_strip.store(0, Ordering::Release);
            self.shared.done.store(0, Ordering::Release);
            self.shared.epoch.fetch_add(1, Ordering::Release);
            if self.shared.sleeping.load(Ordering::Acquire) > 0 {
                let _g = self.shared.wake_lock.lock().unwrap();
                self.shared.wake_cv.notify_all();
            }

            // Main thread participates in work-stealing and writes directly into the
            // destination framebuffer (zero copy for strips claimed by the main thread).
            let mut total_shaded = 0_u64;
            let mut main_mask = 0_u32;
            let mut empty_mask = 0_u32;
            {
                let scene = self.shared.scene.read().unwrap();
                loop {
                    let s = self.shared.next_strip.fetch_add(1, Ordering::AcqRel);
                    if s >= num_strips {
                        break;
                    }
                    main_mask |= 1_u32 << s;
                    let y_start = (s as u32) * strip_h;
                    let y_end = (y_start + strip_h).min(height);
                    if y_start >= y_end {
                        continue;
                    }
                    let offset = (y_start as usize) * stride;
                    let count = ((y_end - y_start) as usize) * stride;
                    let p_slice = &mut pixels[offset..offset + count];
                    let d_slice = &mut depths[offset..offset + count];
                    p_slice.fill(clear_rgba);
                    d_slice.fill(f32::INFINITY);
                    if !scene.strip_bins[s].is_empty() {
                        total_shaded += raster_strip(
                            p_slice,
                            d_slice,
                            stride,
                            y_start,
                            y_end - 1,
                            &scene.strip_bins[s],
                            &scene,
                            fog_params,
                        );
                    }
                }
                for (s, bin) in scene.strip_bins[..num_strips].iter().enumerate() {
                    if bin.is_empty() {
                        empty_mask |= 1_u32 << s;
                    }
                }
            }

            // Clear any empty strips not claimed by main while workers finish non-empty strips.
            let worker_empty = empty_mask & !main_mask;
            if worker_empty != 0 {
                for s in 0..num_strips {
                    if (worker_empty & (1_u32 << s)) == 0 {
                        continue;
                    }
                    let y_start = (s as u32) * strip_h;
                    let y_end = (y_start + strip_h).min(height);
                    if y_start < y_end {
                        let offset = (y_start as usize) * stride;
                        let count = ((y_end - y_start) as usize) * stride;
                        pixels[offset..offset + count].fill(clear_rgba);
                        depths[offset..offset + count].fill(f32::INFINITY);
                    }
                }
            }

            while self.shared.done.load(Ordering::Acquire) < workers {
                std::hint::spin_loop();
            }

            let skip_mask = main_mask | empty_mask;
            for s in 0..num_strips {
                if (skip_mask & (1_u32 << s)) != 0 {
                    continue;
                }
                let y_start = (s as u32) * strip_h;
                let y_end = (y_start + strip_h).min(height);
                if y_start >= y_end {
                    continue;
                }
                let offset = (y_start as usize) * stride;
                let count = ((y_end - y_start) as usize) * stride;
                let mut buf = self.shared.strips[s].lock().unwrap();
                if buf.rendered_by_worker {
                    pixels[offset..offset + count].copy_from_slice(&buf.pixels[..count]);
                    depths[offset..offset + count].copy_from_slice(&buf.depths[..count]);
                    total_shaded += buf.shaded;
                    buf.rendered_by_worker = false;
                }
            }

            {
                let mut scene = self.shared.scene.write().unwrap();
                std::mem::swap(&mut *scene, scene_buf);
            }
            total_shaded
        }
    }

    impl Drop for RasterPool {
        fn drop(&mut self) {
            self.shared.shutdown.store(true, Ordering::Release);
            self.shared.epoch.fetch_add(1, Ordering::Release);
            {
                let _g = self.shared.wake_lock.lock().unwrap();
                self.shared.wake_cv.notify_all();
            }
            for handle in self.handles.drain(..) {
                let _ = handle.join();
            }
        }
    }

    fn worker_loop(shared: Arc<Shared>) {
        let mut seen = 0_u64;
        loop {
            let mut next = shared.epoch.load(Ordering::Acquire);
            if next == seen {
                for _ in 0..40_000 {
                    std::hint::spin_loop();
                    next = shared.epoch.load(Ordering::Acquire);
                    if next != seen {
                        break;
                    }
                }
            }
            if next == seen {
                shared.sleeping.fetch_add(1, Ordering::AcqRel);
                let mut g = shared.wake_lock.lock().unwrap();
                loop {
                    next = shared.epoch.load(Ordering::Acquire);
                    if next != seen {
                        break;
                    }
                    g = shared.wake_cv.wait(g).unwrap();
                }
                drop(g);
                shared.sleeping.fetch_sub(1, Ordering::AcqRel);
            }
            seen = next;
            if shared.shutdown.load(Ordering::Acquire) {
                return;
            }
            let meta = *shared.meta.read().unwrap();
            let scene = shared.scene.read().unwrap();
            loop {
                let s = shared.next_strip.fetch_add(1, Ordering::AcqRel);
                if s >= meta.num_strips {
                    break;
                }
                // Empty strips are filled directly into the framebuffer by main (zero copy).
                if scene.strip_bins[s].is_empty() {
                    continue;
                }
                let y_start = (s as u32) * meta.strip_h;
                let y_end = (y_start + meta.strip_h).min(meta.height);
                if y_start >= y_end {
                    continue;
                }
                let count = ((y_end - y_start) as usize) * meta.width;
                let mut guard = shared.strips[s].lock().unwrap();
                let buf = &mut *guard;
                if buf.pixels.len() < count {
                    buf.pixels.resize(count, meta.clear_rgba);
                    buf.depths.resize(count, f32::INFINITY);
                }
                let p_slice = &mut buf.pixels[..count];
                let d_slice = &mut buf.depths[..count];
                p_slice.fill(meta.clear_rgba);
                d_slice.fill(f32::INFINITY);
                buf.shaded = raster_strip(
                    p_slice,
                    d_slice,
                    meta.width,
                    y_start,
                    y_end - 1,
                    &scene.strip_bins[s],
                    &scene,
                    meta.fog_params,
                );
                buf.rendered_by_worker = true;
            }
            drop(scene);
            shared.done.fetch_add(1, Ordering::Release);
        }
    }
}

pub struct SoftwareRenderer {
    pub framebuffer: Framebuffer,
    pub settings: RenderSettings,
    scratch: Vec<ClipVertex>,
    scene: SceneBuffers,
    #[cfg(not(target_arch = "wasm32"))]
    pool: Option<pool::RasterPool>,
}
impl SoftwareRenderer {
    pub fn new(width: u32, height: u32) -> Result<Self, RenderError> {
        Ok(Self {
            framebuffer: Framebuffer::new(width, height)?,
            settings: RenderSettings::default(),
            scratch: Vec::new(),
            scene: SceneBuffers::default(),
            #[cfg(not(target_arch = "wasm32"))]
            pool: None,
        })
    }
    /// Clears the target and renders the complete opaque scene.
    /// Stale mesh handles, singular/non-affine transforms and degenerate triangles are skipped.
    pub fn render(
        &mut self,
        cache: &MeshCache,
        items: &[RenderItem],
        camera: Camera,
    ) -> Result<RenderStats, RenderError> {
        if !self.settings.valid() {
            return Err(RenderError::InvalidSettings);
        }
        if !camera.position.is_finite() {
            return Err(RenderError::InvalidCamera);
        }
        let frustum = camera.frustum().ok_or(RenderError::InvalidCamera)?;
        let clear_color = self.settings.look.shade(self.settings.clear_color);
        let mut stats = RenderStats::default();
        let light = self.settings.light_direction.normalize_or_zero();
        let fog_params = self.settings.fog.map(|fog| {
            let color = self.settings.look.shade(fog.color).to_vec();
            FogParams {
                color,
                color_rgba: [
                    (color.x.clamp(0.0, 1.0) * 255.0 + 0.5) as u8,
                    (color.y.clamp(0.0, 1.0) * 255.0 + 0.5) as u8,
                    (color.z.clamp(0.0, 1.0) * 255.0 + 0.5) as u8,
                    255,
                ],
                color_rgb255: [
                    color.x.clamp(0.0, 1.0) * 255.0,
                    color.y.clamp(0.0, 1.0) * 255.0,
                    color.z.clamp(0.0, 1.0) * 255.0,
                ],
                start: fog.start,
                start_sq: fog.start * fog.start,
                inv_range: (fog.end - fog.start).recip(),
                camera_pos: camera.position,
            }
        });
        let look = self.settings.look;
        let is_authored_look = look == crate::Look::Authored;
        let ambient = self.settings.ambient;
        let diffuse = self.settings.diffuse;
        let cull_backfaces = self.settings.cull_backfaces;
        let width = self.framebuffer.width;
        let height = self.framebuffer.height;
        let half_wf = 0.5 * (width as f32);
        let half_hf = 0.5 * (height as f32);
        let clip_depth = camera.clip_depth;
        self.scene.clear();

        for item in items {
            stats.submitted_instances += 1;
            let Some((mesh, bounds, unit_normals)) = cache.mesh_entry(item.mesh) else {
                stats.invalid_instances += 1;
                continue;
            };
            if !item.transform.is_finite() || !item.transform.row(3).abs_diff_eq(Vec4::W, 1.0e-5) {
                stats.invalid_instances += 1;
                continue;
            }
            let c0 = item.transform.x_axis.truncate();
            let c1 = item.transform.y_axis.truncate();
            let c2 = item.transform.z_axis.truncate();
            let cof0 = c1.cross(c2);
            let cof1 = c2.cross(c0);
            let cof2 = c0.cross(c1);
            let det = c0.dot(cof0);
            if !det.is_finite() || det.abs() < 1.0e-12 {
                stats.invalid_instances += 1;
                continue;
            }
            if !frustum.intersects_bounds(bounds, item.transform) {
                stats.culled_instances += 1;
                continue;
            }
            stats.visible_instances += 1;

            let inst_fog_params = fog_params.filter(|fog| {
                let center = item.transform.transform_point3(bounds.center());
                let half = bounds.half_extents();
                let ext = Vec3::new(
                    c0.x.abs() * half.x + c1.x.abs() * half.y + c2.x.abs() * half.z,
                    c0.y.abs() * half.x + c1.y.abs() * half.y + c2.y.abs() * half.z,
                    c0.z.abs() * half.x + c1.z.abs() * half.y + c2.z.abs() * half.z,
                );
                let dx = center - fog.camera_pos;
                dx.length_squared().sqrt() + ext.length_squared().sqrt() > fog.start
            });

            let inv_det = det.recip();
            let n0 = cof0 * inv_det;
            let n1 = cof1 * inv_det;
            let n2 = cof2 * inv_det;
            let local_light = Vec3::new(n0.dot(light), n1.dot(light), n2.dot(light));

            let s0 = c0.length_squared();
            let s1 = c1.length_squared();
            let s2 = c2.length_squared();
            let tol = 1.0e-4 * s0;
            let uniform_ortho = unit_normals
                && s0 > 1.0e-12
                && (s0 - s1).abs() <= tol
                && (s0 - s2).abs() <= tol
                && c0.dot(c1).abs() <= tol
                && c1.dot(c2).abs() <= tol
                && c2.dot(c0).abs() <= tol;
            let uniform_scale = if uniform_ortho { s0.sqrt() } else { 0.0 };

            self.scratch.clear();
            self.scratch.reserve(mesh.vertices.len());
            transform_vertices(
                &mesh.vertices,
                item.transform,
                camera.view_projection,
                n0,
                n1,
                n2,
                local_light,
                light,
                uniform_ortho,
                uniform_scale,
                ambient,
                diffuse,
                look,
                is_authored_look,
                clip_depth,
                half_wf,
                half_hf,
                inst_fog_params,
                &mut self.scratch,
            );

            let mirrored = det < 0.0;
            let scratch = self.scratch.as_slice();
            for indices in mesh.indices.as_chunks::<3>().0 {
                stats.submitted_triangles += 1;
                let v0 = &scratch[indices[0] as usize];
                let v1 = &scratch[indices[1] as usize];
                let v2 = &scratch[indices[2] as usize];
                let union = v0.mask | v1.mask | v2.mask;
                if (union & 0x80) != 0 || (v0.mask & v1.mask & v2.mask) != 0 {
                    continue;
                }
                if union == 0 {
                    stats.clipped_triangles += 1;
                    let (t0, t1, t2) = if mirrored { (v2, v1, v0) } else { (v0, v1, v2) };
                    prepare_screen_tri(
                        t0,
                        t1,
                        t2,
                        true,
                        width,
                        height,
                        half_wf,
                        half_hf,
                        cull_backfaces,
                        clip_depth,
                        inst_fog_params,
                        &mut stats,
                        &mut self.scene,
                    );
                } else {
                    let (mut polygon, count) = clip_triangle([*v0, *v1, *v2], clip_depth, union);
                    if count < 3 {
                        continue;
                    }
                    if mirrored {
                        polygon[..count].reverse();
                    }
                    stats.clipped_triangles += (count - 2) as u64;
                    for i in 1..count - 1 {
                        prepare_screen_tri(
                            &polygon[0],
                            &polygon[i],
                            &polygon[i + 1],
                            false,
                            width,
                            height,
                            half_wf,
                            half_hf,
                            cull_backfaces,
                            clip_depth,
                            inst_fog_params,
                            &mut stats,
                            &mut self.scene,
                        );
                    }
                }
            }
        }

        #[cfg(not(target_arch = "wasm32"))]
        {
            let pixel_count = (width as usize) * (height as usize);
            let req_threads = std::thread::available_parallelism()
                .map(|n| n.get())
                .unwrap_or(1)
                .clamp(1, 8)
                .min(height as usize);
            if req_threads > 1 && pixel_count >= 65_536 && !self.scene.tris.is_empty() {
                let pool = self
                    .pool
                    .get_or_insert_with(|| pool::RasterPool::new(req_threads));
                stats.shaded_pixels += pool.render(
                    &mut self.framebuffer.pixels,
                    &mut self.framebuffer.depth,
                    width,
                    height,
                    clear_color.to_rgba(),
                    fog_params,
                    &mut self.scene,
                );
                return Ok(stats);
            }
        }

        self.framebuffer.clear(clear_color);
        if !self.scene.tris.is_empty() {
            self.scene.sort_and_bin(height, 1);
            stats.shaded_pixels += raster_strip(
                &mut self.framebuffer.pixels,
                &mut self.framebuffer.depth,
                width as usize,
                0,
                height - 1,
                &self.scene.strip_bins[0],
                &self.scene,
                fog_params,
            );
        }
        Ok(stats)
    }
}

#[allow(clippy::too_many_arguments)]
fn transform_vertices(
    vertices: &[crate::Vertex],
    xform: crate::Mat4,
    vp: crate::Mat4,
    n0: Vec3,
    n1: Vec3,
    n2: Vec3,
    local_light: Vec3,
    light: Vec3,
    uniform_ortho: bool,
    uniform_scale: f32,
    ambient: f32,
    diffuse: f32,
    look: crate::Look,
    is_authored_look: bool,
    clip_depth: ClipDepth,
    half_wf: f32,
    half_hf: f32,
    inst_fog: Option<FogParams>,
    out: &mut Vec<ClipVertex>,
) {
    let mut prev_normal = Vec3::NAN;
    let mut prev_lighting = ambient;
    let mut prev_color_in = Color::new(f32::NAN, f32::NAN, f32::NAN, f32::NAN);
    let mut prev_color_out = Vec4::ZERO;
    let mut prev_color_finite = true;

    let mut shade_color = |vn: Vec3, vc: Color| -> (Vec4, bool) {
        if vn == prev_normal && vc == prev_color_in {
            return (prev_color_out, prev_color_finite);
        }
        let lighting = if vn == prev_normal {
            prev_lighting
        } else {
            let d = vn.dot(local_light);
            let n_dot_l = if d <= 0.0 {
                0.0
            } else if uniform_ortho {
                d * uniform_scale
            } else {
                let n = n0 * vn.x + n1 * vn.y + n2 * vn.z;
                let l2 = n.length_squared();
                if l2 > 1.0e-20 && l2 < 1.0e20 {
                    d / l2.sqrt()
                } else {
                    n.normalize_or_zero().dot(light).max(0.0)
                }
            };
            let l = ambient + diffuse * n_dot_l;
            prev_normal = vn;
            prev_lighting = l;
            l
        };
        let raw = Vec4::new(vc.r * lighting, vc.g * lighting, vc.b * lighting, vc.a);
        let shaded = if is_authored_look {
            raw
        } else {
            look.shade(Color::from(raw)).to_vec()
        };
        let fin = shaded.is_finite();
        prev_color_in = vc;
        prev_color_out = shaded;
        prev_color_finite = fin;
        (shaded, fin)
    };

    if let Some(fog) = inst_fog {
        let cam = fog.camera_pos;
        let start_sq = fog.start_sq;
        let tx = xform.x_axis.truncate();
        let ty = xform.y_axis.truncate();
        let tz = xform.z_axis.truncate();
        let tw = xform.w_axis.truncate();
        for vertex in vertices {
            let p = vertex.position;
            let world = tx * p.x + ty * p.y + tz * p.z + tw;
            let clip = vp.x_axis * world.x + vp.y_axis * world.y + vp.z_axis * world.z + vp.w_axis;
            let (color, color_finite) = shade_color(vertex.normal, vertex.color);
            let finite = color_finite && clip.is_finite() && world.is_finite();
            let (mask, inv_w, screen_x, screen_y) = if !finite {
                (0x80_u8, 0.0, 0.0, 0.0)
            } else {
                let m = clip_mask(clip, clip_depth);
                if m == 0 {
                    let iw = clip.w.recip();
                    (
                        0,
                        iw,
                        (clip.x * iw + 1.0) * half_wf,
                        (1.0 - clip.y * iw) * half_hf,
                    )
                } else {
                    (m, 0.0, 0.0, 0.0)
                }
            };
            let fog_far = (world - cam).length_squared() > start_sq;
            out.push(ClipVertex {
                clip,
                world,
                color,
                screen_x,
                screen_y,
                inv_w,
                mask,
                fog_far,
            });
        }
    } else {
        let mvp = vp * xform;
        for vertex in vertices {
            let p = vertex.position;
            let clip = mvp.x_axis * p.x + mvp.y_axis * p.y + mvp.z_axis * p.z + mvp.w_axis;
            let (color, color_finite) = shade_color(vertex.normal, vertex.color);
            let finite = color_finite && clip.is_finite();
            let (mask, inv_w, screen_x, screen_y) = if !finite {
                (0x80_u8, 0.0, 0.0, 0.0)
            } else {
                let m = clip_mask(clip, clip_depth);
                if m == 0 {
                    let iw = clip.w.recip();
                    (
                        0,
                        iw,
                        (clip.x * iw + 1.0) * half_wf,
                        (1.0 - clip.y * iw) * half_hf,
                    )
                } else {
                    (m, 0.0, 0.0, 0.0)
                }
            };
            out.push(ClipVertex {
                clip,
                world: Vec3::ZERO,
                color,
                screen_x,
                screen_y,
                inv_w,
                mask,
                fog_far: false,
            });
        }
    }
}

#[inline]
fn clip_mask(p: Vec4, depth: ClipDepth) -> u8 {
    let near = if depth == ClipDepth::ZeroToOne {
        p.z
    } else {
        p.w + p.z
    };
    u8::from(p.w + p.x < 0.0)
        | (u8::from(p.w - p.x < 0.0) << 1)
        | (u8::from(p.w + p.y < 0.0) << 2)
        | (u8::from(p.w - p.y < 0.0) << 3)
        | (u8::from(near < 0.0) << 4)
        | (u8::from(p.w - p.z < 0.0) << 5)
        | (u8::from(p.w - 1.0e-6 < 0.0) << 6)
}

#[inline]
fn clip_distance(vertex: ClipVertex, plane: usize, depth: ClipDepth) -> f32 {
    let p = vertex.clip;
    match plane {
        0 => p.w + p.x,
        1 => p.w - p.x,
        2 => p.w + p.y,
        3 => p.w - p.y,
        4 => {
            if depth == ClipDepth::ZeroToOne {
                p.z
            } else {
                p.w + p.z
            }
        }
        5 => p.w - p.z,
        _ => p.w - 1.0e-6,
    }
}

/// Seven halfspaces: six clip planes plus w >= epsilon. A clipped triangle needs <= 10 vertices.
fn clip_triangle(
    triangle: [ClipVertex; 3],
    depth: ClipDepth,
    active_planes: u8,
) -> ([ClipVertex; CLIP_VERTEX_CAPACITY], usize) {
    let mut a = [ClipVertex::default(); CLIP_VERTEX_CAPACITY];
    let mut b = a;
    a[..3].copy_from_slice(&triangle);
    let mut count = 3;
    let mut planes_to_check = active_planes;
    for plane in 0..7 {
        if planes_to_check & (1 << plane) == 0 {
            continue;
        }
        let mut next = 0;
        let mut clipped_any = false;
        let mut previous = a[count - 1];
        let mut dp = clip_distance(previous, plane, depth);
        for i in 0..count {
            let current = a[i];
            let dc = clip_distance(current, plane, depth);
            if (dc >= 0.0) != (dp >= 0.0) {
                let ratio = (f64::from(dp) / (f64::from(dp) - f64::from(dc))) as f32;
                if next >= CLIP_VERTEX_CAPACITY {
                    return (a, 0);
                }
                b[next] = previous.lerp(current, ratio.clamp(0.0, 1.0));
                next += 1;
                clipped_any = true;
            }
            if dc >= 0.0 {
                if next >= CLIP_VERTEX_CAPACITY {
                    return (a, 0);
                }
                b[next] = current;
                next += 1;
            }
            previous = current;
            dp = dc;
        }
        if next < 3 {
            return (a, 0);
        }
        if clipped_any {
            planes_to_check = 0x7f;
        }
        std::mem::swap(&mut a, &mut b);
        count = next;
    }
    (a, count)
}

#[inline]
#[allow(clippy::too_many_arguments)]
fn prepare_screen_tri(
    t0: &ClipVertex,
    t1: &ClipVertex,
    t2: &ClipVertex,
    preprojected: bool,
    width: u32,
    height: u32,
    half_wf: f32,
    half_hf: f32,
    cull_backfaces: bool,
    clip_depth: ClipDepth,
    fog_params: Option<FogParams>,
    stats: &mut RenderStats,
    scene: &mut SceneBuffers,
) {
    let (inv_w, screen) = if preprojected {
        (
            [t0.inv_w, t1.inv_w, t2.inv_w],
            [
                vec2(t0.screen_x, t0.screen_y),
                vec2(t1.screen_x, t1.screen_y),
                vec2(t2.screen_x, t2.screen_y),
            ],
        )
    } else {
        let iw = [t0.clip.w.recip(), t1.clip.w.recip(), t2.clip.w.recip()];
        (
            iw,
            [
                vec2(
                    (t0.clip.x * iw[0] + 1.0) * half_wf,
                    (1.0 - t0.clip.y * iw[0]) * half_hf,
                ),
                vec2(
                    (t1.clip.x * iw[1] + 1.0) * half_wf,
                    (1.0 - t1.clip.y * iw[1]) * half_hf,
                ),
                vec2(
                    (t2.clip.x * iw[2] + 1.0) * half_wf,
                    (1.0 - t2.clip.y * iw[2]) * half_hf,
                ),
            ],
        )
    };

    let e1 = screen[1] - screen[0];
    let e2 = screen[2] - screen[0];
    let area = e1.perp_dot(e2);
    if !area.is_finite() || area.abs() < 1.0e-6 || (cull_backfaces && area >= 0.0) {
        return;
    }
    stats.rasterized_triangles += 1;

    let min_xf = screen[0].x.min(screen[1].x).min(screen[2].x);
    let max_xf = screen[0].x.max(screen[1].x).max(screen[2].x);
    let min_yf = screen[0].y.min(screen[1].y).min(screen[2].y);
    let max_yf = screen[0].y.max(screen[1].y).max(screen[2].y);
    let (min_x, max_x, mut min_y, mut max_y) = if preprojected {
        (
            (min_xf as i32).clamp(0, width as i32 - 1),
            (max_xf as i32 + 1).clamp(0, width as i32 - 1),
            (min_yf as i32).clamp(0, height as i32 - 1) as u32,
            (max_yf as i32 + 1).clamp(0, height as i32 - 1) as u32,
        )
    } else {
        (
            (min_xf.floor() as i64).clamp(0, i64::from(width) - 1) as i32,
            (max_xf.ceil() as i64).clamp(0, i64::from(width) - 1) as i32,
            (min_yf.floor() as i64).clamp(0, i64::from(height) - 1) as u32,
            (max_yf.ceil() as i64).clamp(0, i64::from(height) - 1) as u32,
        )
    };

    let sign = if area > 0.0 { 1.0_f64 } else { -1.0_f64 };
    let mut lx = [-1.0_f64; 2];
    let mut ldx = [0.0_f64; 2];
    let mut rx = [f64::from(width) + 1.0; 2];
    let mut rdx = [0.0_f64; 2];
    let mut n_left = 0_usize;
    let mut n_right = 0_usize;
    let edges = [
        (screen[1], screen[2]),
        (screen[2], screen[0]),
        (screen[0], screen[1]),
    ];
    for (pa, pb) in edges {
        let pax = f64::from(pa.x);
        let pay = f64::from(pa.y);
        let dx = f64::from(pb.x) - pax;
        let dy = f64::from(pb.y) - pay;
        let a = -dy * sign;
        if a > 1.0e-20 {
            let slope = dx / dy;
            let x0 = (pax - 0.5) + slope * (0.5 - pay);
            lx[n_left] = x0;
            ldx[n_left] = slope;
            n_left += 1;
        } else if a < -1.0e-20 {
            let slope = dx / dy;
            let x0 = (pax - 0.5) + slope * (0.5 - pay);
            rx[n_right] = x0;
            rdx[n_right] = slope;
            n_right += 1;
        } else {
            let b = dx * sign;
            let y_edge = pay - 0.5;
            if b > 1.0e-20 {
                if y_edge > f64::from(max_y) {
                    return;
                }
                if y_edge > f64::from(min_y) {
                    min_y = y_edge.ceil() as u32;
                }
            } else if b < -1.0e-20 {
                if y_edge < f64::from(min_y) {
                    return;
                }
                if y_edge < f64::from(max_y) {
                    max_y = y_edge.floor() as u32;
                }
            }
        }
    }
    if min_y > max_y {
        return;
    }

    let z0_raw = f64::from(t0.clip.z * inv_w[0]);
    let z1_raw = f64::from(t1.clip.z * inv_w[1]);
    let z2_raw = f64::from(t2.clip.z * inv_w[2]);
    let (z0, z1, z2) = if clip_depth == ClipDepth::NegativeOneToOne {
        (z0_raw * 0.5 + 0.5, z1_raw * 0.5 + 0.5, z2_raw * 0.5 + 0.5)
    } else {
        (z0_raw, z1_raw, z2_raw)
    };
    let e1x = f64::from(screen[1].x) - f64::from(screen[0].x);
    let e1y = f64::from(screen[1].y) - f64::from(screen[0].y);
    let e2x = f64::from(screen[2].x) - f64::from(screen[0].x);
    let e2y = f64::from(screen[2].y) - f64::from(screen[0].y);
    let inv_area64 = 1.0_f64 / (e1x * e2y - e1y * e2x);
    let dz1 = z1 - z0;
    let dz2 = z2 - z0;
    let dz_dx64 = (dz1 * e2y - dz2 * e1y) * inv_area64;
    let dz_dy = (e1x * dz2 - e2x * dz1) * inv_area64;
    let ox0 = 0.5 - f64::from(screen[0].x);
    let oy0 = 0.5 - f64::from(screen[0].y);
    let z_base = z0 + dz_dx64 * ox0 + dz_dy * oy0;
    let dz_dx = dz_dx64 as f32;

    let fog_active = fog_params.is_some() && (t0.fog_far || t1.fog_far || t2.fog_far);
    let same_color = t0.color == t1.color && t0.color == t2.color;

    let shading = if same_color && !fog_active {
        let c = t0.color;
        if c.w <= 0.0 {
            return;
        }
        TriShading::FlatOpaque([
            (c.x.clamp(0.0, 1.0) * 255.0 + 0.5) as u8,
            (c.y.clamp(0.0, 1.0) * 255.0 + 0.5) as u8,
            (c.z.clamp(0.0, 1.0) * 255.0 + 0.5) as u8,
            255,
        ])
    } else if same_color {
        let c = t0.color;
        if c.w <= 0.0 {
            return;
        }
        let fog = fog_params.expect("fog_active requires fog");
        let base_rgb255 = [
            c.x.clamp(0.0, 1.0) * 255.0,
            c.y.clamp(0.0, 1.0) * 255.0,
            c.z.clamp(0.0, 1.0) * 255.0,
        ];
        let rgba = [
            (base_rgb255[0] + 0.5) as u8,
            (base_rgb255[1] + 0.5) as u8,
            (base_rgb255[2] + 0.5) as u8,
            255,
        ];
        let delta_rgb255 = [
            fog.color_rgb255[0] - base_rgb255[0],
            fog.color_rgb255[1] - base_rgb255[1],
            fog.color_rgb255[2] - base_rgb255[2],
        ];
        let inv_area = inv_area64 as f32;
        let ox = 0.5 - screen[0].x;
        let oy = 0.5 - screen[0].y;
        let dq1 = inv_w[1] - inv_w[0];
        let dq2 = inv_w[2] - inv_w[0];
        let dq_dx = (dq1 * e2.y - dq2 * e1.y) * inv_area;
        let dq_dy = (e1.x * dq2 - e2.x * dq1) * inv_area;
        let q_base = inv_w[0] + dq_dx * ox + dq_dy * oy;
        let wq0 = (t0.world - fog.camera_pos) * inv_w[0];
        let dwq1 = (t1.world - fog.camera_pos) * inv_w[1] - wq0;
        let dwq2 = (t2.world - fog.camera_pos) * inv_w[2] - wq0;
        let dwq_dx = (dwq1 * e2.y - dwq2 * e1.y) * inv_area;
        let dwq_dy = (dwq2 * e1.x - dwq1 * e2.x) * inv_area;
        let wq_base = wq0 + dwq_dx * ox + dwq_dy * oy;
        let idx = scene.fog_tris.len() as u32;
        scene.fog_tris.push(FlatFogData {
            rgba,
            fog_rgba: fog.color_rgba,
            base_rgb255,
            delta_rgb255,
            q_base,
            dq_dx,
            dq_dy,
            wq_base,
            dwq_dx,
            dwq_dy,
        });
        TriShading::FlatFog(idx)
    } else {
        let inv_area = inv_area64 as f32;
        let ox = 0.5 - screen[0].x;
        let oy = 0.5 - screen[0].y;
        let dq1 = inv_w[1] - inv_w[0];
        let dq2 = inv_w[2] - inv_w[0];
        let dq_dx = (dq1 * e2.y - dq2 * e1.y) * inv_area;
        let dq_dy = (e1.x * dq2 - e2.x * dq1) * inv_area;
        let q_base = inv_w[0] + dq_dx * ox + dq_dy * oy;
        let cq0 = t0.color * inv_w[0];
        let dcq1 = t1.color * inv_w[1] - cq0;
        let dcq2 = t2.color * inv_w[2] - cq0;
        let dcq_dx = (dcq1 * e2.y - dcq2 * e1.y) * inv_area;
        let dcq_dy = (dcq2 * e1.x - dcq1 * e2.x) * inv_area;
        let cq_base = cq0 + dcq_dx * ox + dcq_dy * oy;
        let (wq_base, dwq_dx, dwq_dy) = if fog_active {
            let wq0 = t0.world * inv_w[0];
            let dwq1 = t1.world * inv_w[1] - wq0;
            let dwq2 = t2.world * inv_w[2] - wq0;
            let dx = (dwq1 * e2.y - dwq2 * e1.y) * inv_area;
            let dy = (dwq2 * e1.x - dwq1 * e2.x) * inv_area;
            (wq0 + dx * ox + dy * oy, dx, dy)
        } else {
            (Vec3::ZERO, Vec3::ZERO, Vec3::ZERO)
        };
        let idx = scene.var_tris.len() as u32;
        scene.var_tris.push(VaryingData {
            fog: fog_active,
            q_base,
            dq_dx,
            dq_dy,
            cq_base,
            dcq_dx,
            dcq_dy,
            wq_base,
            dwq_dx,
            dwq_dy,
        });
        TriShading::Varying(idx)
    };

    let min_z64 = z0.min(z1).min(z2);
    let max_z64 = z0.max(z1).max(z2);
    let z_in_unit = min_z64 >= 1.0e-6 && max_z64 <= 1.0 - 1.0e-6;
    let min_z = (min_z64 as f32).clamp(0.0, 1.0);
    let tri_idx = scene.tris.len() as u32;
    scene
        .order
        .push((u64::from(min_z.to_bits()) << 32) | u64::from(tri_idx));
    scene.tris.push(ScreenTri {
        lx,
        ldx,
        rx,
        rdx,
        z_base,
        dz_dy,
        dz_dx,
        min_x,
        max_x,
        min_y: min_y as u16,
        max_y: max_y as u16,
        shading,
        z_in_unit,
    });
}

#[inline]
#[allow(clippy::too_many_arguments)]
fn span_bounds(
    lx0: f64,
    lx1: f64,
    rx0: f64,
    rx1: f64,
    min_x: i32,
    max_x: i32,
    min_xf: f64,
    max_xf: f64,
) -> Option<(usize, usize)> {
    let x0_f = lx0.max(lx1);
    let x1_f = rx0.min(rx1);
    if x0_f > max_xf || x1_f < min_xf || x0_f > x1_f {
        return None;
    }
    let x0 = if x0_f <= min_xf {
        min_x
    } else {
        x0_f.ceil() as i32
    };
    let x1 = if x1_f >= max_xf {
        max_x
    } else {
        x1_f.floor() as i32
    };
    if x0 <= x1 {
        Some((x0 as usize, x1 as usize))
    } else {
        None
    }
}

#[inline]
fn fill_flat_span(
    d_span: &mut [f32],
    p_span: &mut [[u8; 4]],
    z0: f32,
    z1: f32,
    dz_dx: f32,
    rgba: [u8; 4],
    z_in_unit: bool,
) -> u64 {
    let mut shaded = 0_u64;
    if z_in_unit || ((0.0..=1.0).contains(&z0) && (0.0..=1.0).contains(&z1)) {
        let step8 = dz_dx * 8.0;
        let mut zv = [
            z0,
            z0 + dz_dx,
            z0 + dz_dx * 2.0,
            z0 + dz_dx * 3.0,
            z0 + dz_dx * 4.0,
            z0 + dz_dx * 5.0,
            z0 + dz_dx * 6.0,
            z0 + dz_dx * 7.0,
        ];
        let mut d_chunks = d_span.chunks_exact_mut(8);
        let mut p_chunks = p_span.chunks_exact_mut(8);
        for (dc, pc) in d_chunks.by_ref().zip(p_chunks.by_ref()) {
            let pass = [
                zv[0] < dc[0],
                zv[1] < dc[1],
                zv[2] < dc[2],
                zv[3] < dc[3],
                zv[4] < dc[4],
                zv[5] < dc[5],
                zv[6] < dc[6],
                zv[7] < dc[7],
            ];
            let all = pass[0] & pass[1] & pass[2] & pass[3] & pass[4] & pass[5] & pass[6] & pass[7];
            if all {
                dc.copy_from_slice(&zv);
                pc.fill(rgba);
                shaded += 8;
            } else if pass[0] | pass[1] | pass[2] | pass[3] | pass[4] | pass[5] | pass[6] | pass[7]
            {
                let mut hits = 0_u32;
                for i in 0..8 {
                    if pass[i] {
                        dc[i] = zv[i];
                        pc[i] = rgba;
                        hits += 1;
                    }
                }
                shaded += u64::from(hits);
            }
            for z in &mut zv {
                *z += step8;
            }
        }
        let mut z = zv[0];
        for (d, p) in d_chunks
            .into_remainder()
            .iter_mut()
            .zip(p_chunks.into_remainder().iter_mut())
        {
            if z < *d {
                *d = z;
                *p = rgba;
                shaded += 1;
            }
            z += dz_dx;
        }
    } else {
        let mut z = z0;
        for (d, p) in d_span.iter_mut().zip(p_span.iter_mut()) {
            if z.is_finite() && (0.0..=1.00001).contains(&z) && z < *d {
                *d = z.clamp(0.0, 1.0);
                *p = rgba;
                shaded += 1;
            }
            z += dz_dx;
        }
    }
    shaded
}

#[inline(always)]
fn fog_pixel(fd: &FlatFogData, a: f32) -> [u8; 4] {
    [
        (fd.base_rgb255[0] + fd.delta_rgb255[0] * a + 0.5) as u8,
        (fd.base_rgb255[1] + fd.delta_rgb255[1] * a + 0.5) as u8,
        (fd.base_rgb255[2] + fd.delta_rgb255[2] * a + 0.5) as u8,
        255,
    ]
}

#[inline(always)]
fn write_const_chunk(
    dc: &mut [f32],
    pc: &mut [[u8; 4]],
    zv: &[f32; 8],
    pass: &[bool; 8],
    all: bool,
    rgba: [u8; 4],
) -> u64 {
    if all {
        dc.copy_from_slice(zv);
        pc.fill(rgba);
        8
    } else {
        let mut hits = 0_u32;
        for i in 0..8 {
            if pass[i] {
                dc[i] = zv[i];
                pc[i] = rgba;
                hits += 1;
            }
        }
        u64::from(hits)
    }
}

#[allow(clippy::too_many_arguments)]
fn raster_strip(
    pixels: &mut [[u8; 4]],
    depths: &mut [f32],
    stride: usize,
    y_start: u32,
    y_end: u32,
    bin: &[u32],
    scene: &SceneBuffers,
    fog_params: Option<FogParams>,
) -> u64 {
    let mut shaded = 0_u64;
    for &idx in bin {
        let tri = &scene.tris[idx as usize];
        let ys = u32::from(tri.min_y).max(y_start);
        let ye = u32::from(tri.max_y).min(y_end);
        let ys_f = ys as f32;
        let ys_64 = f64::from(ys);
        let mut lx0 = tri.lx[0] + tri.ldx[0] * ys_64;
        let mut lx1 = tri.lx[1] + tri.ldx[1] * ys_64;
        let mut rx0 = tri.rx[0] + tri.rdx[0] * ys_64;
        let mut rx1 = tri.rx[1] + tri.rdx[1] * ys_64;
        let min_x = tri.min_x;
        let max_x = tri.max_x;
        let min_xf = f64::from(min_x);
        let max_xf = f64::from(max_x);
        let mut z_row = tri.z_base + tri.dz_dy * ys_64;
        let dz_dx = tri.dz_dx;
        let z_in_unit = tri.z_in_unit;

        match tri.shading {
            TriShading::FlatOpaque(rgba) => {
                for y in ys..=ye {
                    if let Some((x0, x1)) =
                        span_bounds(lx0, lx1, rx0, rx1, min_x, max_x, min_xf, max_xf)
                    {
                        let base = (y - y_start) as usize * stride;
                        let z_row_f = z_row as f32;
                        let z0 = z_row_f + dz_dx * (x0 as f32);
                        let z1 = z_row_f + dz_dx * (x1 as f32);
                        shaded += fill_flat_span(
                            &mut depths[base + x0..=base + x1],
                            &mut pixels[base + x0..=base + x1],
                            z0,
                            z1,
                            dz_dx,
                            rgba,
                            z_in_unit,
                        );
                    }
                    lx0 += tri.ldx[0];
                    lx1 += tri.ldx[1];
                    rx0 += tri.rdx[0];
                    rx1 += tri.rdx[1];
                    z_row += tri.dz_dy;
                }
            }
            TriShading::FlatFog(fog_idx) => {
                let fd = scene.fog_tris[fog_idx as usize];
                let fog = fog_params.expect("FlatFog requires fog");
                let mut q_row = fd.q_base + fd.dq_dy * ys_f;
                let mut wq_row = fd.wq_base + fd.dwq_dy * ys_f;
                for y in ys..=ye {
                    if let Some((x0, x1)) =
                        span_bounds(lx0, lx1, rx0, rx1, min_x, max_x, min_xf, max_xf)
                    {
                        let base = (y - y_start) as usize * stride;
                        let d_span = &mut depths[base + x0..=base + x1];
                        let p_span = &mut pixels[base + x0..=base + x1];
                        let x0_f = x0 as f32;
                        let x1_f = x1 as f32;
                        let z_row_f = z_row as f32;
                        let z0 = z_row_f + dz_dx * x0_f;
                        let z1 = z_row_f + dz_dx * x1_f;
                        let qa = q_row + fd.dq_dx * x0_f;
                        let qb = q_row + fd.dq_dx * x1_f;
                        let rqa = wq_row + fd.dwq_dx * x0_f;
                        let rqb = wq_row + fd.dwq_dx * x1_f;
                        if qa > 0.0
                            && qb > 0.0
                            && rqa.length_squared() <= fog.start_sq * qa * qa
                            && rqb.length_squared() <= fog.start_sq * qb * qb
                        {
                            shaded +=
                                fill_flat_span(d_span, p_span, z0, z1, dz_dx, fd.rgba, z_in_unit);
                            lx0 += tri.ldx[0];
                            lx1 += tri.ldx[1];
                            rx0 += tri.rdx[0];
                            rx1 += tri.rdx[1];
                            z_row += tri.dz_dy;
                            q_row += fd.dq_dy;
                            wq_row += fd.dwq_dy;
                            continue;
                        }
                        let z_ok =
                            z_in_unit || ((0.0..=1.0).contains(&z0) && (0.0..=1.0).contains(&z1));
                        if z_ok && qa > 0.0 && qb > 0.0 {
                            let step8_z = dz_dx * 8.0;
                            let step8_q = fd.dq_dx * 8.0;
                            let step8_r = fd.dwq_dx * 8.0;
                            let mut zv = [
                                z0,
                                z0 + dz_dx,
                                z0 + dz_dx * 2.0,
                                z0 + dz_dx * 3.0,
                                z0 + dz_dx * 4.0,
                                z0 + dz_dx * 5.0,
                                z0 + dz_dx * 6.0,
                                z0 + dz_dx * 7.0,
                            ];
                            let mut q_c = qa;
                            let mut r_c = rqa;
                            let mut prev_end_valid = false;
                            let mut prev_end_amt = 0.0_f32;
                            let mut d_chunks = d_span.chunks_exact_mut(8);
                            let mut p_chunks = p_span.chunks_exact_mut(8);
                            for (dc, pc) in d_chunks.by_ref().zip(p_chunks.by_ref()) {
                                let pass = [
                                    zv[0] < dc[0],
                                    zv[1] < dc[1],
                                    zv[2] < dc[2],
                                    zv[3] < dc[3],
                                    zv[4] < dc[4],
                                    zv[5] < dc[5],
                                    zv[6] < dc[6],
                                    zv[7] < dc[7],
                                ];
                                let all = pass[0]
                                    & pass[1]
                                    & pass[2]
                                    & pass[3]
                                    & pass[4]
                                    & pass[5]
                                    & pass[6]
                                    & pass[7];
                                let any = all
                                    | (pass[0]
                                        | pass[1]
                                        | pass[2]
                                        | pass[3]
                                        | pass[4]
                                        | pass[5]
                                        | pass[6]
                                        | pass[7]);
                                if any {
                                    let q_next = q_c + step8_q;
                                    let r_next = r_c + step8_r;
                                    if (q_next - q_c).abs() <= 0.05 * q_c.min(q_next) {
                                        let a0 = if prev_end_valid {
                                            prev_end_amt
                                        } else {
                                            ((r_c.length_squared().sqrt() / q_c - fog.start)
                                                * fog.inv_range)
                                                .clamp(0.0, 1.0)
                                        };
                                        let a8 = ((r_next.length_squared().sqrt() / q_next
                                            - fog.start)
                                            * fog.inv_range)
                                            .clamp(0.0, 1.0);
                                        prev_end_valid = true;
                                        prev_end_amt = a8;
                                        if a0 == 0.0 && a8 == 0.0 {
                                            shaded +=
                                                write_const_chunk(dc, pc, &zv, &pass, all, fd.rgba);
                                        } else if a0 == 1.0 && a8 == 1.0 {
                                            shaded += write_const_chunk(
                                                dc,
                                                pc,
                                                &zv,
                                                &pass,
                                                all,
                                                fd.fog_rgba,
                                            );
                                        } else {
                                            let da = (a8 - a0) * 0.125;
                                            let mut a = a0;
                                            if all {
                                                dc.copy_from_slice(&zv);
                                                for p in pc.iter_mut() {
                                                    *p = fog_pixel(&fd, a);
                                                    a += da;
                                                }
                                                shaded += 8;
                                            } else {
                                                let mut hits = 0_u32;
                                                for i in 0..8 {
                                                    if pass[i] {
                                                        pc[i] = fog_pixel(&fd, a);
                                                        dc[i] = zv[i];
                                                        hits += 1;
                                                    }
                                                    a += da;
                                                }
                                                shaded += u64::from(hits);
                                            }
                                        }
                                    } else {
                                        prev_end_valid = false;
                                        let mut q = q_c;
                                        let mut r = r_c;
                                        let mut hits = 0_u32;
                                        for i in 0..8 {
                                            if pass[i] {
                                                let a = ((r.length_squared().sqrt() / q
                                                    - fog.start)
                                                    * fog.inv_range)
                                                    .clamp(0.0, 1.0);
                                                pc[i] = fog_pixel(&fd, a);
                                                dc[i] = zv[i];
                                                hits += 1;
                                            }
                                            q += fd.dq_dx;
                                            r += fd.dwq_dx;
                                        }
                                        shaded += u64::from(hits);
                                    }
                                } else {
                                    prev_end_valid = false;
                                }
                                for z in &mut zv {
                                    *z += step8_z;
                                }
                                q_c += step8_q;
                                r_c += step8_r;
                            }
                            let mut z = zv[0];
                            let mut q = q_c;
                            let mut r = r_c;
                            for (d, p) in d_chunks
                                .into_remainder()
                                .iter_mut()
                                .zip(p_chunks.into_remainder().iter_mut())
                            {
                                if z < *d {
                                    let a = ((r.length_squared().sqrt() / q - fog.start)
                                        * fog.inv_range)
                                        .clamp(0.0, 1.0);
                                    *p = fog_pixel(&fd, a);
                                    *d = z;
                                    shaded += 1;
                                }
                                z += dz_dx;
                                q += fd.dq_dx;
                                r += fd.dwq_dx;
                            }
                        } else {
                            let mut z = z0;
                            for (offset, (d, p)) in
                                d_span.iter_mut().zip(p_span.iter_mut()).enumerate()
                            {
                                if z.is_finite() && (0.0..=1.00001).contains(&z) && z < *d {
                                    let xf = (x0 + offset) as f32;
                                    let q = q_row + fd.dq_dx * xf;
                                    if q.is_finite() && q > 0.0 {
                                        let rq = wq_row + fd.dwq_dx * xf;
                                        let a = ((rq.length_squared().sqrt() / q - fog.start)
                                            * fog.inv_range)
                                            .clamp(0.0, 1.0);
                                        *p = fog_pixel(&fd, a);
                                        *d = z.clamp(0.0, 1.0);
                                        shaded += 1;
                                    }
                                }
                                z += dz_dx;
                            }
                        }
                    }
                    lx0 += tri.ldx[0];
                    lx1 += tri.ldx[1];
                    rx0 += tri.rdx[0];
                    rx1 += tri.rdx[1];
                    z_row += tri.dz_dy;
                    q_row += fd.dq_dy;
                    wq_row += fd.dwq_dy;
                }
            }
            TriShading::Varying(var_idx) => {
                let vd = scene.var_tris[var_idx as usize];
                let mut q_row = vd.q_base + vd.dq_dy * ys_f;
                let mut cq_row = vd.cq_base + vd.dcq_dy * ys_f;
                let mut wq_row = vd.wq_base + vd.dwq_dy * ys_f;
                for y in ys..=ye {
                    if let Some((x0, x1)) =
                        span_bounds(lx0, lx1, rx0, rx1, min_x, max_x, min_xf, max_xf)
                    {
                        let base = (y - y_start) as usize * stride;
                        let d_span = &mut depths[base + x0..=base + x1];
                        let p_span = &mut pixels[base + x0..=base + x1];
                        let x0_f = x0 as f32;
                        let mut z = z_row as f32 + dz_dx * x0_f;
                        for (offset, (d, p)) in d_span.iter_mut().zip(p_span.iter_mut()).enumerate()
                        {
                            if z.is_finite() && (0.0..=1.00001).contains(&z) && z < *d {
                                let xf = (x0 + offset) as f32;
                                let q = q_row + vd.dq_dx * xf;
                                if q.is_finite() && q > 0.0 {
                                    let inv_q = q.recip();
                                    let mut color = (cq_row + vd.dcq_dx * xf) * inv_q;
                                    if color.w > 0.0 {
                                        if vd.fog
                                            && let Some(fog) = fog_params
                                        {
                                            let pos = (wq_row + vd.dwq_dx * xf) * inv_q;
                                            let amount = ((pos.distance(fog.camera_pos)
                                                - fog.start)
                                                * fog.inv_range)
                                                .clamp(0.0, 1.0);
                                            color = color.lerp(fog.color, amount);
                                        }
                                        color.w = 1.0;
                                        *p = Color::from(color).to_rgba();
                                        *d = z.clamp(0.0, 1.0);
                                        shaded += 1;
                                    }
                                }
                            }
                            z += dz_dx;
                        }
                    }
                    lx0 += tri.ldx[0];
                    lx1 += tri.ldx[1];
                    rx0 += tri.rdx[0];
                    rx1 += tri.rdx[1];
                    z_row += tri.dz_dy;
                    q_row += vd.dq_dy;
                    cq_row += vd.dcq_dy;
                    wq_row += vd.dwq_dy;
                }
            }
        }
    }
    shaded
}
