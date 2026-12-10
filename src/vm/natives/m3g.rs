use crate::graphics::Surface;
use crate::m3g::{
    ActiveLight, CULL_BACK, M3gAppearance, M3gBackground, M3gCamera, M3gGroup, M3gIndexBuffer,
    M3gLight, M3gMaterial, M3gMesh, M3gPolygonMode, M3gTransformable, M3gVertexArray,
    M3gVertexBuffer, Mat4, Vertex3D, WINDING_CCW, strips_to_triangles, unpack_argb,
};
use crate::vm::heap::{ArrayData, GraphicsTarget, NativeData};
use crate::vm::value::{ObjRef, Value};
use crate::vm::Vm;

fn req_ref(val: Value, ctx: &str) -> Result<ObjRef, String> {
    val.as_ref()?
        .ok_or_else(|| format!("EX:java/lang/NullPointerException:{ctx}"))
}

pub fn dispatch(
    vm: &mut Vm,
    class_name: &str,
    method: &str,
    desc: &str,
    args: Vec<Value>,
) -> Result<Option<Value>, String> {
    if class_name.starts_with("com/mascotcapsule/micro3d/v3/") {
        return dispatch_mascot(vm, class_name, method, desc, args);
    }
    match class_name {
        "javax/microedition/m3g/Graphics3D" => dispatch_g3d(vm, method, desc, args),
        "javax/microedition/m3g/Transform" => dispatch_transform(vm, method, desc, args),
        "javax/microedition/m3g/VertexArray" => dispatch_vertex_array(vm, method, desc, args),
        "javax/microedition/m3g/VertexBuffer" => dispatch_vertex_buffer(vm, method, desc, args),
        "javax/microedition/m3g/TriangleStripArray" | "javax/microedition/m3g/IndexBuffer" => {
            dispatch_index_buffer(vm, method, desc, args)
        }
        "javax/microedition/m3g/Material" => dispatch_material(vm, method, desc, args),
        "javax/microedition/m3g/PolygonMode" => dispatch_polygon_mode(vm, method, desc, args),
        "javax/microedition/m3g/Image2D" => dispatch_image2d(vm, method, desc, args),
        "javax/microedition/m3g/Texture2D" => dispatch_texture2d(vm, method, desc, args),
        "javax/microedition/m3g/Appearance" => dispatch_appearance(vm, method, desc, args),
        "javax/microedition/m3g/Background" => dispatch_background(vm, method, desc, args),
        "javax/microedition/m3g/Camera" => dispatch_camera(vm, method, desc, args),
        "javax/microedition/m3g/Light" => dispatch_light(vm, method, desc, args),
        "javax/microedition/m3g/Mesh" => dispatch_mesh(vm, method, desc, args),
        "javax/microedition/m3g/Group" | "javax/microedition/m3g/World" => {
            dispatch_group(vm, class_name, method, desc, args)
        }
        "javax/microedition/m3g/Transformable" | "javax/microedition/m3g/Node" => {
            dispatch_transformable(vm, method, desc, args)
        }
        "javax/microedition/m3g/Loader" => dispatch_loader(vm, method, desc, args),
        _ => Ok(None),
    }
}

fn dispatch_g3d(
    vm: &mut Vm,
    method: &str,
    desc: &str,
    args: Vec<Value>,
) -> Result<Option<Value>, String> {
    match method {
        "getInstance" => {
            if vm.g3d_obj.is_none() {
                let r = vm.heap.alloc_object(
                    "javax/microedition/m3g/Graphics3D".into(),
                    NativeData::None,
                );
                vm.g3d_obj = Some(r);
            }
            Ok(Some(Value::Ref(vm.g3d_obj)))
        }
        "bindTarget" => {
            let target_ref = req_ref(args[1], "Graphics3D.bindTarget")?;
            vm.g3d.bound_graphics = Some(target_ref);
            let (w, h) = graphics_target_dims(vm, target_ref);
            vm.g3d.viewport_x = 0;
            vm.g3d.viewport_y = 0;
            vm.g3d.viewport_w = w as i32;
            vm.g3d.viewport_h = h as i32;
            vm.g3d.ensure_zbuffer(w, h);
            vm.g3d.clear_depth();
            Ok(None)
        }
        "releaseTarget" => {
            vm.g3d.bound_graphics = None;
            Ok(None)
        }
        "setViewport" => {
            vm.g3d.viewport_x = args[1].as_int()?;
            vm.g3d.viewport_y = args[2].as_int()?;
            vm.g3d.viewport_w = args[3].as_int()?.max(1);
            vm.g3d.viewport_h = args[4].as_int()?.max(1);
            Ok(None)
        }
        "getViewportWidth" => Ok(Some(Value::Int(vm.g3d.viewport_w))),
        "getViewportHeight" => Ok(Some(Value::Int(vm.g3d.viewport_h))),
        "clear" => {
            let bg = args[1]
                .as_ref()?
                .and_then(|r| vm.heap.get_obj(r))
                .and_then(|o| match &o.native {
                    NativeData::M3gBackground(b) => Some(b.clone()),
                    _ => None,
                })
                .unwrap_or_default();
            if bg.depth_clear {
                vm.g3d.clear_depth();
            }
            if bg.color_clear {
                let argb = 0xFF000000 | (bg.color & 0x00FFFFFF);
                if let Some(gref) = vm.g3d.bound_graphics {
                    clear_graphics_surface(vm, gref, argb);
                }
            }
            Ok(None)
        }
        "setCamera" => {
            let cam_ref = args[1].as_ref()?;
            let trans_ref = args[2].as_ref()?;
            if let Some(cr) = cam_ref {
                let proj = vm
                    .heap
                    .get_obj(cr)
                    .and_then(|o| match &o.native {
                        NativeData::M3gCamera(c) => Some(c.projection),
                        _ => None,
                    })
                    .unwrap_or_else(|| Mat4::perspective(60.0, 0.75, 0.1, 100.0));
                let view = trans_ref
                    .and_then(|tr| vm.heap.get_obj(tr))
                    .and_then(|o| match &o.native {
                        NativeData::M3gTransform(m) => Some(*m),
                        _ => None,
                    })
                    .unwrap_or_else(Mat4::identity);
                vm.g3d.camera_proj = proj;
                vm.g3d.camera_inv_view = view.invert();
            }
            Ok(None)
        }
        "resetLights" => {
            vm.g3d.lights.clear();
            Ok(None)
        }
        "addLight" => {
            let light_ref = req_ref(args[1], "Graphics3D.addLight")?;
            let trans_ref = args[2].as_ref()?;
            let l = vm
                .heap
                .get_obj(light_ref)
                .and_then(|o| match &o.native {
                    NativeData::M3gLight(l) => Some(l.clone()),
                    _ => None,
                })
                .unwrap_or_default();
            let lmat = trans_ref
                .and_then(|tr| vm.heap.get_obj(tr))
                .and_then(|o| match &o.native {
                    NativeData::M3gTransform(m) => Some(*m),
                    _ => None,
                })
                .unwrap_or_else(Mat4::identity);
            let mv_light = vm.g3d.camera_inv_view.mul(&lmat);
            // M3G directional lights shine along -Z in local space; vector toward light is +Z
            let dir_eye = mv_light.transform_normal(0.0, 0.0, 1.0);
            let col = unpack_argb(0xFF000000 | l.color);
            let idx = vm.g3d.lights.len() as i32;
            vm.g3d.lights.push(ActiveLight {
                mode: l.mode,
                dir_eye,
                color: [col[0], col[1], col[2]],
                intensity: l.intensity,
            });
            Ok(Some(Value::Int(idx)))
        }
        "render" => {
            if desc == "(Ljavax/microedition/m3g/World;)V" {
                let world_ref = req_ref(args[1], "Graphics3D.render(World)")?;
                render_world(vm, world_ref)?;
            } else if desc.starts_with("(Ljavax/microedition/m3g/Node;") {
                let node_ref = req_ref(args[1], "Graphics3D.render(Node)")?;
                let trans = args[2]
                    .as_ref()?
                    .and_then(|tr| vm.heap.get_obj(tr))
                    .and_then(|o| match &o.native {
                        NativeData::M3gTransform(m) => Some(*m),
                        _ => None,
                    })
                    .unwrap_or_else(Mat4::identity);
                render_node_recursive(vm, node_ref, trans)?;
            } else if desc.starts_with("(Ljavax/microedition/m3g/VertexBuffer;") {
                let vb_ref = req_ref(args[1], "Graphics3D.render(VB)")?;
                let ib_ref = req_ref(args[2], "Graphics3D.render(IB)")?;
                let app_ref = args[3].as_ref()?;
                let trans = args[4]
                    .as_ref()?
                    .and_then(|tr| vm.heap.get_obj(tr))
                    .and_then(|o| match &o.native {
                        NativeData::M3gTransform(m) => Some(*m),
                        _ => None,
                    })
                    .unwrap_or_else(Mat4::identity);
                render_submesh(vm, vb_ref, ib_ref, app_ref, trans)?;
            }
            Ok(None)
        }
        _ => Ok(None),
    }
}

