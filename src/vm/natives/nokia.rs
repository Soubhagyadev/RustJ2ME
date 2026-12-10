use crate::graphics::{Surface, TRANS_NONE};
use crate::vm::heap::{ArrayData, GraphicsTarget, NativeData};
use crate::vm::natives::midp;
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
    match class_name {
        "com/nokia/mid/ui/FullCanvas" => {
            if method == "<init>" {
                let this = req_ref(args[0], "FullCanvas.<init>")?;
                if let Some(o) = vm.heap.get_obj_mut(this) {
                    if let NativeData::Displayable(d) = &mut o.native {
                        d.full_screen = true;
                    }
                }
                Ok(None)
            } else {
                midp::dispatch(vm, "javax/microedition/lcdui/Canvas", method, desc, args)
            }
        }
        "com/nokia/mid/ui/DirectUtils" => dispatch_direct_utils(vm, method, desc, args),
        "com/nokia/mid/ui/DirectGraphics" => dispatch_direct_graphics(vm, method, desc, args),
        "com/nokia/mid/ui/DeviceControl" => Ok(None),
        "com/nokia/mid/sound/Sound" => dispatch_nokia_sound(vm, method, desc, args),
        _ => Ok(None),
    }
}

fn dispatch_direct_utils(
    vm: &mut Vm,
    method: &str,
    desc: &str,
    args: Vec<Value>,
) -> Result<Option<Value>, String> {
    match method {
        "getDirectGraphics" => {
            let gfx_ref = req_ref(args[0], "DirectUtils.getDirectGraphics")?;
            let dg = vm.heap.alloc_object(
                "com/nokia/mid/ui/DirectGraphics".into(),
                NativeData::DirectGraphics {
                    graphics_ref: gfx_ref,
                },
            );
            Ok(Some(Value::Ref(Some(dg))))
        }
        "createImage" => {
            let surf = if desc == "(III)Ljavax/microedition/lcdui/Image;" {
                let w = args[0].as_int()?.max(1) as usize;
                let h = args[1].as_int()?.max(1) as usize;
                let argb = args[2].as_int()? as u32;
                Surface::new(w, h, argb, true)
            } else {
                let arr = req_ref(args[0], "DirectUtils.createImage")?;
                let off = args[1].as_int()?.max(0) as usize;
                let len = args[2].as_int()?.max(0) as usize;
                let bytes: Vec<u8> = match vm.heap.get_array(arr).map(|a| &a.data) {
                    Some(ArrayData::Byte(v)) => v[off.min(v.len())..(off + len).min(v.len())]
                        .iter()
                        .map(|&b| b as u8)
                        .collect(),
                    _ => Vec::new(),
                };
                Surface::from_encoded_bytes(&bytes)
                    .map_err(|e| format!("EX:java/lang/IllegalArgumentException:{e}"))?
            };
            let r = vm
                .heap
                .alloc_object("javax/microedition/lcdui/Image".into(), NativeData::Image(surf));
            Ok(Some(Value::Ref(Some(r))))
        }
        _ => Ok(None),
    }
}

