use crate::graphics::Surface;
use crate::vm::value::ObjRef;

// M3G Constants
pub const CULL_BACK: i32 = 160;
pub const CULL_FRONT: i32 = 161;
pub const CULL_NONE: i32 = 162;

pub const WINDING_CCW: i32 = 168;
pub const WINDING_CW: i32 = 169;

pub const SHADE_FLAT: i32 = 164;
pub const SHADE_SMOOTH: i32 = 165;

pub const LIGHT_AMBIENT: i32 = 128;
pub const LIGHT_DIRECTIONAL: i32 = 129;
pub const LIGHT_OMNI: i32 = 130;
pub const LIGHT_SPOT: i32 = 131;

/// Row-major 4x4 matrix matching JSR-184 M3G `Transform` layout.
#[derive(Debug, Clone, Copy)]
pub struct Mat4 {
    pub m: [f32; 16],
}

impl Default for Mat4 {
    fn default() -> Self {
        Self::identity()
    }
}

impl Mat4 {
    pub fn identity() -> Self {
        Self {
            m: [
                1.0, 0.0, 0.0, 0.0,
                0.0, 1.0, 0.0, 0.0,
                0.0, 0.0, 1.0, 0.0,
                0.0, 0.0, 0.0, 1.0,
            ],
        }
    }

    pub fn mul(&self, rhs: &Self) -> Self {
        let mut out = [0.0f32; 16];
        for r in 0..4 {
            for c in 0..4 {
                out[r * 4 + c] = self.m[r * 4] * rhs.m[c]
                    + self.m[r * 4 + 1] * rhs.m[4 + c]
                    + self.m[r * 4 + 2] * rhs.m[8 + c]
                    + self.m[r * 4 + 3] * rhs.m[12 + c];
            }
        }
        Self { m: out }
    }

    pub fn translation(tx: f32, ty: f32, tz: f32) -> Self {
        Self {
            m: [
                1.0, 0.0, 0.0, tx,
                0.0, 1.0, 0.0, ty,
                0.0, 0.0, 1.0, tz,
                0.0, 0.0, 0.0, 1.0,
            ],
        }
    }

    pub fn scaling(sx: f32, sy: f32, sz: f32) -> Self {
        Self {
            m: [
                sx, 0.0, 0.0, 0.0,
                0.0, sy, 0.0, 0.0,
                0.0, 0.0, sz, 0.0,
                0.0, 0.0, 0.0, 1.0,
            ],
        }
    }

    pub fn rotation(angle_deg: f32, ax: f32, ay: f32, az: f32) -> Self {
        let len = (ax * ax + ay * ay + az * az).sqrt();
        if len < 1e-6 {
            return Self::identity();
        }
        let x = ax / len;
        let y = ay / len;
        let z = az / len;
        let rad = angle_deg.to_radians();
        let c = rad.cos();
        let s = rad.sin();
        let t = 1.0 - c;
        Self {
            m: [
                t * x * x + c,     t * x * y - s * z, t * x * z + s * y, 0.0,
                t * x * y + s * z, t * y * y + c,     t * y * z - s * x, 0.0,
                t * x * z - s * y, t * y * z + s * x, t * z * z + c,     0.0,
                0.0,               0.0,               0.0,               1.0,
            ],
        }
    }

    pub fn perspective(fovy_deg: f32, aspect: f32, near: f32, far: f32) -> Self {
        let f = 1.0 / (fovy_deg.to_radians() * 0.5).tan().max(1e-5);
        let nf = (near - far).min(-1e-5);
        Self {
            m: [
                f / aspect.max(1e-4), 0.0, 0.0, 0.0,
                0.0, f, 0.0, 0.0,
                0.0, 0.0, (far + near) / nf, (2.0 * far * near) / nf,
                0.0, 0.0, -1.0, 0.0,
            ],
        }
    }