fn render_world(vm: &mut Vm, world_ref: ObjRef) -> Result<(), String> {
    let Some(world) = vm.heap.get_obj(world_ref).and_then(|o| match &o.native {
        NativeData::M3gGroup(g) => Some(g.clone()),
        _ => None,
    }) else {
        return Ok(());
    };

    // 1. Clear background
    let bg = world
        .background
        .and_then(|r| vm.heap.get_obj(r))
        .and_then(|o| match &o.native {
            NativeData::M3gBackground(b) => Some(b.clone()),
            _ => None,
        })
        .unwrap_or_default();
    if bg.depth_clear {
        vm.g3d.clear_depth();
    }
    if bg.color_clear {
        if let Some(gref) = vm.g3d.bound_graphics {
            clear_graphics_surface(vm, gref, 0xFF000000 | (bg.color & 0x00FFFFFF));
        }
    }

    // 2. Setup active camera
    if let Some(cam_ref) = world.active_camera {
        if let Some(cam) = vm.heap.get_obj(cam_ref).and_then(|o| match &o.native {
            NativeData::M3gCamera(c) => Some(c.clone()),
            _ => None,
        }) {
            vm.g3d.camera_proj = cam.projection;
            vm.g3d.camera_inv_view = cam.transformable.composite_matrix().invert();
        }
    }

    // 3. Collect lights in world
    vm.g3d.lights.clear();
    collect_lights_recursive(vm, world_ref, Mat4::identity());

    // 4. Render scene graph
    render_node_recursive(vm, world_ref, Mat4::identity())
}

fn collect_lights_recursive(vm: &mut Vm, node_ref: ObjRef, parent_mat: Mat4) {
    let native = vm.heap.get_obj(node_ref).map(|o| o.native.clone());
    match native {
        Some(NativeData::M3gGroup(g)) => {
            let mat = parent_mat.mul(&g.transformable.composite_matrix());
            for child in g.children {
                collect_lights_recursive(vm, child, mat);
            }
        }
        Some(NativeData::M3gLight(l)) => {
            let mat = parent_mat.mul(&l.transformable.composite_matrix());
            let mv_light = vm.g3d.camera_inv_view.mul(&mat);
            let dir_eye = mv_light.transform_normal(0.0, 0.0, 1.0);
            let col = unpack_argb(0xFF000000 | l.color);
            vm.g3d.lights.push(ActiveLight {
                mode: l.mode,
                dir_eye,
                color: [col[0], col[1], col[2]],
                intensity: l.intensity,
            });
        }
        _ => {}
    }
}

fn render_node_recursive(vm: &mut Vm, node_ref: ObjRef, parent_mat: Mat4) -> Result<(), String> {
    let native = vm.heap.get_obj(node_ref).map(|o| o.native.clone());
    match native {
        Some(NativeData::M3gGroup(g)) => {
            let mat = parent_mat.mul(&g.transformable.composite_matrix());
            for child in g.children {
                render_node_recursive(vm, child, mat)?;
            }
        }
        Some(NativeData::M3gMesh(m)) => {
            let mat = parent_mat.mul(&m.transformable.composite_matrix());
            for (ib_ref, app_ref) in m.submeshes {
                render_submesh(vm, m.vertex_buffer, ib_ref, app_ref, mat)?;
            }
        }
        _ => {}
    }
    Ok(())
}