fn dispatch_direct_graphics(
    vm: &mut Vm,
    method: &str,
    desc: &str,
    args: Vec<Value>,
) -> Result<Option<Value>, String> {
    let this = req_ref(args[0], "DirectGraphics")?;
    let gfx_ref = match vm.heap.get_obj(this).map(|o| &o.native) {
        Some(NativeData::DirectGraphics { graphics_ref }) => *graphics_ref,
        _ => return Ok(None),
    };
    match method {
        "setARGBColor" => {
            let argb = args[1].as_int()? as u32;
            if let Some(o) = vm.heap.get_obj_mut(gfx_ref) {
                if let NativeData::Graphics { state, .. } = &mut o.native {
                    state.color = argb;
                }
            }
            Ok(None)
        }
        "getAlphaComponent" => {
            let a = match vm.heap.get_obj(gfx_ref).map(|o| &o.native) {
                Some(NativeData::Graphics { state, .. }) => ((state.color >> 24) & 0xFF) as i32,
                _ => 255,
            };
            Ok(Some(Value::Int(a)))
        }
        "getNativePixelFormat" => Ok(Some(Value::Int(8888))),
        "drawImage" => {
            let img_ref = req_ref(args[1], "DirectGraphics.drawImage")?;
            let (x, y, anchor, manip) = (
                args[2].as_int()?,
                args[3].as_int()?,
                args[4].as_int()?,
                args[5].as_int()?,
            );
            let trans = nokia_manip_to_midp(manip);
            let src = match vm.heap.get_obj(img_ref).map(|o| &o.native) {
                Some(NativeData::Image(s)) => s.clone(),
                _ => return Ok(None),
            };
            let (target, state) = match vm.heap.get_obj(gfx_ref).map(|o| &o.native) {
                Some(NativeData::Graphics { target, state }) => (target.clone(), state.clone()),
                _ => return Ok(None),
            };
            let sw = src.width as i32;
            let sh = src.height as i32;
            match target {
                GraphicsTarget::Screen => {
                    state.draw_region(&mut vm.screen, &src, 0, 0, sw, sh, trans, x, y, anchor);
                }
                GraphicsTarget::Image(ir) => {
                    if let Some(o) = vm.heap.get_obj_mut(ir) {
                        if let NativeData::Image(surf) = &mut o.native {
                            state.draw_region(surf, &src, 0, 0, sw, sh, trans, x, y, anchor);
                        }
                    }
                }
            }
            Ok(None)
        }
        "fillTriangle" | "drawTriangle" => {
            let (x1, y1, x2, y2, x3, y3, argb) = (
                args[1].as_int()?,
                args[2].as_int()?,
                args[3].as_int()?,
                args[4].as_int()?,
                args[5].as_int()?,
                args[6].as_int()?,
                args[7].as_int()? as u32,
            );
            let (target, mut state) = match vm.heap.get_obj(gfx_ref).map(|o| &o.native) {
                Some(NativeData::Graphics { target, state }) => (target.clone(), state.clone()),
                _ => return Ok(None),
            };
            state.color = argb;
            let draw = |surf: &mut Surface| {
                if method == "fillTriangle" {
                    state.fill_triangle(surf, x1, y1, x2, y2, x3, y3);
                } else {
                    state.draw_line(surf, x1, y1, x2, y2);
                    state.draw_line(surf, x2, y2, x3, y3);
                    state.draw_line(surf, x3, y3, x1, y1);
                }
            };
            match target {
                GraphicsTarget::Screen => draw(&mut vm.screen),
                GraphicsTarget::Image(ir) => {
                    if let Some(o) = vm.heap.get_obj_mut(ir) {
                        if let NativeData::Image(surf) = &mut o.native {
                            draw(surf);
                        }
                    }
                }
            }
            Ok(None)
        }
        "fillPolygon" | "drawPolygon" => {
            let x_arr = req_ref(args[1], "Polygon xs")?;
            let x_off = args[2].as_int()?.max(0) as usize;
            let y_arr = req_ref(args[3], "Polygon ys")?;
            let y_off = args[4].as_int()?.max(0) as usize;
            let n = args[5].as_int()?.max(0) as usize;
            let argb = args[6].as_int()? as u32;
            let xs = match vm.heap.get_array(x_arr).map(|a| &a.data) {
                Some(ArrayData::Int(v)) => v[x_off.min(v.len())..(x_off + n).min(v.len())].to_vec(),
                _ => return Ok(None),
            };
            let ys = match vm.heap.get_array(y_arr).map(|a| &a.data) {
                Some(ArrayData::Int(v)) => v[y_off.min(v.len())..(y_off + n).min(v.len())].to_vec(),
                _ => return Ok(None),
            };
            let (target, mut state) = match vm.heap.get_obj(gfx_ref).map(|o| &o.native) {
                Some(NativeData::Graphics { target, state }) => (target.clone(), state.clone()),
                _ => return Ok(None),
            };
            state.color = argb;
            let draw = |surf: &mut Surface| {
                if method == "fillPolygon" {
                    state.fill_polygon(surf, &xs, &ys);
                } else if xs.len() >= 2 && ys.len() >= 2 {
                    let count = xs.len().min(ys.len());
                    for i in 0..count {
                        let next = (i + 1) % count;
                        state.draw_line(surf, xs[i], ys[i], xs[next], ys[next]);
                    }
                }
            };
            match target {
                GraphicsTarget::Screen => draw(&mut vm.screen),
                GraphicsTarget::Image(ir) => {
                    if let Some(o) = vm.heap.get_obj_mut(ir) {
                        if let NativeData::Image(surf) = &mut o.native {
                            draw(surf);
                        }
                    }
                }
            }
            Ok(None)
        }
        "drawPixels" => {
            if desc.starts_with("([IZIIIIIII)V") {
                let arr = req_ref(args[1], "drawPixels")?;
                let trans = args[2].as_int()? != 0;
                let (off, scan, x, y, w, h) = (
                    args[3].as_int()?,
                    args[4].as_int()?,
                    args[5].as_int()?,
                    args[6].as_int()?,
                    args[7].as_int()?,
                    args[8].as_int()?,
                );
                let rgb = match vm.heap.get_array(arr).map(|a| &a.data) {
                    Some(ArrayData::Int(v)) => v.clone(),
                    _ => return Ok(None),
                };
                let (target, state) = match vm.heap.get_obj(gfx_ref).map(|o| &o.native) {
                    Some(NativeData::Graphics { target, state }) => (target.clone(), state.clone()),
                    _ => return Ok(None),
                };
                match target {
                    GraphicsTarget::Screen => {
                        state.draw_rgb(&mut vm.screen, &rgb, off, scan, x, y, w, h, trans);
                    }
                    GraphicsTarget::Image(ir) => {
                        if let Some(o) = vm.heap.get_obj_mut(ir) {
                            if let NativeData::Image(surf) = &mut o.native {
                                state.draw_rgb(surf, &rgb, off, scan, x, y, w, h, trans);
                            }
                        }
                    }
                }
            }
            Ok(None)
        }
        _ => Ok(None),
    }
}