    pub fn parallel(height: f32, aspect: f32, near: f32, far: f32) -> Self {
        let h = height.max(1e-4);
        let w = h * aspect.max(1e-4);
        let nf = (near - far).min(-1e-5);
        Self {
            m: [
                2.0 / w, 0.0, 0.0, 0.0,
                0.0, 2.0 / h, 0.0, 0.0,
                0.0, 0.0, 2.0 / nf, (near + far) / nf,
                0.0, 0.0, 0.0, 1.0,
            ],
        }
    }

    pub fn transpose(&self) -> Self {
        let m = &self.m;
        Self {
            m: [
                m[0], m[4], m[8], m[12],
                m[1], m[5], m[9], m[13],
                m[2], m[6], m[10], m[14],
                m[3], m[7], m[11], m[15],
            ],
        }
    }

    /// General 4x4 Gauss-Jordan inverse (returns identity if singular).
    pub fn invert(&self) -> Self {
        let mut a = [0.0f64; 16];
        let mut inv = [0.0f64; 16];
        for i in 0..16 {
            a[i] = self.m[i] as f64;
        }
        for i in 0..4 {
            inv[i * 4 + i] = 1.0;
        }
        for col in 0..4 {
            let mut pivot = col;
            for r in (col + 1)..4 {
                if a[r * 4 + col].abs() > a[pivot * 4 + col].abs() {
                    pivot = r;
                }
            }
            if a[pivot * 4 + col].abs() < 1e-10 {
                return Self::identity();
            }
            if pivot != col {
                for c in 0..4 {
                    a.swap(col * 4 + c, pivot * 4 + c);
                    inv.swap(col * 4 + c, pivot * 4 + c);
                }
            }
            let div = a[col * 4 + col];
            for c in 0..4 {
                a[col * 4 + c] /= div;
                inv[col * 4 + c] /= div;
            }
            for r in 0..4 {
                if r != col {
                    let factor = a[r * 4 + col];
                    for c in 0..4 {
                        a[r * 4 + c] -= factor * a[col * 4 + c];
                        inv[r * 4 + c] -= factor * inv[col * 4 + c];
                    }
                }
            }
        }
        let mut out = [0.0f32; 16];
        for i in 0..16 {
            out[i] = inv[i] as f32;
        }
        Self { m: out }
    }

    #[inline]
    pub fn transform_vec4(&self, x: f32, y: f32, z: f32, w: f32) -> [f32; 4] {
        let m = &self.m;
        [
            m[0] * x + m[1] * y + m[2] * z + m[3] * w,
            m[4] * x + m[5] * y + m[6] * z + m[7] * w,
            m[8] * x + m[9] * y + m[10] * z + m[11] * w,
            m[12] * x + m[13] * y + m[14] * z + m[15] * w,
        ]
    }

    #[inline]
    pub fn transform_normal(&self, nx: f32, ny: f32, nz: f32) -> [f32; 3] {
        let m = &self.m;
        let x = m[0] * nx + m[1] * ny + m[2] * nz;
        let y = m[4] * nx + m[5] * ny + m[6] * nz;
        let z = m[8] * nx + m[9] * ny + m[10] * nz;
        let len = (x * x + y * y + z * z).sqrt().max(1e-6);
        [x / len, y / len, z / len]
    }
}

#[derive(Debug, Clone)]
pub struct M3gTransformable {
    pub translation: [f32; 3],
    pub scale: [f32; 3],
    pub orientation: Mat4,
    pub transform: Mat4,
}

impl Default for M3gTransformable {
    fn default() -> Self {
        Self {
            translation: [0.0, 0.0, 0.0],
            scale: [1.0, 1.0, 1.0],
            orientation: Mat4::identity(),
            transform: Mat4::identity(),
        }
    }
}

impl M3gTransformable {
    pub fn composite_matrix(&self) -> Mat4 {
        let t = Mat4::translation(self.translation[0], self.translation[1], self.translation[2]);
        let s = Mat4::scaling(self.scale[0], self.scale[1], self.scale[2]);
        t.mul(&self.orientation).mul(&s).mul(&self.transform)
    }
}