fn render_submesh(
    vm: &mut Vm,
    vb_ref: ObjRef,
    ib_ref: ObjRef,
    app_ref: Option<ObjRef>,
    model: Mat4,
) -> Result<(), String> {
    let Some(gref) = vm.g3d.bound_graphics else {
        return Ok(());
    };
    let Some(vb) = vm.heap.get_obj(vb_ref).and_then(|o| match &o.native {
        NativeData::M3gVertexBuffer(v) => Some(v.clone()),
        _ => None,
    }) else {
        return Ok(());
    };
    let Some(pos_ref) = vb.positions else {
        return Ok(());
    };
    let Some(pos_arr) = vm.heap.get_obj(pos_ref).and_then(|o| match &o.native {
        NativeData::M3gVertexArray(a) => Some(a.clone()),
        _ => None,
    }) else {
        return Ok(());
    };
    let Some(ib) = vm.heap.get_obj(ib_ref).and_then(|o| match &o.native {
        NativeData::M3gIndexBuffer(i) => Some(i.clone()),
        _ => None,
    }) else {
        return Ok(());
    };

    let norm_arr = vb.normals.and_then(|r| {
        vm.heap.get_obj(r).and_then(|o| match &o.native {
            NativeData::M3gVertexArray(a) => Some(a.clone()),
            _ => None,
        })
    });
    let col_arr = vb.colors.and_then(|r| {
        vm.heap.get_obj(r).and_then(|o| match &o.native {
            NativeData::M3gVertexArray(a) => Some(a.clone()),
            _ => None,
        })
    });
    let uv_info = vb.texcoords.and_then(|(r, scale, bias)| {
        vm.heap.get_obj(r).and_then(|o| match &o.native {
            NativeData::M3gVertexArray(a) => Some((a.clone(), scale, bias)),
            _ => None,
        })
    });

    let def_col = unpack_argb(vb.default_color);
    let mut verts = Vec::with_capacity(pos_arr.num_vertices);
    for i in 0..pos_arr.num_vertices {
        let pc = pos_arr.num_components;
        let px = pos_arr.data.get(i * pc).copied().unwrap_or(0.0) * vb.pos_scale + vb.pos_bias[0];
        let py =
            pos_arr.data.get(i * pc + 1).copied().unwrap_or(0.0) * vb.pos_scale + vb.pos_bias[1];
        let pz = if pc >= 3 {
            pos_arr.data.get(i * pc + 2).copied().unwrap_or(0.0) * vb.pos_scale + vb.pos_bias[2]
        } else {
            0.0
        };

        let normal = if let Some(na) = &norm_arr {
            let nc = na.num_components;
            let nx = na.data.get(i * nc).copied().unwrap_or(0.0);
            let ny = na.data.get(i * nc + 1).copied().unwrap_or(0.0);
            let nz = na.data.get(i * nc + 2).copied().unwrap_or(1.0);
            let len = (nx * nx + ny * ny + nz * nz).sqrt().max(1e-6);
            [nx / len, ny / len, nz / len]
        } else {
            [0.0, 0.0, 1.0]
        };

        let color = if let Some(ca) = &col_arr {
            let cc = ca.num_components;
            let to_u8_f = |v: f32| -> f32 {
                let u = if v < 0.0 { v + 256.0 } else { v };
                (u / 255.0).clamp(0.0, 1.0)
            };
            let r = to_u8_f(ca.data.get(i * cc).copied().unwrap_or(255.0));
            let g = to_u8_f(ca.data.get(i * cc + 1).copied().unwrap_or(255.0));
            let b = to_u8_f(ca.data.get(i * cc + 2).copied().unwrap_or(255.0));
            let a = if cc >= 4 {
                to_u8_f(ca.data.get(i * cc + 3).copied().unwrap_or(255.0))
            } else {
                1.0
            };
            [r, g, b, a]
        } else {
            def_col
        };

        let uv = if let Some((ua, us, ub)) = &uv_info {
            let uc = ua.num_components;
            let u = ua.data.get(i * uc).copied().unwrap_or(0.0) * *us + ub[0];
            let v = ua.data.get(i * uc + 1).copied().unwrap_or(0.0) * *us + ub[1];
            [u, v]
        } else {
            [0.0, 0.0]
        };

        verts.push(Vertex3D {
            pos: [px, py, pz],
            normal,
            color,
            uv,
        });
    }

    let app = app_ref
        .and_then(|r| vm.heap.get_obj(r))
        .and_then(|o| match &o.native {
            NativeData::M3gAppearance(a) => Some(a.clone()),
            _ => None,
        });
    let material = app
        .as_ref()
        .and_then(|a| a.material)
        .and_then(|r| vm.heap.get_obj(r))
        .and_then(|o| match &o.native {
            NativeData::M3gMaterial(m) => Some(m.clone()),
            _ => None,
        });
    let poly = app
        .as_ref()
        .and_then(|a| a.polygon_mode)
        .and_then(|r| vm.heap.get_obj(r))
        .and_then(|o| match &o.native {
            NativeData::M3gPolygonMode(p) => Some(p.clone()),
            _ => None,
        });
    let texture = app
        .as_ref()
        .and_then(|a| a.texture)
        .and_then(|r| vm.heap.get_obj(r))
        .and_then(|o| match &o.native {
            NativeData::M3gTexture2D { image, .. } => vm.heap.get_obj(*image),
            _ => None,
        })
        .and_then(|o| match &o.native {
            NativeData::M3gImage2D { surface, .. } => Some(surface.clone()),
            NativeData::Image(s) => Some(s.clone()),
            _ => None,
        });

    let culling = poly.as_ref().map(|p| p.culling).unwrap_or(CULL_BACK);
    let winding = poly.as_ref().map(|p| p.winding).unwrap_or(WINDING_CCW);
    let tris = strips_to_triangles(&ib.strips);

    let target = match vm.heap.get_obj(gref).map(|o| &o.native) {
        Some(NativeData::Graphics { target, .. }) => target.clone(),
        _ => return Ok(()),
    };
    match target {
        GraphicsTarget::Screen => {
            vm.g3d.draw_triangles(
                &mut vm.screen,
                &verts,
                &tris,
                &model,
                culling,
                winding,
                material.as_ref(),
                texture.as_ref(),
            );
        }
        GraphicsTarget::Image(img_ref) => {
            let mut surf = match vm.heap.get_obj(img_ref).map(|o| &o.native) {
                Some(NativeData::Image(s)) => s.clone(),
                _ => return Ok(()),
            };
            vm.g3d.draw_triangles(
                &mut surf,
                &verts,
                &tris,
                &model,
                culling,
                winding,
                material.as_ref(),
                texture.as_ref(),
            );
            if let Some(o) = vm.heap.get_obj_mut(img_ref) {
                o.native = NativeData::Image(surf);
            }
        }
    }
    Ok(())
}

fn graphics_target_dims(vm: &Vm, gref: ObjRef) -> (usize, usize) {
    match vm.heap.get_obj(gref).map(|o| &o.native) {
        Some(NativeData::Graphics {
            target: GraphicsTarget::Image(img_ref),
            ..
        }) => match vm.heap.get_obj(*img_ref).map(|o| &o.native) {
            Some(NativeData::Image(s)) => (s.width, s.height),
            _ => (vm.screen.width, vm.screen.height),
        },
        _ => (vm.screen.width, vm.screen.height),
    }
}

fn clear_graphics_surface(vm: &mut Vm, gref: ObjRef, argb: u32) {
    let target = match vm.heap.get_obj(gref).map(|o| &o.native) {
        Some(NativeData::Graphics { target, .. }) => target.clone(),
        _ => return,
    };
    match target {
        GraphicsTarget::Screen => vm.screen.clear(argb),
        GraphicsTarget::Image(img_ref) => {
            if let Some(o) = vm.heap.get_obj_mut(img_ref) {
                if let NativeData::Image(s) = &mut o.native {
                    s.clear(argb);
                }
            }
        }
    }
}