fn dispatch_nokia_sound(
    vm: &mut Vm,
    method: &str,
    desc: &str,
    args: Vec<Value>,
) -> Result<Option<Value>, String> {
    let this = req_ref(args[0], "Nokia Sound")?;
    match method {
        "<init>" | "init" => {
            if desc.starts_with("(IJ)") {
                let freq = args[1].as_int()? as f32;
                let dur = args[2].as_long()? as i32;
                if let Some(o) = vm.heap.get_obj_mut(this) {
                    o.native = NativeData::VendorSound {
                        data: Vec::new(),
                        content_type: "audio/tone".into(),
                        tone_freq: Some(freq),
                        tone_dur_ms: dur,
                        gain: 200,
                    };
                }
            } else if desc.starts_with("([BI)") {
                let arr = req_ref(args[1], "Nokia Sound data")?;
                let bytes: Vec<u8> = match vm.heap.get_array(arr).map(|a| &a.data) {
                    Some(ArrayData::Byte(v)) => v.iter().map(|&b| b as u8).collect(),
                    _ => Vec::new(),
                };
                if let Some(o) = vm.heap.get_obj_mut(this) {
                    o.native = NativeData::VendorSound {
                        data: bytes,
                        content_type: "audio/x-wav".into(),
                        tone_freq: None,
                        tone_dur_ms: 0,
                        gain: 200,
                    };
                }
            }
            Ok(None)
        }
        "play" => {
            let loops = args.get(1).and_then(|v| v.as_int().ok()).unwrap_or(1);
            let info = vm.heap.get_obj(this).and_then(|o| match &o.native {
                NativeData::VendorSound {
                    data,
                    content_type,
                    tone_freq,
                    tone_dur_ms,
                    gain,
                } => Some((data.clone(), content_type.clone(), *tone_freq, *tone_dur_ms, *gain)),
                _ => None,
            });
            if let Some((data, ct, freq, dur, gain)) = info {
                let vol = (gain * 100 / 255).clamp(0, 100);
                if let Some(f) = freq {
                    vm.audio.play_freq(f, dur, vol, crate::audio::Waveform::Square);
                } else if !data.is_empty() {
                    vm.audio.play_encoded(&data, &ct, vol, if loops == 0 { -1 } else { loops });
                }
            }
            Ok(None)
        }
        "stop" => {
            vm.audio.stop_all();
            Ok(None)
        }
        "setGain" => {
            let g = args[1].as_int()?.clamp(0, 255);
            if let Some(o) = vm.heap.get_obj_mut(this) {
                if let NativeData::VendorSound { gain, .. } = &mut o.native {
                    *gain = g;
                }
            }
            Ok(None)
        }
        "getGain" => {
            let g = match vm.heap.get_obj(this).map(|o| &o.native) {
                Some(NativeData::VendorSound { gain, .. }) => *gain,
                _ => 200,
            };
            Ok(Some(Value::Int(g)))
        }
        "getState" => Ok(Some(Value::Int(1))),
        _ => Ok(None),
    }
}

fn nokia_manip_to_midp(manip: i32) -> i32 {
    let flip_h = (manip & 0x2000) != 0;
    let flip_v = (manip & 0x4000) != 0;
    let rot = manip & 0x0FFF;
    match (flip_h, flip_v, rot) {
        (false, false, 0) => TRANS_NONE,
        (true, false, 0) => crate::graphics::TRANS_MIRROR,
        (false, true, 0) => crate::graphics::TRANS_MIRROR_ROT180,
        (true, true, 0) | (false, false, 180) => crate::graphics::TRANS_ROT180,
        (false, false, 90) => crate::graphics::TRANS_ROT270, // Nokia rotates CCW
        (false, false, 270) => crate::graphics::TRANS_ROT90,
        _ => TRANS_NONE,
    }
}