#[derive(Debug, Clone)]
pub struct M3gVertexArray {
    pub num_vertices: usize,
    pub num_components: usize,
    pub component_size: usize,
    pub data: Vec<f32>,
}

#[derive(Debug, Clone)]
pub struct M3gVertexBuffer {
    pub positions: Option<ObjRef>,
    pub pos_scale: f32,
    pub pos_bias: [f32; 3],
    pub normals: Option<ObjRef>,
    pub colors: Option<ObjRef>,
    pub texcoords: Option<(ObjRef, f32, [f32; 3])>,
    pub default_color: u32,
}

impl Default for M3gVertexBuffer {
    fn default() -> Self {
        Self {
            positions: None,
            pos_scale: 1.0,
            pos_bias: [0.0; 3],
            normals: None,
            colors: None,
            texcoords: None,
            default_color: 0xFFFFFFFF,
        }
    }
}

#[derive(Debug, Clone)]
pub struct M3gIndexBuffer {
    pub strips: Vec<Vec<usize>>,
}

#[derive(Debug, Clone)]
pub struct M3gMaterial {
    pub ambient: u32,
    pub diffuse: u32,
    pub emissive: u32,
    pub specular: u32,
    pub shininess: f32,
    pub vertex_color_tracking: bool,
}

impl Default for M3gMaterial {
    fn default() -> Self {
        Self {
            ambient: 0xFF333333,
            diffuse: 0xFFCCCCCC,
            emissive: 0xFF000000,
            specular: 0xFF000000,
            shininess: 0.0,
            vertex_color_tracking: false,
        }
    }
}

#[derive(Debug, Clone)]
pub struct M3gPolygonMode {
    pub culling: i32,
    pub shading: i32,
    pub winding: i32,
    pub two_sided_lighting: bool,
}

impl Default for M3gPolygonMode {
    fn default() -> Self {
        Self {
            culling: CULL_BACK,
            shading: SHADE_SMOOTH,
            winding: WINDING_CCW,
            two_sided_lighting: false,
        }
    }
}

#[derive(Debug, Clone)]
pub struct M3gAppearance {
    pub material: Option<ObjRef>,
    pub polygon_mode: Option<ObjRef>,
    pub texture: Option<ObjRef>,
    pub layer: i32,
}

impl Default for M3gAppearance {
    fn default() -> Self {
        Self {
            material: None,
            polygon_mode: None,
            texture: None,
            layer: 0,
        }
    }
}

#[derive(Debug, Clone)]
pub struct M3gMesh {
    pub transformable: M3gTransformable,
    pub vertex_buffer: ObjRef,
    pub submeshes: Vec<(ObjRef, Option<ObjRef>)>, // (IndexBuffer, Appearance)
}

#[derive(Debug, Clone)]
pub struct M3gCamera {
    pub transformable: M3gTransformable,
    pub projection: Mat4,
}

impl Default for M3gCamera {
    fn default() -> Self {
        Self {
            transformable: M3gTransformable::default(),
            projection: Mat4::perspective(60.0, 0.75, 0.1, 100.0),
        }
    }
}

#[derive(Debug, Clone)]
pub struct M3gLight {
    pub transformable: M3gTransformable,
    pub mode: i32,
    pub color: u32,
    pub intensity: f32,
}

impl Default for M3gLight {
    fn default() -> Self {
        Self {
            transformable: M3gTransformable::default(),
            mode: LIGHT_DIRECTIONAL,
            color: 0x00FFFFFF,
            intensity: 1.0,
        }
    }
}

#[derive(Debug, Clone)]
pub struct M3gBackground {
    pub color: u32,
    pub color_clear: bool,
    pub depth_clear: bool,
    pub image: Option<ObjRef>,
}

impl Default for M3gBackground {
    fn default() -> Self {
        Self {
            color: 0xFF000000,
            color_clear: true,
            depth_clear: true,
            image: None,
        }
    }
}

#[derive(Debug, Clone)]
pub struct M3gGroup {
    pub transformable: M3gTransformable,
    pub children: Vec<ObjRef>,
    pub background: Option<ObjRef>,
    pub active_camera: Option<ObjRef>,
}