fn dispatch_transform(
    vm: &mut Vm,
    method: &str,
    desc: &str,
    args: Vec<Value>,
) -> Result<Option<Value>, String> {
    let this = req_ref(args[0], "Transform")?;
    match method {
        "<init>" => {
            let mat = if desc == "(Ljavax/microedition/m3g/Transform;)V" {
                args[1]
                    .as_ref()?
                    .and_then(|r| vm.heap.get_obj(r))
                    .and_then(|o| match &o.native {
                        NativeData::M3gTransform(m) => Some(*m),
                        _ => None,
                    })
                    .unwrap_or_else(Mat4::identity)
            } else {
                Mat4::identity()
            };
            if let Some(o) = vm.heap.get_obj_mut(this) {
                o.native = NativeData::M3gTransform(mat);
            }
            Ok(None)
        }
        "setIdentity" => {
            if let Some(o) = vm.heap.get_obj_mut(this) {
                o.native = NativeData::M3gTransform(Mat4::identity());
            }
            Ok(None)
        }
        "set" => {
            let mat = if desc == "([F)V" {
                let arr = req_ref(args[1], "Transform.set(float[])")?;
                let mut m = [0.0f32; 16];
                if let Some(ArrayData::Float(v)) = vm.heap.get_array(arr).map(|a| &a.data) {
                    for i in 0..16.min(v.len()) {
                        m[i] = v[i];
                    }
                }
                Mat4 { m }
            } else {
                let src = req_ref(args[1], "Transform.set(Transform)")?;
                vm.heap
                    .get_obj(src)
                    .and_then(|o| match &o.native {
                        NativeData::M3gTransform(m) => Some(*m),
                        _ => None,
                    })
                    .unwrap_or_else(Mat4::identity)
            };
            if let Some(o) = vm.heap.get_obj_mut(this) {
                o.native = NativeData::M3gTransform(mat);
            }
            Ok(None)
        }
        "get" => {
            let arr = req_ref(args[1], "Transform.get")?;
            let m = vm
                .heap
                .get_obj(this)
                .and_then(|o| match &o.native {
                    NativeData::M3gTransform(m) => Some(m.m),
                    _ => None,
                })
                .unwrap_or_else(|| Mat4::identity().m);
            if let Some(a) = vm.heap.get_array_mut(arr) {
                if let ArrayData::Float(v) = &mut a.data {
                    for i in 0..16.min(v.len()) {
                        v[i] = m[i];
                    }
                }
            }
            Ok(None)
        }
        "postTranslate" => {
            let t = Mat4::translation(args[1].as_float()?, args[2].as_float()?, args[3].as_float()?);
            if let Some(o) = vm.heap.get_obj_mut(this) {
                if let NativeData::M3gTransform(m) = &mut o.native {
                    *m = m.mul(&t);
                }
            }
            Ok(None)
        }
        "postScale" => {
            let s = Mat4::scaling(args[1].as_float()?, args[2].as_float()?, args[3].as_float()?);
            if let Some(o) = vm.heap.get_obj_mut(this) {
                if let NativeData::M3gTransform(m) = &mut o.native {
                    *m = m.mul(&s);
                }
            }
            Ok(None)
        }
        "postRotate" => {
            let r = Mat4::rotation(
                args[1].as_float()?,
                args[2].as_float()?,
                args[3].as_float()?,
                args[4].as_float()?,
            );
            if let Some(o) = vm.heap.get_obj_mut(this) {
                if let NativeData::M3gTransform(m) = &mut o.native {
                    *m = m.mul(&r);
                }
            }
            Ok(None)
        }
        "postMultiply" => {
            let rhs_ref = req_ref(args[1], "Transform.postMultiply")?;
            let rhs = vm
                .heap
                .get_obj(rhs_ref)
                .and_then(|o| match &o.native {
                    NativeData::M3gTransform(m) => Some(*m),
                    _ => None,
                })
                .unwrap_or_else(Mat4::identity);
            if let Some(o) = vm.heap.get_obj_mut(this) {
                if let NativeData::M3gTransform(m) = &mut o.native {
                    *m = m.mul(&rhs);
                }
            }
            Ok(None)
        }
        "invert" => {
            if let Some(o) = vm.heap.get_obj_mut(this) {
                if let NativeData::M3gTransform(m) = &mut o.native {
                    *m = m.invert();
                }
            }
            Ok(None)
        }
        "transpose" => {
            if let Some(o) = vm.heap.get_obj_mut(this) {
                if let NativeData::M3gTransform(m) = &mut o.native {
                    *m = m.transpose();
                }
            }
            Ok(None)
        }
        _ => Ok(None),
    }
}

fn dispatch_vertex_array(
    vm: &mut Vm,
    method: &str,
    desc: &str,
    args: Vec<Value>,
) -> Result<Option<Value>, String> {
    let this = req_ref(args[0], "VertexArray")?;
    match method {
        "<init>" => {
            let num_verts = args[1].as_int()?.max(0) as usize;
            let num_comps = args[2].as_int()?.max(1) as usize;
            let comp_size = args[3].as_int()?.max(1) as usize;
            if let Some(o) = vm.heap.get_obj_mut(this) {
                o.native = NativeData::M3gVertexArray(M3gVertexArray {
                    num_vertices: num_verts,
                    num_components: num_comps,
                    component_size: comp_size,
                    data: vec![0.0; num_verts * num_comps],
                });
            }
            Ok(None)
        }
        "set" => {
            let first = args[1].as_int()?.max(0) as usize;
            let count = args[2].as_int()?.max(0) as usize;
            let arr_ref = req_ref(args[3], "VertexArray.set")?;
            let vals: Vec<f32> = match (desc, vm.heap.get_array(arr_ref).map(|a| &a.data)) {
                (_, Some(ArrayData::Byte(v))) => v.iter().map(|&b| b as f32).collect(),
                (_, Some(ArrayData::Short(v))) => v.iter().map(|&s| s as f32).collect(),
                (_, Some(ArrayData::Float(v))) => v.clone(),
                _ => Vec::new(),
            };
            if let Some(o) = vm.heap.get_obj_mut(this) {
                if let NativeData::M3gVertexArray(va) = &mut o.native {
                    let start = first * va.num_components;
                    let total = count * va.num_components;
                    for i in 0..total.min(vals.len()) {
                        if start + i < va.data.len() {
                            va.data[start + i] = vals[i];
                        }
                    }
                }
            }
            Ok(None)
        }
        "getVertexCount" => {
            let n = match vm.heap.get_obj(this).map(|o| &o.native) {
                Some(NativeData::M3gVertexArray(va)) => va.num_vertices as i32,
                _ => 0,
            };
            Ok(Some(Value::Int(n)))
        }
        _ => Ok(None),
    }
}

fn dispatch_vertex_buffer(
    vm: &mut Vm,
    method: &str,
    _desc: &str,
    args: Vec<Value>,
) -> Result<Option<Value>, String> {
    let this = req_ref(args[0], "VertexBuffer")?;
    match method {
        "<init>" => {
            if let Some(o) = vm.heap.get_obj_mut(this) {
                o.native = NativeData::M3gVertexBuffer(M3gVertexBuffer::default());
            }
            Ok(None)
        }
        "setPositions" => {
            let pos = args[1].as_ref()?;
            let scale = args[2].as_float()?;
            let mut bias = [0.0f32; 3];
            if let Some(arr) = args[3].as_ref()? {
                if let Some(ArrayData::Float(v)) = vm.heap.get_array(arr).map(|a| &a.data) {
                    for i in 0..3.min(v.len()) {
                        bias[i] = v[i];
                    }
                }
            }
            if let Some(o) = vm.heap.get_obj_mut(this) {
                if let NativeData::M3gVertexBuffer(vb) = &mut o.native {
                    vb.positions = pos;
                    vb.pos_scale = scale;
                    vb.pos_bias = bias;
                }
            }
            Ok(None)
        }
        "setNormals" => {
            let n = args[1].as_ref()?;
            if let Some(o) = vm.heap.get_obj_mut(this) {
                if let NativeData::M3gVertexBuffer(vb) = &mut o.native {
                    vb.normals = n;
                }
            }
            Ok(None)
        }
        "setColors" => {
            let c = args[1].as_ref()?;
            if let Some(o) = vm.heap.get_obj_mut(this) {
                if let NativeData::M3gVertexBuffer(vb) = &mut o.native {
                    vb.colors = c;
                }
            }
            Ok(None)
        }
        "setTexCoords" => {
            let tc = args[2].as_ref()?;
            let scale = args[3].as_float()?;
            let mut bias = [0.0f32; 3];
            if let Some(arr) = args[4].as_ref()? {
                if let Some(ArrayData::Float(v)) = vm.heap.get_array(arr).map(|a| &a.data) {
                    for i in 0..3.min(v.len()) {
                        bias[i] = v[i];
                    }
                }
            }
            if let Some(o) = vm.heap.get_obj_mut(this) {
                if let NativeData::M3gVertexBuffer(vb) = &mut o.native {
                    vb.texcoords = tc.map(|r| (r, scale, bias));
                }
            }
            Ok(None)
        }
        "setDefaultColor" => {
            let argb = args[1].as_int()? as u32;
            if let Some(o) = vm.heap.get_obj_mut(this) {
                if let NativeData::M3gVertexBuffer(vb) = &mut o.native {
                    vb.default_color = argb;
                }
            }
            Ok(None)
        }
        _ => Ok(None),
    }
}

fn dispatch_index_buffer(
    vm: &mut Vm,
    method: &str,
    desc: &str,
    args: Vec<Value>,
) -> Result<Option<Value>, String> {
    let this = req_ref(args[0], "TriangleStripArray")?;
    if method == "<init>" {
        let mut strips = Vec::new();
        if desc == "([I[I)V" {
            let idx_ref = req_ref(args[1], "TSA indices")?;
            let len_ref = req_ref(args[2], "TSA lengths")?;
            let indices = match vm.heap.get_array(idx_ref).map(|a| &a.data) {
                Some(ArrayData::Int(v)) => v.clone(),
                _ => Vec::new(),
            };
            let lengths = match vm.heap.get_array(len_ref).map(|a| &a.data) {
                Some(ArrayData::Int(v)) => v.clone(),
                _ => Vec::new(),
            };
            let mut pos = 0usize;
            for l in lengths {
                let lu = l.max(0) as usize;
                let end = (pos + lu).min(indices.len());
                strips.push(indices[pos..end].iter().map(|&x| x.max(0) as usize).collect());
                pos = end;
            }
        } else if desc == "(I[I)V" {
            let mut cur = args[1].as_int()?.max(0) as usize;
            let len_ref = req_ref(args[2], "TSA lengths")?;
            let lengths = match vm.heap.get_array(len_ref).map(|a| &a.data) {
                Some(ArrayData::Int(v)) => v.clone(),
                _ => Vec::new(),
            };
            for l in lengths {
                let lu = l.max(0) as usize;
                strips.push((cur..cur + lu).collect());
                cur += lu;
            }
        }
        if let Some(o) = vm.heap.get_obj_mut(this) {
            o.native = NativeData::M3gIndexBuffer(M3gIndexBuffer { strips });
        }
    }
    Ok(None)
}

fn dispatch_material(
    vm: &mut Vm,
    method: &str,
    _desc: &str,
    args: Vec<Value>,
) -> Result<Option<Value>, String> {
    let this = req_ref(args[0], "Material")?;
    match method {
        "<init>" => {
            if let Some(o) = vm.heap.get_obj_mut(this) {
                o.native = NativeData::M3gMaterial(M3gMaterial::default());
            }
        }
        "setColor" => {
            let target = args[1].as_int()?;
            let argb = args[2].as_int()? as u32;
            if let Some(o) = vm.heap.get_obj_mut(this) {
                if let NativeData::M3gMaterial(m) = &mut o.native {
                    if (target & 1024) != 0 {
                        m.ambient = argb;
                    }
                    if (target & 2048) != 0 {
                        m.diffuse = argb;
                    }
                    if (target & 4096) != 0 {
                        m.emissive = argb;
                    }
                    if (target & 8192) != 0 {
                        m.specular = argb;
                    }
                }
            }
        }
        "setShininess" => {
            let s = args[1].as_float()?;
            if let Some(o) = vm.heap.get_obj_mut(this) {
                if let NativeData::M3gMaterial(m) = &mut o.native {
                    m.shininess = s;
                }
            }
        }
        "setVertexColorTrackingEnable" => {
            let en = args[1].as_int()? != 0;
            if let Some(o) = vm.heap.get_obj_mut(this) {
                if let NativeData::M3gMaterial(m) = &mut o.native {
                    m.vertex_color_tracking = en;
                }
            }
        }
        _ => {}
    }
    Ok(None)
}

fn dispatch_polygon_mode(
    vm: &mut Vm,
    method: &str,
    _desc: &str,
    args: Vec<Value>,
) -> Result<Option<Value>, String> {
    let this = req_ref(args[0], "PolygonMode")?;
    match method {
        "<init>" => {
            if let Some(o) = vm.heap.get_obj_mut(this) {
                o.native = NativeData::M3gPolygonMode(M3gPolygonMode::default());
            }
        }
        "setCulling" => {
            let c = args[1].as_int()?;
            if let Some(o) = vm.heap.get_obj_mut(this) {
                if let NativeData::M3gPolygonMode(p) = &mut o.native {
                    p.culling = c;
                }
            }
        }
        "setShading" => {
            let s = args[1].as_int()?;
            if let Some(o) = vm.heap.get_obj_mut(this) {
                if let NativeData::M3gPolygonMode(p) = &mut o.native {
                    p.shading = s;
                }
            }
        }
        "setWinding" => {
            let w = args[1].as_int()?;
            if let Some(o) = vm.heap.get_obj_mut(this) {
                if let NativeData::M3gPolygonMode(p) = &mut o.native {
                    p.winding = w;
                }
            }
        }
        "setTwoSidedLightingEnable" => {
            let b = args[1].as_int()? != 0;
            if let Some(o) = vm.heap.get_obj_mut(this) {
                if let NativeData::M3gPolygonMode(p) = &mut o.native {
                    p.two_sided_lighting = b;
                }
            }
        }
        _ => {}
    }
    Ok(None)
}

fn dispatch_image2d(
    vm: &mut Vm,
    method: &str,
    desc: &str,
    args: Vec<Value>,
) -> Result<Option<Value>, String> {
    let this = req_ref(args[0], "Image2D")?;
    match method {
        "<init>" => {
            let fmt = args[1].as_int()?;
            let surf = if desc == "(ILjava/lang/Object;)V" {
                let img_ref = req_ref(args[2], "Image2D(fmt, Image)")?;
                match vm.heap.get_obj(img_ref).map(|o| &o.native) {
                    Some(NativeData::Image(s)) => s.clone(),
                    _ => Surface::new(1, 1, 0xFFFFFFFF, false),
                }
            } else {
                let w = args[2].as_int()?.max(1) as usize;
                let h = args[3].as_int()?.max(1) as usize;
                Surface::new(w, h, 0xFFFFFFFF, true)
            };
            if let Some(o) = vm.heap.get_obj_mut(this) {
                o.native = NativeData::M3gImage2D {
                    format: fmt,
                    surface: surf,
                };
            }
            Ok(None)
        }
        "getWidth" => {
            let w = match vm.heap.get_obj(this).map(|o| &o.native) {
                Some(NativeData::M3gImage2D { surface, .. }) => surface.width as i32,
                _ => 0,
            };
            Ok(Some(Value::Int(w)))
        }
        "getHeight" => {
            let h = match vm.heap.get_obj(this).map(|o| &o.native) {
                Some(NativeData::M3gImage2D { surface, .. }) => surface.height as i32,
                _ => 0,
            };
            Ok(Some(Value::Int(h)))
        }
        _ => Ok(None),
    }
}