impl Default for M3gGroup {
    fn default() -> Self {
        Self {
            transformable: M3gTransformable::default(),
            children: Vec::new(),
            background: None,
            active_camera: None,
        }
    }
}

#[derive(Debug, Clone)]
pub struct ActiveLight {
    pub mode: i32,
    pub dir_eye: [f32; 3],
    pub color: [f32; 3],
    pub intensity: f32,
}

#[derive(Debug, Clone)]
pub struct Graphics3DState {
    pub bound_graphics: Option<ObjRef>,
    pub viewport_x: i32,
    pub viewport_y: i32,
    pub viewport_w: i32,
    pub viewport_h: i32,
    pub camera_proj: Mat4,
    pub camera_inv_view: Mat4,
    pub lights: Vec<ActiveLight>,
    pub zbuffer: Vec<f32>,
}

impl Default for Graphics3DState {
    fn default() -> Self {
        Self {
            bound_graphics: None,
            viewport_x: 0,
            viewport_y: 0,
            viewport_w: 240,
            viewport_h: 320,
            camera_proj: Mat4::perspective(60.0, 0.75, 0.1, 100.0),
            camera_inv_view: Mat4::identity(),
            lights: Vec::new(),
            zbuffer: vec![f32::INFINITY; 240 * 320],
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Vertex3D {
    pub pos: [f32; 3],
    pub normal: [f32; 3],
    pub color: [f32; 4], // RGBA 0..1
    pub uv: [f32; 2],
}

#[derive(Debug, Clone, Copy)]
struct ProjectedVert {
    sx: f32,
    sy: f32,
    sz: f32,
    inv_w: f32,
    color: [f32; 4],
    uv: [f32; 2],
}

impl Graphics3DState {
    pub fn ensure_zbuffer(&mut self, w: usize, h: usize) {
        if self.zbuffer.len() != w * h {
            self.zbuffer.resize(w * h, f32::INFINITY);
        }
    }

    pub fn clear_depth(&mut self) {
        self.zbuffer.fill(f32::INFINITY);
    }

    #[allow(clippy::too_many_arguments)]
    pub fn draw_triangles(
        &mut self,
        surface: &mut Surface,
        verts: &[Vertex3D],
        triangles: &[(usize, usize, usize)],
        model: &Mat4,
        culling: i32,
        winding: i32,
        material: Option<&M3gMaterial>,
        texture: Option<&Surface>,
    ) {
        let w = surface.width;
        let h = surface.height;
        self.ensure_zbuffer(w, h);

        let mv = self.camera_inv_view.mul(model);
        let mvp = self.camera_proj.mul(&mv);

        let vp_x = self.viewport_x as f32;
        let vp_y = self.viewport_y as f32;
        let vp_w = self.viewport_w.max(1) as f32;
        let vp_h = self.viewport_h.max(1) as f32;

        let project = |v: &Vertex3D| -> Option<ProjectedVert> {
            let clip = mvp.transform_vec4(v.pos[0], v.pos[1], v.pos[2], 1.0);
            if clip[3] <= 0.001 {
                return None;
            }
            let inv_w = 1.0 / clip[3];
            let ndc_x = clip[0] * inv_w;
            let ndc_y = clip[1] * inv_w;
            let ndc_z = clip[2] * inv_w;
            if !ndc_x.is_finite() || !ndc_y.is_finite() || !ndc_z.is_finite() {
                return None;
            }
            let sx = vp_x + (ndc_x * 0.5 + 0.5) * vp_w;
            let sy = vp_y + (0.5 - ndc_y * 0.5) * vp_h;
            let sz = ndc_z * 0.5 + 0.5;

            // Compute lighting
            let lit = compute_vertex_lighting(v, &mv, &self.lights, material);

            Some(ProjectedVert {
                sx,
                sy,
                sz,
                inv_w,
                color: lit,
                uv: v.uv,
            })
        };

        for &(i0, i1, i2) in triangles {
            let (Some(v0), Some(v1), Some(v2)) = (verts.get(i0), verts.get(i1), verts.get(i2))
            else {
                continue;
            };
            let (Some(p0), Some(p1), Some(p2)) = (project(v0), project(v1), project(v2)) else {
                continue;
            };

            // Screen-space signed area: with edge_fn=(p-a)x(b-a) and Y-down, CCW front faces have area > 0
            let area = edge_fn(p0.sx, p0.sy, p1.sx, p1.sy, p2.sx, p2.sy);
            if area.abs() < 0.01 {
                continue;
            }
            let is_front = if winding == WINDING_CCW {
                area > 0.0
            } else {
                area < 0.0
            };
            if (culling == CULL_BACK && !is_front) || (culling == CULL_FRONT && is_front) {
                continue;
            }

            let min_x = p0.sx.min(p1.sx).min(p2.sx).floor().max(0.0) as i32;
            let max_x = p0.sx.max(p1.sx).max(p2.sx).ceil().min((w - 1) as f32) as i32;
            let min_y = p0.sy.min(p1.sy).min(p2.sy).floor().max(0.0) as i32;
            let max_y = p0.sy.max(p1.sy).max(p2.sy).ceil().min((h - 1) as f32) as i32;
            if min_x > max_x || min_y > max_y {
                continue;
            }

            let inv_area = 1.0 / area;
            for py in min_y..=max_y {
                let fy = py as f32 + 0.5;
                for px in min_x..=max_x {
                    let fx = px as f32 + 0.5;
                    let w0 = edge_fn(p1.sx, p1.sy, p2.sx, p2.sy, fx, fy) * inv_area;
                    let w1 = edge_fn(p2.sx, p2.sy, p0.sx, p0.sy, fx, fy) * inv_area;
                    let w2 = edge_fn(p0.sx, p0.sy, p1.sx, p1.sy, fx, fy) * inv_area;
                    if w0 < -1e-4 || w1 < -1e-4 || w2 < -1e-4 {
                        continue;
                    }

                    let z = w0 * p0.sz + w1 * p1.sz + w2 * p2.sz;
                    if z < 0.0 || z > 1.0 {
                        continue;
                    }
                    let idx = py as usize * w + px as usize;
                    if z >= self.zbuffer[idx] {
                        continue;
                    }
                    self.zbuffer[idx] = z;

                    let mut r = w0 * p0.color[0] + w1 * p1.color[0] + w2 * p2.color[0];
                    let mut g = w0 * p0.color[1] + w1 * p1.color[1] + w2 * p2.color[1];
                    let mut b = w0 * p0.color[2] + w1 * p1.color[2] + w2 * p2.color[2];
                    let mut a = w0 * p0.color[3] + w1 * p1.color[3] + w2 * p2.color[3];

                    if let Some(tex) = texture {
                        let denom = (w0 * p0.inv_w + w1 * p1.inv_w + w2 * p2.inv_w).max(1e-6);
                        let u = (w0 * p0.uv[0] * p0.inv_w
                            + w1 * p1.uv[0] * p1.inv_w
                            + w2 * p2.uv[0] * p2.inv_w)
                            / denom;
                        let v_coord = (w0 * p0.uv[1] * p0.inv_w
                            + w1 * p1.uv[1] * p1.inv_w
                            + w2 * p2.uv[1] * p2.inv_w)
                            / denom;
                        let tx = ((u.rem_euclid(1.0)) * (tex.width as f32 - 1.0)).round() as i32;
                        let ty =
                            ((v_coord.rem_euclid(1.0)) * (tex.height as f32 - 1.0)).round() as i32;
                        let tp = tex.get_pixel(tx, ty);
                        let ta = ((tp >> 24) & 0xFF) as f32 / 255.0;
                        let tr = ((tp >> 16) & 0xFF) as f32 / 255.0;
                        let tg = ((tp >> 8) & 0xFF) as f32 / 255.0;
                        let tb = (tp & 0xFF) as f32 / 255.0;
                        r *= tr;
                        g *= tg;
                        b *= tb;
                        a *= ta;
                    }

                    let argb = (((a.clamp(0.0, 1.0) * 255.0) as u32) << 24)
                        | (((r.clamp(0.0, 1.0) * 255.0) as u32) << 16)
                        | (((g.clamp(0.0, 1.0) * 255.0) as u32) << 8)
                        | ((b.clamp(0.0, 1.0) * 255.0) as u32);
                    surface.blend_pixel(px, py, argb);
                }
            }
        }
    }
}

#[inline]
fn edge_fn(ax: f32, ay: f32, bx: f32, by: f32, px: f32, py: f32) -> f32 {
    (px - ax) * (by - ay) - (py - ay) * (bx - ax)
}

fn compute_vertex_lighting(
    v: &Vertex3D,
    mv: &Mat4,
    lights: &[ActiveLight],
    material: Option<&M3gMaterial>,
) -> [f32; 4] {
    let Some(mat) = material else {
        return v.color;
    };
    let diff = if mat.vertex_color_tracking {
        v.color
    } else {
        unpack_argb(mat.diffuse)
    };
    let amb = if mat.vertex_color_tracking {
        [v.color[0] * 0.35, v.color[1] * 0.35, v.color[2] * 0.35]
    } else {
        let a = unpack_argb(mat.ambient);
        [a[0], a[1], a[2]]
    };
    let em = unpack_argb(mat.emissive);

    if lights.is_empty() {
        // Default gentle headlight if material present without explicit lights
        let n = mv.transform_normal(v.normal[0], v.normal[1], v.normal[2]);
        let ndotl = (n[2].abs()).clamp(0.25, 1.0);
        return [
            (em[0] + amb[0] * 0.4 + diff[0] * ndotl).clamp(0.0, 1.0),
            (em[1] + amb[1] * 0.4 + diff[1] * ndotl).clamp(0.0, 1.0),
            (em[2] + amb[2] * 0.4 + diff[2] * ndotl).clamp(0.0, 1.0),
            diff[3],
        ];
    }

    let n = mv.transform_normal(v.normal[0], v.normal[1], v.normal[2]);
    let mut r = em[0];
    let mut g = em[1];
    let mut b = em[2];
    for l in lights {
        if l.mode == LIGHT_AMBIENT {
            r += amb[0] * l.color[0] * l.intensity;
            g += amb[1] * l.color[1] * l.intensity;
            b += amb[2] * l.color[2] * l.intensity;
        } else {
            let dot = (n[0] * l.dir_eye[0] + n[1] * l.dir_eye[1] + n[2] * l.dir_eye[2]).max(0.0);
            r += (amb[0] * 0.25 + diff[0] * dot) * l.color[0] * l.intensity;
            g += (amb[1] * 0.25 + diff[1] * dot) * l.color[1] * l.intensity;
            b += (amb[2] * 0.25 + diff[2] * dot) * l.color[2] * l.intensity;
        }
    }
    [r.clamp(0.0, 1.0), g.clamp(0.0, 1.0), b.clamp(0.0, 1.0), diff[3]]
}

pub fn unpack_argb(argb: u32) -> [f32; 4] {
    let a = ((argb >> 24) & 0xFF) as f32 / 255.0;
    let r = ((argb >> 16) & 0xFF) as f32 / 255.0;
    let g = ((argb >> 8) & 0xFF) as f32 / 255.0;
    let b = (argb & 0xFF) as f32 / 255.0;
    [r, g, b, if a == 0.0 && (argb & 0x00FFFFFF) != 0 { 1.0 } else { a }]
}

pub fn strips_to_triangles(strips: &[Vec<usize>]) -> Vec<(usize, usize, usize)> {
    let mut tris = Vec::new();
    for strip in strips {
        if strip.len() < 3 {
            continue;
        }
        for i in 0..(strip.len() - 2) {
            if i % 2 == 0 {
                tris.push((strip[i], strip[i + 1], strip[i + 2]));
            } else {
                tris.push((strip[i + 1], strip[i], strip[i + 2]));
            }
        }
    }
    tris
}