fn dispatch_texture2d(
    vm: &mut Vm,
    method: &str,
    _desc: &str,
    args: Vec<Value>,
) -> Result<Option<Value>, String> {
    let this = req_ref(args[0], "Texture2D")?;
    match method {
        "<init>" => {
            let img = req_ref(args[1], "Texture2D(Image2D)")?;
            if let Some(o) = vm.heap.get_obj_mut(this) {
                o.native = NativeData::M3gTexture2D {
                    image: img,
                    blending: 227, // FUNC_MODULATE
                };
            }
        }
        "setBlending" => {
            let b = args[1].as_int()?;
            if let Some(o) = vm.heap.get_obj_mut(this) {
                if let NativeData::M3gTexture2D { blending, .. } = &mut o.native {
                    *blending = b;
                }
            }
        }
        _ => {}
    }
    Ok(None)
}

fn dispatch_appearance(
    vm: &mut Vm,
    method: &str,
    _desc: &str,
    args: Vec<Value>,
) -> Result<Option<Value>, String> {
    let this = req_ref(args[0], "Appearance")?;
    match method {
        "<init>" => {
            if let Some(o) = vm.heap.get_obj_mut(this) {
                o.native = NativeData::M3gAppearance(M3gAppearance::default());
            }
        }
        "setMaterial" => {
            let m = args[1].as_ref()?;
            if let Some(o) = vm.heap.get_obj_mut(this) {
                if let NativeData::M3gAppearance(a) = &mut o.native {
                    a.material = m;
                }
            }
        }
        "setPolygonMode" => {
            let p = args[1].as_ref()?;
            if let Some(o) = vm.heap.get_obj_mut(this) {
                if let NativeData::M3gAppearance(a) = &mut o.native {
                    a.polygon_mode = p;
                }
            }
        }
        "setTexture" => {
            let t = args[2].as_ref()?;
            if let Some(o) = vm.heap.get_obj_mut(this) {
                if let NativeData::M3gAppearance(a) = &mut o.native {
                    a.texture = t;
                }
            }
        }
        "setLayer" => {
            let l = args[1].as_int()?;
            if let Some(o) = vm.heap.get_obj_mut(this) {
                if let NativeData::M3gAppearance(a) = &mut o.native {
                    a.layer = l;
                }
            }
        }
        _ => {}
    }
    Ok(None)
}

fn dispatch_background(
    vm: &mut Vm,
    method: &str,
    _desc: &str,
    args: Vec<Value>,
) -> Result<Option<Value>, String> {
    let this = req_ref(args[0], "Background")?;
    match method {
        "<init>" => {
            if let Some(o) = vm.heap.get_obj_mut(this) {
                o.native = NativeData::M3gBackground(M3gBackground::default());
            }
        }
        "setColor" => {
            let c = args[1].as_int()? as u32;
            if let Some(o) = vm.heap.get_obj_mut(this) {
                if let NativeData::M3gBackground(b) = &mut o.native {
                    b.color = c;
                }
            }
        }
        "setColorClearEnable" => {
            let e = args[1].as_int()? != 0;
            if let Some(o) = vm.heap.get_obj_mut(this) {
                if let NativeData::M3gBackground(b) = &mut o.native {
                    b.color_clear = e;
                }
            }
        }
        "setDepthClearEnable" => {
            let e = args[1].as_int()? != 0;
            if let Some(o) = vm.heap.get_obj_mut(this) {
                if let NativeData::M3gBackground(b) = &mut o.native {
                    b.depth_clear = e;
                }
            }
        }
        "setImage" => {
            let img = args[1].as_ref()?;
            if let Some(o) = vm.heap.get_obj_mut(this) {
                if let NativeData::M3gBackground(b) = &mut o.native {
                    b.image = img;
                }
            }
        }
        _ => {}
    }
    Ok(None)
}

fn dispatch_camera(
    vm: &mut Vm,
    method: &str,
    desc: &str,
    args: Vec<Value>,
) -> Result<Option<Value>, String> {
    let this = req_ref(args[0], "Camera")?;
    match method {
        "<init>" => {
            if let Some(o) = vm.heap.get_obj_mut(this) {
                o.native = NativeData::M3gCamera(M3gCamera::default());
            }
            Ok(None)
        }
        "setPerspective" => {
            let proj = Mat4::perspective(
                args[1].as_float()?,
                args[2].as_float()?,
                args[3].as_float()?,
                args[4].as_float()?,
            );
            if let Some(o) = vm.heap.get_obj_mut(this) {
                if let NativeData::M3gCamera(c) = &mut o.native {
                    c.projection = proj;
                }
            }
            Ok(None)
        }
        "setParallel" => {
            let proj = Mat4::parallel(
                args[1].as_float()?,
                args[2].as_float()?,
                args[3].as_float()?,
                args[4].as_float()?,
            );
            if let Some(o) = vm.heap.get_obj_mut(this) {
                if let NativeData::M3gCamera(c) = &mut o.native {
                    c.projection = proj;
                }
            }
            Ok(None)
        }
        _ => dispatch_transformable(vm, method, desc, args),
    }
}

fn dispatch_light(
    vm: &mut Vm,
    method: &str,
    desc: &str,
    args: Vec<Value>,
) -> Result<Option<Value>, String> {
    let this = req_ref(args[0], "Light")?;
    match method {
        "<init>" => {
            if let Some(o) = vm.heap.get_obj_mut(this) {
                o.native = NativeData::M3gLight(M3gLight::default());
            }
            Ok(None)
        }
        "setMode" => {
            let mode = args[1].as_int()?;
            if let Some(o) = vm.heap.get_obj_mut(this) {
                if let NativeData::M3gLight(l) = &mut o.native {
                    l.mode = mode;
                }
            }
            Ok(None)
        }
        "setColor" => {
            let col = args[1].as_int()? as u32;
            if let Some(o) = vm.heap.get_obj_mut(this) {
                if let NativeData::M3gLight(l) = &mut o.native {
                    l.color = col;
                }
            }
            Ok(None)
        }
        "setIntensity" => {
            let intensity = args[1].as_float()?;
            if let Some(o) = vm.heap.get_obj_mut(this) {
                if let NativeData::M3gLight(l) = &mut o.native {
                    l.intensity = intensity;
                }
            }
            Ok(None)
        }
        _ => dispatch_transformable(vm, method, desc, args),
    }
}

fn dispatch_mesh(
    vm: &mut Vm,
    method: &str,
    desc: &str,
    args: Vec<Value>,
) -> Result<Option<Value>, String> {
    let this = req_ref(args[0], "Mesh")?;
    match method {
        "<init>" => {
            let vb = req_ref(args[1], "Mesh VB")?;
            let mut submeshes = Vec::new();
            if desc == "(Ljavax/microedition/m3g/VertexBuffer;Ljavax/microedition/m3g/IndexBuffer;Ljavax/microedition/m3g/Appearance;)V" {
                let ib = req_ref(args[2], "Mesh IB")?;
                let app = args[3].as_ref()?;
                submeshes.push((ib, app));
            } else {
                let ib_arr = req_ref(args[2], "Mesh IB[]")?;
                let app_arr = args[3].as_ref()?;
                let ibs = match vm.heap.get_array(ib_arr).map(|a| &a.data) {
                    Some(ArrayData::Ref(v)) => v.clone(),
                    _ => Vec::new(),
                };
                let apps = app_arr
                    .and_then(|r| vm.heap.get_array(r))
                    .and_then(|a| match &a.data {
                        ArrayData::Ref(v) => Some(v.clone()),
                        _ => None,
                    })
                    .unwrap_or_default();
                for (i, ib_opt) in ibs.into_iter().enumerate() {
                    if let Some(ib) = ib_opt {
                        submeshes.push((ib, apps.get(i).copied().flatten()));
                    }
                }
            }
            if let Some(o) = vm.heap.get_obj_mut(this) {
                o.native = NativeData::M3gMesh(M3gMesh {
                    transformable: M3gTransformable::default(),
                    vertex_buffer: vb,
                    submeshes,
                });
            }
            Ok(None)
        }
        _ => dispatch_transformable(vm, method, desc, args),
    }
}

fn dispatch_group(
    vm: &mut Vm,
    _cls: &str,
    method: &str,
    desc: &str,
    args: Vec<Value>,
) -> Result<Option<Value>, String> {
    let this = req_ref(args[0], "Group/World")?;
    match method {
        "<init>" => {
            if let Some(o) = vm.heap.get_obj_mut(this) {
                o.native = NativeData::M3gGroup(M3gGroup::default());
            }
            Ok(None)
        }
        "addChild" => {
            let child = req_ref(args[1], "Group.addChild")?;
            if let Some(o) = vm.heap.get_obj_mut(this) {
                if let NativeData::M3gGroup(g) = &mut o.native {
                    if !g.children.contains(&child) {
                        g.children.push(child);
                    }
                }
            }
            Ok(None)
        }
        "removeChild" => {
            if let Some(child) = args[1].as_ref()? {
                if let Some(o) = vm.heap.get_obj_mut(this) {
                    if let NativeData::M3gGroup(g) = &mut o.native {
                        g.children.retain(|&c| c != child);
                    }
                }
            }
            Ok(None)
        }
        "getChildCount" => {
            let n = match vm.heap.get_obj(this).map(|o| &o.native) {
                Some(NativeData::M3gGroup(g)) => g.children.len() as i32,
                _ => 0,
            };
            Ok(Some(Value::Int(n)))
        }
        "getChild" => {
            let idx = args[1].as_int()? as usize;
            let r = match vm.heap.get_obj(this).map(|o| &o.native) {
                Some(NativeData::M3gGroup(g)) => g.children.get(idx).copied(),
                _ => None,
            };
            Ok(Some(Value::Ref(r)))
        }
        "setActiveCamera" => {
            let cam = args[1].as_ref()?;
            if let Some(o) = vm.heap.get_obj_mut(this) {
                if let NativeData::M3gGroup(g) = &mut o.native {
                    g.active_camera = cam;
                }
            }
            Ok(None)
        }
        "getActiveCamera" => {
            let cam = match vm.heap.get_obj(this).map(|o| &o.native) {
                Some(NativeData::M3gGroup(g)) => g.active_camera,
                _ => None,
            };
            Ok(Some(Value::Ref(cam)))
        }
        "setBackground" => {
            let bg = args[1].as_ref()?;
            if let Some(o) = vm.heap.get_obj_mut(this) {
                if let NativeData::M3gGroup(g) = &mut o.native {
                    g.background = bg;
                }
            }
            Ok(None)
        }
        "getBackground" => {
            let bg = match vm.heap.get_obj(this).map(|o| &o.native) {
                Some(NativeData::M3gGroup(g)) => g.background,
                _ => None,
            };
            Ok(Some(Value::Ref(bg)))
        }
        _ => dispatch_transformable(vm, method, desc, args),
    }
}

fn with_transformable_mut<F: FnOnce(&mut M3gTransformable)>(vm: &mut Vm, this: ObjRef, f: F) {
    if let Some(o) = vm.heap.get_obj_mut(this) {
        match &mut o.native {
            NativeData::M3gGroup(g) => f(&mut g.transformable),
            NativeData::M3gMesh(m) => f(&mut m.transformable),
            NativeData::M3gCamera(c) => f(&mut c.transformable),
            NativeData::M3gLight(l) => f(&mut l.transformable),
            _ => {}
        }
    }
}

fn dispatch_transformable(
    vm: &mut Vm,
    method: &str,
    _desc: &str,
    args: Vec<Value>,
) -> Result<Option<Value>, String> {
    let this = req_ref(args[0], "Transformable")?;
    match method {
        "setTranslation" => {
            let (x, y, z) = (args[1].as_float()?, args[2].as_float()?, args[3].as_float()?);
            with_transformable_mut(vm, this, |t| t.translation = [x, y, z]);
        }
        "translate" => {
            let (x, y, z) = (args[1].as_float()?, args[2].as_float()?, args[3].as_float()?);
            with_transformable_mut(vm, this, |t| {
                t.translation[0] += x;
                t.translation[1] += y;
                t.translation[2] += z;
            });
        }
        "setScale" => {
            let (x, y, z) = (args[1].as_float()?, args[2].as_float()?, args[3].as_float()?);
            with_transformable_mut(vm, this, |t| t.scale = [x, y, z]);
        }
        "scale" => {
            let (x, y, z) = (args[1].as_float()?, args[2].as_float()?, args[3].as_float()?);
            with_transformable_mut(vm, this, |t| {
                t.scale[0] *= x;
                t.scale[1] *= y;
                t.scale[2] *= z;
            });
        }
        "setOrientation" => {
            let r = Mat4::rotation(
                args[1].as_float()?,
                args[2].as_float()?,
                args[3].as_float()?,
                args[4].as_float()?,
            );
            with_transformable_mut(vm, this, |t| t.orientation = r);
        }
        "postRotate" => {
            let r = Mat4::rotation(
                args[1].as_float()?,
                args[2].as_float()?,
                args[3].as_float()?,
                args[4].as_float()?,
            );
            with_transformable_mut(vm, this, |t| t.orientation = t.orientation.mul(&r));
        }
        "preRotate" => {
            let r = Mat4::rotation(
                args[1].as_float()?,
                args[2].as_float()?,
                args[3].as_float()?,
                args[4].as_float()?,
            );
            with_transformable_mut(vm, this, |t| t.orientation = r.mul(&t.orientation));
        }
        "setTransform" => {
            let mat = args[1]
                .as_ref()?
                .and_then(|r| vm.heap.get_obj(r))
                .and_then(|o| match &o.native {
                    NativeData::M3gTransform(m) => Some(*m),
                    _ => None,
                })
                .unwrap_or_else(Mat4::identity);
            with_transformable_mut(vm, this, |t| t.transform = mat);
        }
        _ => {}
    }
    Ok(None)
}

fn dispatch_loader(
    vm: &mut Vm,
    method: &str,
    _desc: &str,
    args: Vec<Value>,
) -> Result<Option<Value>, String> {
    if method == "load" {
        // Supports loading PNG/JPEG textures directly as Image2D, or returns empty World for .m3g files
        let path_opt = args[0].as_ref()?.and_then(|r| vm.heap.get_string(r));
        if let Some(path) = path_opt {
            if let Some(bytes) = vm.jar.get_resource(&path) {
                let bytes_vec = bytes.to_vec();
                if let Ok(surf) = Surface::from_encoded_bytes(&bytes_vec) {
                    let img = vm.heap.alloc_object(
                        "javax/microedition/m3g/Image2D".into(),
                        NativeData::M3gImage2D {
                            format: 100, // RGBA
                            surface: surf,
                        },
                    );
                    let arr = vm.heap.alloc_array(
                        "[Ljavax/microedition/m3g/Object3D;".into(),
                        ArrayData::Ref(vec![Some(img)]),
                    );
                    return Ok(Some(Value::Ref(Some(arr))));
                }
            }
        }
        let world = vm.heap.alloc_object(
            "javax/microedition/m3g/World".into(),
            NativeData::M3gGroup(M3gGroup::default()),
        );
        let arr = vm.heap.alloc_array(
            "[Ljavax/microedition/m3g/Object3D;".into(),
            ArrayData::Ref(vec![Some(world)]),
        );
        return Ok(Some(Value::Ref(Some(arr))));
    }
    Ok(None)
}

/// Mascot Capsule Micro3D v3 (`com.mascotcapsule.micro3d.v3.*`) bindings backed by our 3D rasterizer
fn dispatch_mascot(
    vm: &mut Vm,
    cls: &str,
    method: &str,
    _desc: &str,
    args: Vec<Value>,
) -> Result<Option<Value>, String> {
    match cls {
        "com/mascotcapsule/micro3d/v3/Graphics3D" => match method {
            "<init>" => Ok(None),
            "bind" => {
                let gref = req_ref(args[1], "Mascot Graphics3D.bind")?;
                vm.g3d.bound_graphics = Some(gref);
                let (w, h) = graphics_target_dims(vm, gref);
                vm.g3d.viewport_w = w as i32;
                vm.g3d.viewport_h = h as i32;
                vm.g3d.ensure_zbuffer(w, h);
                vm.g3d.clear_depth();
                Ok(None)
            }
            "release" => {
                vm.g3d.bound_graphics = None;
                Ok(None)
            }
            "flush" => Ok(None),
            _ => Ok(None),
        },
        "com/mascotcapsule/micro3d/v3/Util3D" => match method {
            "sqrt" => {
                let x = args[0].as_int()?.max(0) as f64;
                Ok(Some(Value::Int(x.sqrt() as i32)))
            }
            "sin" => {
                // Mascot angle unit: 4096 = 360 deg, output fixed-point 4096 = 1.0
                let rad = (args[0].as_int()? as f64 / 4096.0) * std::f64::consts::TAU;
                Ok(Some(Value::Int((rad.sin() * 4096.0).round() as i32)))
            }
            "cos" => {
                let rad = (args[0].as_int()? as f64 / 4096.0) * std::f64::consts::TAU;
                Ok(Some(Value::Int((rad.cos() * 4096.0).round() as i32)))
            }
            _ => Ok(None),
        },
        "com/mascotcapsule/micro3d/v3/Vector3D" => {
            let this = req_ref(args[0], "Vector3D")?;
            match method {
                "<init>" => {
                    let v = if args.len() >= 4 {
                        [args[1].as_int()?, args[2].as_int()?, args[3].as_int()?]
                    } else {
                        [0, 0, 0]
                    };
                    if let Some(o) = vm.heap.get_obj_mut(this) {
                        o.native = NativeData::MascotVector3D(v);
                    }
                    Ok(None)
                }
                "getX" => Ok(Some(Value::Int(match vm.heap.get_obj(this).map(|o| &o.native) {
                    Some(NativeData::MascotVector3D(v)) => v[0],
                    _ => 0,
                }))),
                "getY" => Ok(Some(Value::Int(match vm.heap.get_obj(this).map(|o| &o.native) {
                    Some(NativeData::MascotVector3D(v)) => v[1],
                    _ => 0,
                }))),
                "getZ" => Ok(Some(Value::Int(match vm.heap.get_obj(this).map(|o| &o.native) {
                    Some(NativeData::MascotVector3D(v)) => v[2],
                    _ => 0,
                }))),
                "set" => {
                    if args.len() >= 4 {
                        let v = [args[1].as_int()?, args[2].as_int()?, args[3].as_int()?];
                        if let Some(o) = vm.heap.get_obj_mut(this) {
                            o.native = NativeData::MascotVector3D(v);
                        }
                    }
                    Ok(None)
                }
                _ => Ok(None),
            }
        }
        "com/mascotcapsule/micro3d/v3/AffineTrans" => {
            let this = req_ref(args[0], "AffineTrans")?;
            match method {
                "<init>" | "setIdentity" => {
                    if let Some(o) = vm.heap.get_obj_mut(this) {
                        o.native = NativeData::MascotAffineTrans(Mat4::identity());
                    }
                    Ok(None)
                }
                "setRotationX" => {
                    let deg = (args[1].as_int()? as f32 / 4096.0) * 360.0;
                    if let Some(o) = vm.heap.get_obj_mut(this) {
                        o.native = NativeData::MascotAffineTrans(Mat4::rotation(deg, 1.0, 0.0, 0.0));
                    }
                    Ok(None)
                }
                "setRotationY" => {
                    let deg = (args[1].as_int()? as f32 / 4096.0) * 360.0;
                    if let Some(o) = vm.heap.get_obj_mut(this) {
                        o.native = NativeData::MascotAffineTrans(Mat4::rotation(deg, 0.0, 1.0, 0.0));
                    }
                    Ok(None)
                }
                "setRotationZ" => {
                    let deg = (args[1].as_int()? as f32 / 4096.0) * 360.0;
                    if let Some(o) = vm.heap.get_obj_mut(this) {
                        o.native = NativeData::MascotAffineTrans(Mat4::rotation(deg, 0.0, 0.0, 1.0));
                    }
                    Ok(None)
                }
                _ => Ok(None),
            }
        }
        "com/mascotcapsule/micro3d/v3/FigureLayout" => {
            let this = req_ref(args[0], "FigureLayout")?;
            if method == "<init>" {
                if let Some(o) = vm.heap.get_obj_mut(this) {
                    o.native = NativeData::MascotFigureLayout {
                        trans: Mat4::identity(),
                        center_x: vm.config.screen_width as i32 / 2,
                        center_y: vm.config.screen_height as i32 / 2,
                        scale_x: 512,
                        scale_y: 512,
                        near: 1.0,
                        far: 4096.0,
                        fov_deg: 60.0,
                    };
                }
            }
            Ok(None)
        }
        _ => Ok(None),
    }
}
