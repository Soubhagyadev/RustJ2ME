use crate::graphics::{
    FontSpec, GraphicsState, Surface, TRANS_NONE, transformed_dims,
};
use crate::keypad::{game_action_to_key_code, key_code_to_game_action, key_name};
use crate::vm::heap::{
    ArrayData, DisplayableKind, GraphicsTarget, ItemData, ItemKind, ListItem, NativeData,
    SpriteData, TiledLayerData,
};
use crate::vm::natives::cldc::stream_read_byte;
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
        "javax/microedition/midlet/MIDlet" => dispatch_midlet(vm, method, desc, args),
        "javax/microedition/lcdui/Display" => dispatch_display(vm, method, desc, args),
        "javax/microedition/lcdui/Displayable" | "javax/microedition/lcdui/Screen" => {
            dispatch_displayable(vm, method, desc, args)
        }
        "javax/microedition/lcdui/Canvas" => dispatch_canvas(vm, method, desc, args),
        "javax/microedition/lcdui/game/GameCanvas" => dispatch_game_canvas(vm, method, desc, args),
        "javax/microedition/lcdui/Graphics" => dispatch_graphics(vm, method, desc, args),
        "javax/microedition/lcdui/Image" => dispatch_image(vm, method, desc, args),
        "javax/microedition/lcdui/Font" => dispatch_font(vm, method, desc, args),
        "javax/microedition/lcdui/Command" => dispatch_command(vm, method, desc, args),
        "javax/microedition/lcdui/Ticker" => dispatch_ticker(vm, method, args),
        "javax/microedition/lcdui/List" => dispatch_list(vm, method, desc, args),
        "javax/microedition/lcdui/Form" => dispatch_form(vm, method, desc, args),
        "javax/microedition/lcdui/Alert" => dispatch_alert(vm, method, desc, args),
        "javax/microedition/lcdui/TextBox" => dispatch_textbox(vm, method, desc, args),
        "javax/microedition/lcdui/Item"
        | "javax/microedition/lcdui/StringItem"
        | "javax/microedition/lcdui/ImageItem"
        | "javax/microedition/lcdui/TextField"
        | "javax/microedition/lcdui/Gauge"
        | "javax/microedition/lcdui/ChoiceGroup" => dispatch_item(vm, class_name, method, desc, args),
        "javax/microedition/lcdui/game/Layer" => dispatch_layer(vm, method, args),
        "javax/microedition/lcdui/game/Sprite" => dispatch_sprite(vm, method, desc, args),
        "javax/microedition/lcdui/game/TiledLayer" => dispatch_tiled_layer(vm, method, desc, args),
        "javax/microedition/lcdui/game/LayerManager" => {
            dispatch_layer_manager(vm, method, desc, args)
        }
        "javax/microedition/rms/RecordStore" => dispatch_record_store(vm, method, desc, args),
        "javax/microedition/rms/RecordEnumeration" => {
            dispatch_record_enum(vm, method, desc, args)
        }
        "javax/microedition/media/Manager" => dispatch_media_manager(vm, method, desc, args),
        "javax/microedition/media/Player"
        | "javax/microedition/media/control/VolumeControl" => {
            dispatch_player(vm, method, desc, args)
        }
        "javax/microedition/io/Connector" => {
            Err("EX:java/io/IOException:Network/Connector disabled in offline sandbox".into())
        }
        cls if cls.ends_with("Exception") => {
            crate::vm::natives::cldc::dispatch(vm, "java/lang/Throwable", method, desc, args)
        }
        _ => Ok(None),
    }
}

fn dispatch_midlet(
    vm: &mut Vm,
    method: &str,
    _desc: &str,
    args: Vec<Value>,
) -> Result<Option<Value>, String> {
    match method {
        "<init>" | "notifyPaused" | "resumeRequest" => Ok(None),
        "notifyDestroyed" => {
            vm.midlet_destroyed = true;
            Ok(None)
        }
        "getAppProperty" => {
            let key_ref = req_ref(args[1], "getAppProperty")?;
            let key = vm.heap.get_string(key_ref).unwrap_or_default();
            let val = vm.jar.get_property(&key).map(|s| s.to_string());
            let r = val.map(|s| vm.heap.alloc_string(&s));
            Ok(Some(Value::Ref(r)))
        }
        "platformRequest" => Ok(Some(Value::Int(0))),
        _ => Ok(None),
    }
}

fn dispatch_display(
    vm: &mut Vm,
    method: &str,
    desc: &str,
    args: Vec<Value>,
) -> Result<Option<Value>, String> {
    match method {
        "getDisplay" => {
            if vm.display_obj.is_none() {
                let d = vm.heap.alloc_object(
                    "javax/microedition/lcdui/Display".into(),
                    NativeData::None,
                );
                vm.display_obj = Some(d);
            }
            Ok(Some(Value::Ref(vm.display_obj)))
        }
        "setCurrent" => {
            let next_disp = if desc.contains("Alert") {
                args[1].as_ref()?
            } else {
                args[1].as_ref()?
            };
            let prev_disp = vm.current_displayable;
            if prev_disp != next_disp {
                if let Some(old) = prev_disp {
                    if let Some(cls) = vm.heap.get_obj(old).map(|o| o.class_name.clone()) {
                        if vm.is_subclass_of(&cls, "javax/microedition/lcdui/Canvas") {
                            let _ = vm.invoke_method_sync(
                                &cls,
                                "hideNotify",
                                "()V",
                                vec![Value::Ref(Some(old))],
                            );
                        }
                    }
                }
                vm.current_displayable = next_disp;
                if let Some(new_d) = next_disp {
                    if let Some(cls) = vm.heap.get_obj(new_d).map(|o| o.class_name.clone()) {
                        if vm.is_subclass_of(&cls, "javax/microedition/lcdui/Canvas") {
                            let _ = vm.invoke_method_sync(
                                &cls,
                                "showNotify",
                                "()V",
                                vec![Value::Ref(Some(new_d))],
                            );
                        }
                    }
                }
            }
            vm.repaint_requested = true;
            Ok(None)
        }
        "getCurrent" => Ok(Some(Value::Ref(vm.current_displayable))),
        "isColor" => Ok(Some(Value::Int(1))),
        "numColors" => Ok(Some(Value::Int(16_777_216))),
        "numAlphaLevels" => Ok(Some(Value::Int(256))),
        "vibrate" | "flashBacklight" => Ok(Some(Value::Int(1))),
        "callSerially" => {
            if let Some(r) = args[1].as_ref()? {
                if let Some(cls) = vm.heap.get_obj(r).map(|o| o.class_name.clone()) {
                    let _ = vm.invoke_method_sync(&cls, "run", "()V", vec![Value::Ref(Some(r))]);
                }
            }
            Ok(None)
        }
        "getColor" => Ok(Some(Value::Int(0x000000))),
        _ => Ok(None),
    }
}

fn dispatch_displayable(
    vm: &mut Vm,
    method: &str,
    _desc: &str,
    args: Vec<Value>,
) -> Result<Option<Value>, String> {
    let this = req_ref(args[0], "Displayable")?;
    match method {
        "<init>" => Ok(None),
        "getTitle" => {
            let title = match vm.heap.get_obj(this).map(|o| &o.native) {
                Some(NativeData::Displayable(d)) => d.title.clone(),
                _ => None,
            };
            let r = title.map(|s| vm.heap.alloc_string(&s));
            Ok(Some(Value::Ref(r)))
        }
        "setTitle" => {
            let title = args[1].as_ref()?.and_then(|r| vm.heap.get_string(r));
            if let Some(o) = vm.heap.get_obj_mut(this) {
                if let NativeData::Displayable(d) = &mut o.native {
                    d.title = title;
                }
            }
            vm.repaint_requested = true;
            Ok(None)
        }
        "addCommand" => {
            let cmd = req_ref(args[1], "addCommand")?;
            if let Some(o) = vm.heap.get_obj_mut(this) {
                if let NativeData::Displayable(d) = &mut o.native {
                    if !d.commands.contains(&cmd) {
                        d.commands.push(cmd);
                    }
                }
            }
            vm.repaint_requested = true;
            Ok(None)
        }
        "removeCommand" => {
            if let Some(cmd) = args[1].as_ref()? {
                if let Some(o) = vm.heap.get_obj_mut(this) {
                    if let NativeData::Displayable(d) = &mut o.native {
                        d.commands.retain(|&c| c != cmd);
                    }
                }
            }
            vm.repaint_requested = true;
            Ok(None)
        }
        "setCommandListener" => {
            let l = args[1].as_ref()?;
            if let Some(o) = vm.heap.get_obj_mut(this) {
                if let NativeData::Displayable(d) = &mut o.native {
                    d.command_listener = l;
                }
            }
            Ok(None)
        }
        "setTicker" => {
            let t = args[1].as_ref()?;
            if let Some(o) = vm.heap.get_obj_mut(this) {
                if let NativeData::Displayable(d) = &mut o.native {
                    d.ticker = t;
                }
            }
            Ok(None)
        }
        "getTicker" => {
            let t = match vm.heap.get_obj(this).map(|o| &o.native) {
                Some(NativeData::Displayable(d)) => d.ticker,
                _ => None,
            };
            Ok(Some(Value::Ref(t)))
        }
        "getWidth" => Ok(Some(Value::Int(vm.config.screen_width as i32))),
        "getHeight" => Ok(Some(Value::Int(vm.config.screen_height as i32))),
        "isShown" => Ok(Some(Value::Int(
            if vm.current_displayable == Some(this) { 1 } else { 0 },
        ))),
        _ => Ok(None),
    }
}

fn dispatch_canvas(
    vm: &mut Vm,
    method: &str,
    desc: &str,
    args: Vec<Value>,
) -> Result<Option<Value>, String> {
    match method {
        "<init>" => Ok(None),
        "repaint" => {
            vm.repaint_requested = true;
            Ok(None)
        }
        "serviceRepaints" => {
            if vm.repaint_requested {
                vm.render_current_displayable();
            }
            Ok(None)
        }
        "getGameAction" => {
            let kc = args[1].as_int()?;
            Ok(Some(Value::Int(key_code_to_game_action(kc))))
        }
        "getKeyCode" => {
            let ga = args[1].as_int()?;
            Ok(Some(Value::Int(game_action_to_key_code(ga))))
        }
        "getKeyName" => {
            let kc = args[1].as_int()?;
            let s = key_name(kc);
            Ok(Some(Value::Ref(Some(vm.heap.alloc_string(s)))))
        }
        "setFullScreenMode" => {
            let this = req_ref(args[0], "setFullScreenMode")?;
            let mode = args[1].as_int()? != 0;
            if let Some(o) = vm.heap.get_obj_mut(this) {
                if let NativeData::Displayable(d) = &mut o.native {
                    d.full_screen = mode;
                }
            }
            Ok(None)
        }
        "isDoubleBuffered" | "hasRepeatEvents" | "hasPointerEvents" | "hasPointerMotionEvents" => {
            Ok(Some(Value::Int(1)))
        }
        "getWidth" => Ok(Some(Value::Int(vm.config.screen_width as i32))),
        "getHeight" => Ok(Some(Value::Int(vm.config.screen_height as i32))),
        "keyPressed" | "keyReleased" | "keyRepeated" | "pointerPressed" | "pointerReleased"
        | "pointerDragged" | "showNotify" | "hideNotify" | "sizeChanged" | "paint" => Ok(None),
        _ => dispatch_displayable(vm, method, desc, args),
    }
}

fn dispatch_game_canvas(
    vm: &mut Vm,
    method: &str,
    desc: &str,
    args: Vec<Value>,
) -> Result<Option<Value>, String> {
    let this = req_ref(args[0], "GameCanvas")?;
    match method {
        "<init>" => {
            let suppress = if args.len() >= 2 {
                args[1].as_int()? != 0
            } else {
                false
            };
            if let Some(o) = vm.heap.get_obj_mut(this) {
                if let NativeData::Displayable(d) = &mut o.native {
                    if let DisplayableKind::Canvas {
                        suppress_key_events,
                        ..
                    } = &mut d.kind
                    {
                        *suppress_key_events = suppress;
                    }
                }
            }
            Ok(None)
        }
        "getGraphics" => {
            let buf_ref = match vm.heap.get_obj(this).map(|o| &o.native) {
                Some(NativeData::Displayable(d)) => match d.kind {
                    DisplayableKind::Canvas { game_buffer, .. } => game_buffer,
                    _ => None,
                },
                _ => None,
            };
            let target = match buf_ref {
                Some(img) => GraphicsTarget::Image(img),
                None => GraphicsTarget::Screen,
            };
            let gfx = vm.heap.alloc_object(
                "javax/microedition/lcdui/Graphics".into(),
                NativeData::Graphics {
                    target,
                    state: GraphicsState::new(
                        vm.config.screen_width as i32,
                        vm.config.screen_height as i32,
                    ),
                },
            );
            Ok(Some(Value::Ref(Some(gfx))))
        }
        "flushGraphics" => {
            let buf_ref = match vm.heap.get_obj(this).map(|o| &o.native) {
                Some(NativeData::Displayable(d)) => match d.kind {
                    DisplayableKind::Canvas { game_buffer, .. } => game_buffer,
                    _ => None,
                },
                _ => None,
            };
            if let Some(img_ref) = buf_ref {
                if let Some(src) = vm.heap.get_obj(img_ref).and_then(|o| match &o.native {
                    NativeData::Image(s) => Some(s.clone()),
                    _ => None,
                }) {
                    if desc == "(IIII)V" {
                        let x = args[1].as_int()?;
                        let y = args[2].as_int()?;
                        let w = args[3].as_int()?;
                        let h = args[4].as_int()?;
                        let g = GraphicsState::new(
                            vm.screen.width as i32,
                            vm.screen.height as i32,
                        );
                        g.draw_region(
                            &mut vm.screen,
                            &src,
                            x,
                            y,
                            w,
                            h,
                            TRANS_NONE,
                            x,
                            y,
                            crate::graphics::LEFT | crate::graphics::TOP,
                        );
                    } else if src.pixels.len() == vm.screen.pixels.len() {
                        vm.screen.pixels.copy_from_slice(&src.pixels);
                    }
                    vm.paint_count += 1;
                }
            }
            Ok(None)
        }
        "getKeyStates" => {
            let mask = vm.key_state.poll_game_canvas_states();
            Ok(Some(Value::Int(mask)))
        }
        "paint" => {
            // Default GameCanvas.paint(g) draws its offscreen buffer
            let gfx_ref = req_ref(args[1], "GameCanvas.paint g")?;
            let buf_ref = match vm.heap.get_obj(this).map(|o| &o.native) {
                Some(NativeData::Displayable(d)) => match d.kind {
                    DisplayableKind::Canvas { game_buffer, .. } => game_buffer,
                    _ => None,
                },
                _ => None,
            };
            if let Some(img_ref) = buf_ref {
                let _ = dispatch_graphics(
                    vm,
                    "drawImage",
                    "(Ljavax/microedition/lcdui/Image;III)V",
                    vec![
                        Value::Ref(Some(gfx_ref)),
                        Value::Ref(Some(img_ref)),
                        Value::Int(0),
                        Value::Int(0),
                        Value::Int(crate::graphics::LEFT | crate::graphics::TOP),
                    ],
                );
            }
            Ok(None)
        }
        _ => dispatch_canvas(vm, method, desc, args),
    }
}

fn with_graphics_target<F>(vm: &mut Vm, gfx_ref: ObjRef, f: F) -> Result<(), String>
where
    F: FnOnce(&GraphicsState, &mut Surface),
{
    let (target, state) = match vm.heap.get_obj(gfx_ref).map(|o| &o.native) {
        Some(NativeData::Graphics { target, state }) => (target.clone(), state.clone()),
        _ => return Err("Object is not a Graphics instance".into()),
    };
    match target {
        GraphicsTarget::Screen => f(&state, &mut vm.screen),
        GraphicsTarget::Image(img_ref) => {
            if let Some(obj) = vm.heap.get_obj_mut(img_ref) {
                if let NativeData::Image(surf) = &mut obj.native {
                    f(&state, surf);
                }
            }
        }
    }
    Ok(())
}

fn dispatch_graphics(
    vm: &mut Vm,
    method: &str,
    desc: &str,
    args: Vec<Value>,
) -> Result<Option<Value>, String> {
    let this = req_ref(args[0], "Graphics")?;
    match method {
        "setColor" => {
            let argb = if desc == "(III)V" {
                let r = (args[1].as_int()? & 0xFF) as u32;
                let g = (args[2].as_int()? & 0xFF) as u32;
                let b = (args[3].as_int()? & 0xFF) as u32;
                0xFF000000 | (r << 16) | (g << 8) | b
            } else {
                0xFF000000 | ((args[1].as_int()? as u32) & 0x00FFFFFF)
            };
            if let Some(o) = vm.heap.get_obj_mut(this) {
                if let NativeData::Graphics { state, .. } = &mut o.native {
                    state.color = argb;
                }
            }
            Ok(None)
        }
        "setGrayScale" => {
            let v = (args[1].as_int()? & 0xFF) as u32;
            let argb = 0xFF000000 | (v << 16) | (v << 8) | v;
            if let Some(o) = vm.heap.get_obj_mut(this) {
                if let NativeData::Graphics { state, .. } = &mut o.native {
                    state.color = argb;
                }
            }
            Ok(None)
        }
        "getColor" => {
            let c = match vm.heap.get_obj(this).map(|o| &o.native) {
                Some(NativeData::Graphics { state, .. }) => (state.color & 0x00FFFFFF) as i32,
                _ => 0,
            };
            Ok(Some(Value::Int(c)))
        }
        "getDisplayColor" => Ok(Some(args[1])),
        "getRedComponent" => {
            let c = match vm.heap.get_obj(this).map(|o| &o.native) {
                Some(NativeData::Graphics { state, .. }) => ((state.color >> 16) & 0xFF) as i32,
                _ => 0,
            };
            Ok(Some(Value::Int(c)))
        }
        "getGreenComponent" => {
            let c = match vm.heap.get_obj(this).map(|o| &o.native) {
                Some(NativeData::Graphics { state, .. }) => ((state.color >> 8) & 0xFF) as i32,
                _ => 0,
            };
            Ok(Some(Value::Int(c)))
        }
        "getBlueComponent" => {
            let c = match vm.heap.get_obj(this).map(|o| &o.native) {
                Some(NativeData::Graphics { state, .. }) => (state.color & 0xFF) as i32,
                _ => 0,
            };
            Ok(Some(Value::Int(c)))
        }
        "getGrayScale" => {
            let c = match vm.heap.get_obj(this).map(|o| &o.native) {
                Some(NativeData::Graphics { state, .. }) => {
                    let r = (state.color >> 16) & 0xFF;
                    let g = (state.color >> 8) & 0xFF;
                    let b = state.color & 0xFF;
                    ((r + g + b) / 3) as i32
                }
                _ => 0,
            };
            Ok(Some(Value::Int(c)))
        }
        "setStrokeStyle" => {
            let st = args[1].as_int()?;
            if let Some(o) = vm.heap.get_obj_mut(this) {
                if let NativeData::Graphics { state, .. } = &mut o.native {
                    state.stroke_style = st;
                }
            }
            Ok(None)
        }
        "getStrokeStyle" => {
            let st = match vm.heap.get_obj(this).map(|o| &o.native) {
                Some(NativeData::Graphics { state, .. }) => state.stroke_style,
                _ => 0,
            };
            Ok(Some(Value::Int(st)))
        }
        "translate" => {
            let dx = args[1].as_int()?;
            let dy = args[2].as_int()?;
            if let Some(o) = vm.heap.get_obj_mut(this) {
                if let NativeData::Graphics { state, .. } = &mut o.native {
                    state.translate_x += dx;
                    state.translate_y += dy;
                }
            }
            Ok(None)
        }
        "getTranslateX" => {
            let v = match vm.heap.get_obj(this).map(|o| &o.native) {
                Some(NativeData::Graphics { state, .. }) => state.translate_x,
                _ => 0,
            };
            Ok(Some(Value::Int(v)))
        }
        "getTranslateY" => {
            let v = match vm.heap.get_obj(this).map(|o| &o.native) {
                Some(NativeData::Graphics { state, .. }) => state.translate_y,
                _ => 0,
            };
            Ok(Some(Value::Int(v)))
        }
        "setClip" => {
            let (x, y, w, h) = (
                args[1].as_int()?,
                args[2].as_int()?,
                args[3].as_int()?,
                args[4].as_int()?,
            );
            if let Some(o) = vm.heap.get_obj_mut(this) {
                if let NativeData::Graphics { state, .. } = &mut o.native {
                    state.set_clip(x, y, w, h);
                }
            }
            Ok(None)
        }
        "clipRect" => {
            let (x, y, w, h) = (
                args[1].as_int()?,
                args[2].as_int()?,
                args[3].as_int()?,
                args[4].as_int()?,
            );
            if let Some(o) = vm.heap.get_obj_mut(this) {
                if let NativeData::Graphics { state, .. } = &mut o.native {
                    state.clip_rect(x, y, w, h);
                }
            }
            Ok(None)
        }
        "getClipX" => {
            let v = match vm.heap.get_obj(this).map(|o| &o.native) {
                Some(NativeData::Graphics { state, .. }) => state.clip_x - state.translate_x,
                _ => 0,
            };
            Ok(Some(Value::Int(v)))
        }
        "getClipY" => {
            let v = match vm.heap.get_obj(this).map(|o| &o.native) {
                Some(NativeData::Graphics { state, .. }) => state.clip_y - state.translate_y,
                _ => 0,
            };
            Ok(Some(Value::Int(v)))
        }
        "getClipWidth" => {
            let v = match vm.heap.get_obj(this).map(|o| &o.native) {
                Some(NativeData::Graphics { state, .. }) => state.clip_w,
                _ => 0,
            };
            Ok(Some(Value::Int(v)))
        }
        "getClipHeight" => {
            let v = match vm.heap.get_obj(this).map(|o| &o.native) {
                Some(NativeData::Graphics { state, .. }) => state.clip_h,
                _ => 0,
            };
            Ok(Some(Value::Int(v)))
        }
        "setFont" => {
            let spec = match args[1].as_ref()? {
                Some(fr) => match vm.heap.get_obj(fr).map(|o| &o.native) {
                    Some(NativeData::Font(f)) => *f,
                    _ => FontSpec::default(),
                },
                None => FontSpec::default(),
            };
            if let Some(o) = vm.heap.get_obj_mut(this) {
                if let NativeData::Graphics { state, .. } = &mut o.native {
                    state.font = spec;
                }
            }
            Ok(None)
        }
        "getFont" => {
            let spec = match vm.heap.get_obj(this).map(|o| &o.native) {
                Some(NativeData::Graphics { state, .. }) => state.font,
                _ => FontSpec::default(),
            };
            let f = vm
                .heap
                .alloc_object("javax/microedition/lcdui/Font".into(), NativeData::Font(spec));
            Ok(Some(Value::Ref(Some(f))))
        }
        "fillRect" => {
            let (x, y, w, h) = (
                args[1].as_int()?,
                args[2].as_int()?,
                args[3].as_int()?,
                args[4].as_int()?,
            );
            with_graphics_target(vm, this, |st, surf| st.fill_rect(surf, x, y, w, h))?;
            Ok(None)
        }
        "drawRect" => {
            let (x, y, w, h) = (
                args[1].as_int()?,
                args[2].as_int()?,
                args[3].as_int()?,
                args[4].as_int()?,
            );
            with_graphics_target(vm, this, |st, surf| st.draw_rect(surf, x, y, w, h))?;
            Ok(None)
        }
        "drawRoundRect" => {
            let (x, y, w, h, aw, ah) = (
                args[1].as_int()?,
                args[2].as_int()?,
                args[3].as_int()?,
                args[4].as_int()?,
                args[5].as_int()?,
                args[6].as_int()?,
            );
            with_graphics_target(vm, this, |st, surf| {
                st.draw_round_rect(surf, x, y, w, h, aw, ah)
            })?;
            Ok(None)
        }
        "fillRoundRect" => {
            let (x, y, w, h, aw, ah) = (
                args[1].as_int()?,
                args[2].as_int()?,
                args[3].as_int()?,
                args[4].as_int()?,
                args[5].as_int()?,
                args[6].as_int()?,
            );
            with_graphics_target(vm, this, |st, surf| {
                st.fill_round_rect(surf, x, y, w, h, aw, ah)
            })?;
            Ok(None)
        }
        "drawLine" => {
            let (x1, y1, x2, y2) = (
                args[1].as_int()?,
                args[2].as_int()?,
                args[3].as_int()?,
                args[4].as_int()?,
            );
            with_graphics_target(vm, this, |st, surf| st.draw_line(surf, x1, y1, x2, y2))?;
            Ok(None)
        }
        "drawArc" => {
            let (x, y, w, h, sa, aa) = (
                args[1].as_int()?,
                args[2].as_int()?,
                args[3].as_int()?,
                args[4].as_int()?,
                args[5].as_int()?,
                args[6].as_int()?,
            );
            with_graphics_target(vm, this, |st, surf| st.draw_arc(surf, x, y, w, h, sa, aa))?;
            Ok(None)
        }
        "fillArc" => {
            let (x, y, w, h, sa, aa) = (
                args[1].as_int()?,
                args[2].as_int()?,
                args[3].as_int()?,
                args[4].as_int()?,
                args[5].as_int()?,
                args[6].as_int()?,
            );
            with_graphics_target(vm, this, |st, surf| st.fill_arc(surf, x, y, w, h, sa, aa))?;
            Ok(None)
        }
        "fillTriangle" => {
            let (x1, y1, x2, y2, x3, y3) = (
                args[1].as_int()?,
                args[2].as_int()?,
                args[3].as_int()?,
                args[4].as_int()?,
                args[5].as_int()?,
                args[6].as_int()?,
            );
            with_graphics_target(vm, this, |st, surf| {
                st.fill_triangle(surf, x1, y1, x2, y2, x3, y3)
            })?;
            Ok(None)
        }
        "drawString" => {
            let sref = req_ref(args[1], "drawString")?;
            let text = vm.heap.get_string(sref).unwrap_or_default();
            let (x, y, anchor) = (args[2].as_int()?, args[3].as_int()?, args[4].as_int()?);
            with_graphics_target(vm, this, |st, surf| st.draw_string(surf, &text, x, y, anchor))?;
            Ok(None)
        }
        "drawSubstring" => {
            let sref = req_ref(args[1], "drawSubstring")?;
            let u = vm.heap.get_string_utf16(sref).unwrap_or(&[]);
            let off = args[2].as_int()?.max(0) as usize;
            let len = args[3].as_int()?.max(0) as usize;
            let text = String::from_utf16_lossy(&u[off.min(u.len())..(off + len).min(u.len())]);
            let (x, y, anchor) = (args[4].as_int()?, args[5].as_int()?, args[6].as_int()?);
            with_graphics_target(vm, this, |st, surf| st.draw_string(surf, &text, x, y, anchor))?;
            Ok(None)
        }
        "drawChar" => {
            let ch = char::from_u32(args[1].as_int()? as u32).unwrap_or(' ');
            let text = ch.to_string();
            let (x, y, anchor) = (args[2].as_int()?, args[3].as_int()?, args[4].as_int()?);
            with_graphics_target(vm, this, |st, surf| st.draw_string(surf, &text, x, y, anchor))?;
            Ok(None)
        }
        "drawChars" => {
            let arr = req_ref(args[1], "drawChars")?;
            let off = args[2].as_int()?.max(0) as usize;
            let len = args[3].as_int()?.max(0) as usize;
            let text = match vm.heap.get_array(arr).map(|a| &a.data) {
                Some(ArrayData::Char(v)) => {
                    String::from_utf16_lossy(&v[off.min(v.len())..(off + len).min(v.len())])
                }
                _ => String::new(),
            };
            let (x, y, anchor) = (args[4].as_int()?, args[5].as_int()?, args[6].as_int()?);
            with_graphics_target(vm, this, |st, surf| st.draw_string(surf, &text, x, y, anchor))?;
            Ok(None)
        }
        "drawImage" => {
            let img_ref = req_ref(args[1], "drawImage")?;
            let (x, y, anchor) = (args[2].as_int()?, args[3].as_int()?, args[4].as_int()?);
            let src = match vm.heap.get_obj(img_ref).map(|o| &o.native) {
                Some(NativeData::Image(s)) => s.clone(),
                _ => return Ok(None),
            };
            with_graphics_target(vm, this, |st, surf| st.draw_image(surf, &src, x, y, anchor))?;
            Ok(None)
        }
        "drawRegion" => {
            let img_ref = req_ref(args[1], "drawRegion")?;
            let (sx, sy, sw, sh, trans, dx, dy, anchor) = (
                args[2].as_int()?,
                args[3].as_int()?,
                args[4].as_int()?,
                args[5].as_int()?,
                args[6].as_int()?,
                args[7].as_int()?,
                args[8].as_int()?,
                args[9].as_int()?,
            );
            let src = match vm.heap.get_obj(img_ref).map(|o| &o.native) {
                Some(NativeData::Image(s)) => s.clone(),
                _ => return Ok(None),
            };
            with_graphics_target(vm, this, |st, surf| {
                st.draw_region(surf, &src, sx, sy, sw, sh, trans, dx, dy, anchor)
            })?;
            Ok(None)
        }
        "drawRGB" => {
            let arr = req_ref(args[1], "drawRGB")?;
            let rgb = match vm.heap.get_array(arr).map(|a| &a.data) {
                Some(ArrayData::Int(v)) => v.clone(),
                _ => return Ok(None),
            };
            let (off, scan, x, y, w, h, alpha) = (
                args[2].as_int()?,
                args[3].as_int()?,
                args[4].as_int()?,
                args[5].as_int()?,
                args[6].as_int()?,
                args[7].as_int()?,
                args[8].as_int()? != 0,
            );
            with_graphics_target(vm, this, |st, surf| {
                st.draw_rgb(surf, &rgb, off, scan, x, y, w, h, alpha)
            })?;
            Ok(None)
        }
        "copyArea" => {
            let (xs, ys, w, h, xd, yd, anchor) = (
                args[1].as_int()?,
                args[2].as_int()?,
                args[3].as_int()?,
                args[4].as_int()?,
                args[5].as_int()?,
                args[6].as_int()?,
                args[7].as_int()?,
            );
            with_graphics_target(vm, this, |st, surf| {
                st.copy_area(surf, xs, ys, w, h, xd, yd, anchor)
            })?;
            Ok(None)
        }
        _ => Ok(None),
    }
}

fn dispatch_image(
    vm: &mut Vm,
    method: &str,
    desc: &str,
    args: Vec<Value>,
) -> Result<Option<Value>, String> {
    match method {
        "createImage" => {
            let surface = match desc {
                "(II)Ljavax/microedition/lcdui/Image;" => {
                    let w = args[0].as_int()?;
                    let h = args[1].as_int()?;
                    if w <= 0 || h <= 0 {
                        return Err("EX:java/lang/IllegalArgumentException:invalid image size".into());
                    }
                    Surface::new(w as usize, h as usize, 0xFFFFFFFF, true)
                }
                "(Ljava/lang/String;)Ljavax/microedition/lcdui/Image;" => {
                    let path_ref = req_ref(args[0], "Image.createImage(String)")?;
                    let path = vm.heap.get_string(path_ref).unwrap_or_default();
                    let data = vm
                        .jar
                        .get_resource(&path)
                        .ok_or_else(|| format!("EX:java/io/IOException:Resource not found: {path}"))?
                        .to_vec();
                    Surface::from_encoded_bytes(&data)
                        .map_err(|e| format!("EX:java/io/IOException:{e}"))?
                }
                "([BII)Ljavax/microedition/lcdui/Image;" => {
                    let arr = req_ref(args[0], "Image.createImage(byte[])")?;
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
                }
                "(Ljava/io/InputStream;)Ljavax/microedition/lcdui/Image;" => {
                    let stream = req_ref(args[0], "Image.createImage(InputStream)")?;
                    let mut bytes = Vec::new();
                    loop {
                        let b = stream_read_byte(vm, stream)?;
                        if b < 0 {
                            break;
                        }
                        bytes.push(b as u8);
                    }
                    Surface::from_encoded_bytes(&bytes)
                        .map_err(|e| format!("EX:java/io/IOException:{e}"))?
                }
                "(Ljavax/microedition/lcdui/Image;)Ljavax/microedition/lcdui/Image;" => {
                    let src_ref = req_ref(args[0], "Image.createImage(Image)")?;
                    let mut s = match vm.heap.get_obj(src_ref).map(|o| &o.native) {
                        Some(NativeData::Image(s)) => s.clone(),
                        _ => Surface::new(1, 1, 0xFF000000, false),
                    };
                    s.mutable = false;
                    s
                }
                "(Ljavax/microedition/lcdui/Image;IIIII)Ljavax/microedition/lcdui/Image;" => {
                    let src_ref = req_ref(args[0], "Image.createImage(region)")?;
                    let (x, y, w, h, trans) = (
                        args[1].as_int()?,
                        args[2].as_int()?,
                        args[3].as_int()?,
                        args[4].as_int()?,
                        args[5].as_int()?,
                    );
                    let src = match vm.heap.get_obj(src_ref).map(|o| &o.native) {
                        Some(NativeData::Image(s)) => s.clone(),
                        _ => Surface::new(1, 1, 0xFF000000, false),
                    };
                    src.extract_region(x, y, w, h, trans)
                }
                _ => Surface::new(1, 1, 0xFFFFFFFF, false),
            };
            let r = vm
                .heap
                .alloc_object("javax/microedition/lcdui/Image".into(), NativeData::Image(surface));
            Ok(Some(Value::Ref(Some(r))))
        }
        "createRGBImage" => {
            let arr = req_ref(args[0], "createRGBImage")?;
            let w = args[1].as_int()?.max(1) as usize;
            let h = args[2].as_int()?.max(1) as usize;
            let alpha = args[3].as_int()? != 0;
            let rgb = match vm.heap.get_array(arr).map(|a| &a.data) {
                Some(ArrayData::Int(v)) => v.clone(),
                _ => vec![0; w * h],
            };
            let surf = Surface::from_rgb_array(&rgb, w, h, alpha);
            let r = vm
                .heap
                .alloc_object("javax/microedition/lcdui/Image".into(), NativeData::Image(surf));
            Ok(Some(Value::Ref(Some(r))))
        }
        "getGraphics" => {
            let this = req_ref(args[0], "Image.getGraphics")?;
            let (w, h) = match vm.heap.get_obj(this).map(|o| &o.native) {
                Some(NativeData::Image(s)) => (s.width as i32, s.height as i32),
                _ => (1, 1),
            };
            let g = vm.heap.alloc_object(
                "javax/microedition/lcdui/Graphics".into(),
                NativeData::Graphics {
                    target: GraphicsTarget::Image(this),
                    state: GraphicsState::new(w, h),
                },
            );
            Ok(Some(Value::Ref(Some(g))))
        }
        "getWidth" => {
            let this = req_ref(args[0], "Image.getWidth")?;
            let w = match vm.heap.get_obj(this).map(|o| &o.native) {
                Some(NativeData::Image(s)) => s.width as i32,
                _ => 0,
            };
            Ok(Some(Value::Int(w)))
        }
        "getHeight" => {
            let this = req_ref(args[0], "Image.getHeight")?;
            let h = match vm.heap.get_obj(this).map(|o| &o.native) {
                Some(NativeData::Image(s)) => s.height as i32,
                _ => 0,
            };
            Ok(Some(Value::Int(h)))
        }
        "isMutable" => {
            let this = req_ref(args[0], "Image.isMutable")?;
            let m = match vm.heap.get_obj(this).map(|o| &o.native) {
                Some(NativeData::Image(s)) => s.mutable,
                _ => false,
            };
            Ok(Some(Value::Int(if m { 1 } else { 0 })))
        }
        "getRGB" => {
            let this = req_ref(args[0], "Image.getRGB")?;
            let dst = req_ref(args[1], "Image.getRGB dst")?;
            let (off, scan, x, y, w, h) = (
                args[2].as_int()?,
                args[3].as_int()?,
                args[4].as_int()?,
                args[5].as_int()?,
                args[6].as_int()?,
                args[7].as_int()?,
            );
            let src = match vm.heap.get_obj(this).map(|o| &o.native) {
                Some(NativeData::Image(s)) => s.clone(),
                _ => return Ok(None),
            };
            if let Some(a) = vm.heap.get_array_mut(dst) {
                if let ArrayData::Int(v) = &mut a.data {
                    for row in 0..h {
                        for col in 0..w {
                            let idx = off + row * scan + col;
                            if idx >= 0 && (idx as usize) < v.len() {
                                v[idx as usize] = src.get_pixel(x + col, y + row) as i32;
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

fn dispatch_font(
    vm: &mut Vm,
    method: &str,
    desc: &str,
    args: Vec<Value>,
) -> Result<Option<Value>, String> {
    match method {
        "getDefaultFont" => {
            let r = vm.heap.alloc_object(
                "javax/microedition/lcdui/Font".into(),
                NativeData::Font(FontSpec::default()),
            );
            Ok(Some(Value::Ref(Some(r))))
        }
        "getFont" => {
            let spec = if desc == "(III)Ljavax/microedition/lcdui/Font;" {
                FontSpec {
                    face: args[0].as_int()?,
                    style: args[1].as_int()?,
                    size: args[2].as_int()?,
                }
            } else {
                FontSpec::default()
            };
            let r = vm
                .heap
                .alloc_object("javax/microedition/lcdui/Font".into(), NativeData::Font(spec));
            Ok(Some(Value::Ref(Some(r))))
        }
        _ => {
            let this = req_ref(args[0], "Font")?;
            let spec = match vm.heap.get_obj(this).map(|o| &o.native) {
                Some(NativeData::Font(f)) => *f,
                _ => FontSpec::default(),
            };
            let val = match method {
                "getFace" => spec.face,
                "getStyle" => spec.style,
                "getSize" => spec.size,
                "isPlain" => if spec.style == 0 { 1 } else { 0 },
                "isBold" => if (spec.style & crate::graphics::STYLE_BOLD) != 0 { 1 } else { 0 },
                "isItalic" => if (spec.style & crate::graphics::STYLE_ITALIC) != 0 { 1 } else { 0 },
                "isUnderlined" => if (spec.style & crate::graphics::STYLE_UNDERLINED) != 0 { 1 } else { 0 },
                "getHeight" => spec.height(),
                "getBaselinePosition" => spec.baseline(),
                "charWidth" => spec.char_width(),
                "charsWidth" => args[3].as_int()? * spec.char_width(),
                "stringWidth" => {
                    let sref = req_ref(args[1], "Font.stringWidth")?;
                    let s = vm.heap.get_string(sref).unwrap_or_default();
                    spec.string_width(&s)
                }
                "substringWidth" => args[3].as_int()? * spec.char_width(),
                _ => 0,
            };
            Ok(Some(Value::Int(val)))
        }
    }
}

fn dispatch_command(
    vm: &mut Vm,
    method: &str,
    desc: &str,
    args: Vec<Value>,
) -> Result<Option<Value>, String> {
    let this = req_ref(args[0], "Command")?;
    match method {
        "<init>" => {
            let (label, long_label, command_type, priority) = if desc
                == "(Ljava/lang/String;Ljava/lang/String;II)V"
            {
                (
                    args[1].as_ref()?.and_then(|r| vm.heap.get_string(r)).unwrap_or_default(),
                    args[2].as_ref()?.and_then(|r| vm.heap.get_string(r)),
                    args[3].as_int()?,
                    args[4].as_int()?,
                )
            } else {
                (
                    args[1].as_ref()?.and_then(|r| vm.heap.get_string(r)).unwrap_or_default(),
                    None,
                    args[2].as_int()?,
                    args[3].as_int()?,
                )
            };
            if let Some(o) = vm.heap.get_obj_mut(this) {
                o.native = NativeData::Command {
                    label,
                    long_label,
                    command_type,
                    priority,
                };
            }
            Ok(None)
        }
        "getLabel" => {
            let s = match vm.heap.get_obj(this).map(|o| &o.native) {
                Some(NativeData::Command { label, .. }) => label.clone(),
                _ => String::new(),
            };
            Ok(Some(Value::Ref(Some(vm.heap.alloc_string(&s)))))
        }
        "getLongLabel" => {
            let s = match vm.heap.get_obj(this).map(|o| &o.native) {
                Some(NativeData::Command { long_label, .. }) => long_label.clone(),
                _ => None,
            };
            Ok(Some(Value::Ref(s.map(|x| vm.heap.alloc_string(&x)))))
        }
        "getCommandType" => {
            let v = match vm.heap.get_obj(this).map(|o| &o.native) {
                Some(NativeData::Command { command_type, .. }) => *command_type,
                _ => 1,
            };
            Ok(Some(Value::Int(v)))
        }
        "getPriority" => {
            let v = match vm.heap.get_obj(this).map(|o| &o.native) {
                Some(NativeData::Command { priority, .. }) => *priority,
                _ => 0,
            };
            Ok(Some(Value::Int(v)))
        }
        _ => Ok(None),
    }
}

fn dispatch_ticker(vm: &mut Vm, method: &str, args: Vec<Value>) -> Result<Option<Value>, String> {
    let this = req_ref(args[0], "Ticker")?;
    match method {
        "<init>" | "setString" => {
            let s = args[1]
                .as_ref()?
                .and_then(|r| vm.heap.get_string(r))
                .unwrap_or_default();
            if let Some(o) = vm.heap.get_obj_mut(this) {
                o.native = NativeData::Ticker(s);
            }
            Ok(None)
        }
        "getString" => {
            let s = match vm.heap.get_obj(this).map(|o| &o.native) {
                Some(NativeData::Ticker(t)) => t.clone(),
                _ => String::new(),
            };
            Ok(Some(Value::Ref(Some(vm.heap.alloc_string(&s)))))
        }
        _ => Ok(None),
    }
}

fn dispatch_list(
    vm: &mut Vm,
    method: &str,
    desc: &str,
    args: Vec<Value>,
) -> Result<Option<Value>, String> {
    let this = req_ref(args[0], "List")?;
    match method {
        "<init>" => {
            let title = args[1].as_ref()?.and_then(|r| vm.heap.get_string(r));
            let list_type = args[2].as_int()?;
            let mut items = Vec::new();
            if args.len() >= 4 {
                if let Some(arr_ref) = args[3].as_ref()? {
                    let elem_refs = match vm.heap.get_array(arr_ref).map(|a| &a.data) {
                        Some(ArrayData::Ref(v)) => v.clone(),
                        _ => Vec::new(),
                    };
                    for er in elem_refs {
                        let text = er.and_then(|r| vm.heap.get_string(r)).unwrap_or_default();
                        items.push(ListItem {
                            text,
                            image: None,
                            selected: false,
                        });
                    }
                }
            }
            let sel_cmd = vm
                .static_fields
                .get(&(
                    "javax/microedition/lcdui/List".into(),
                    "SELECT_COMMAND".into(),
                    "Ljavax/microedition/lcdui/Command;".into(),
                ))
                .and_then(|v| v.as_ref().ok().flatten());
            if let Some(o) = vm.heap.get_obj_mut(this) {
                if let NativeData::Displayable(d) = &mut o.native {
                    d.title = title;
                    d.kind = DisplayableKind::List {
                        list_type,
                        items,
                        selected_index: 0,
                        select_command: sel_cmd,
                    };
                }
            }
            Ok(None)
        }
        "append" => {
            let text = args[1]
                .as_ref()?
                .and_then(|r| vm.heap.get_string(r))
                .unwrap_or_default();
            let image = args[2].as_ref()?;
            let mut idx = 0;
            if let Some(o) = vm.heap.get_obj_mut(this) {
                if let NativeData::Displayable(d) = &mut o.native {
                    if let DisplayableKind::List { items, .. } = &mut d.kind {
                        idx = items.len() as i32;
                        items.push(ListItem {
                            text,
                            image,
                            selected: false,
                        });
                    }
                }
            }
            vm.repaint_requested = true;
            Ok(Some(Value::Int(idx)))
        }
        "getSelectedIndex" => {
            let idx = match vm.heap.get_obj(this).map(|o| &o.native) {
                Some(NativeData::Displayable(d)) => match &d.kind {
                    DisplayableKind::List { selected_index, items, .. } => {
                        if items.is_empty() { -1 } else { *selected_index as i32 }
                    }
                    _ => -1,
                },
                _ => -1,
            };
            Ok(Some(Value::Int(idx)))
        }
        "setSelectedIndex" => {
            let idx = args[1].as_int()?.max(0) as usize;
            let sel = args[2].as_int()? != 0;
            if let Some(o) = vm.heap.get_obj_mut(this) {
                if let NativeData::Displayable(d) = &mut o.native {
                    if let DisplayableKind::List {
                        items,
                        selected_index,
                        ..
                    } = &mut d.kind
                    {
                        if idx < items.len() {
                            items[idx].selected = sel;
                            if sel {
                                *selected_index = idx;
                            }
                        }
                    }
                }
            }
            Ok(None)
        }
        "getString" => {
            let idx = args[1].as_int()? as usize;
            let text = match vm.heap.get_obj(this).map(|o| &o.native) {
                Some(NativeData::Displayable(d)) => match &d.kind {
                    DisplayableKind::List { items, .. } => {
                        items.get(idx).map(|i| i.text.clone()).unwrap_or_default()
                    }
                    _ => String::new(),
                },
                _ => String::new(),
            };
            Ok(Some(Value::Ref(Some(vm.heap.alloc_string(&text)))))
        }
        "size" => {
            let sz = match vm.heap.get_obj(this).map(|o| &o.native) {
                Some(NativeData::Displayable(d)) => match &d.kind {
                    DisplayableKind::List { items, .. } => items.len() as i32,
                    _ => 0,
                },
                _ => 0,
            };
            Ok(Some(Value::Int(sz)))
        }
        "delete" => {
            let idx = args[1].as_int()? as usize;
            if let Some(o) = vm.heap.get_obj_mut(this) {
                if let NativeData::Displayable(d) = &mut o.native {
                    if let DisplayableKind::List { items, .. } = &mut d.kind {
                        if idx < items.len() {
                            items.remove(idx);
                        }
                    }
                }
            }
            Ok(None)
        }
        "deleteAll" => {
            if let Some(o) = vm.heap.get_obj_mut(this) {
                if let NativeData::Displayable(d) = &mut o.native {
                    if let DisplayableKind::List { items, selected_index, .. } = &mut d.kind {
                        items.clear();
                        *selected_index = 0;
                    }
                }
            }
            Ok(None)
        }
        "setSelectCommand" => {
            let cmd = args[1].as_ref()?;
            if let Some(o) = vm.heap.get_obj_mut(this) {
                if let NativeData::Displayable(d) = &mut o.native {
                    if let DisplayableKind::List { select_command, .. } = &mut d.kind {
                        *select_command = cmd;
                    }
                }
            }
            Ok(None)
        }
        _ => dispatch_displayable(vm, method, desc, args),
    }
}

fn dispatch_form(
    vm: &mut Vm,
    method: &str,
    desc: &str,
    args: Vec<Value>,
) -> Result<Option<Value>, String> {
    let this = req_ref(args[0], "Form")?;
    match method {
        "<init>" => {
            let title = args[1].as_ref()?.and_then(|r| vm.heap.get_string(r));
            let mut items = Vec::new();
            if args.len() >= 3 {
                if let Some(arr_ref) = args[2].as_ref()? {
                    if let Some(ArrayData::Ref(v)) = vm.heap.get_array(arr_ref).map(|a| &a.data) {
                        for r in v.iter().flatten() {
                            items.push(*r);
                        }
                    }
                }
            }
            if let Some(o) = vm.heap.get_obj_mut(this) {
                if let NativeData::Displayable(d) = &mut o.native {
                    d.title = title;
                    d.kind = DisplayableKind::Form { items, scroll_y: 0 };
                }
            }
            Ok(None)
        }
        "append" => {
            let item_ref = if desc == "(Ljava/lang/String;)I" {
                let text = args[1]
                    .as_ref()?
                    .and_then(|r| vm.heap.get_string(r))
                    .unwrap_or_default();
                vm.heap.alloc_object(
                    "javax/microedition/lcdui/StringItem".into(),
                    NativeData::Item(ItemData {
                        label: String::new(),
                        kind: ItemKind::StringItem { text },
                    }),
                )
            } else if desc == "(Ljavax/microedition/lcdui/Image;)I" {
                let img = args[1].as_ref()?;
                vm.heap.alloc_object(
                    "javax/microedition/lcdui/ImageItem".into(),
                    NativeData::Item(ItemData {
                        label: String::new(),
                        kind: ItemKind::ImageItem {
                            image: img,
                            alt_text: String::new(),
                        },
                    }),
                )
            } else {
                req_ref(args[1], "Form.append(Item)")?
            };
            let mut idx = 0;
            if let Some(o) = vm.heap.get_obj_mut(this) {
                if let NativeData::Displayable(d) = &mut o.native {
                    if let DisplayableKind::Form { items, .. } = &mut d.kind {
                        idx = items.len() as i32;
                        items.push(item_ref);
                    }
                }
            }
            vm.repaint_requested = true;
            Ok(Some(Value::Int(idx)))
        }
        "deleteAll" => {
            if let Some(o) = vm.heap.get_obj_mut(this) {
                if let NativeData::Displayable(d) = &mut o.native {
                    if let DisplayableKind::Form { items, .. } = &mut d.kind {
                        items.clear();
                    }
                }
            }
            Ok(None)
        }
        "size" => {
            let sz = match vm.heap.get_obj(this).map(|o| &o.native) {
                Some(NativeData::Displayable(d)) => match &d.kind {
                    DisplayableKind::Form { items, .. } => items.len() as i32,
                    _ => 0,
                },
                _ => 0,
            };
            Ok(Some(Value::Int(sz)))
        }
        "get" => {
            let idx = args[1].as_int()? as usize;
            let r = match vm.heap.get_obj(this).map(|o| &o.native) {
                Some(NativeData::Displayable(d)) => match &d.kind {
                    DisplayableKind::Form { items, .. } => items.get(idx).copied(),
                    _ => None,
                },
                _ => None,
            };
            Ok(Some(Value::Ref(r)))
        }
        "setItemStateListener" => Ok(None),
        _ => dispatch_displayable(vm, method, desc, args),
    }
}

fn dispatch_alert(
    vm: &mut Vm,
    method: &str,
    desc: &str,
    args: Vec<Value>,
) -> Result<Option<Value>, String> {
    let this = req_ref(args[0], "Alert")?;
    match method {
        "<init>" => {
            let title = args[1].as_ref()?.and_then(|r| vm.heap.get_string(r));
            let text = if args.len() >= 3 {
                args[2]
                    .as_ref()?
                    .and_then(|r| vm.heap.get_string(r))
                    .unwrap_or_default()
            } else {
                String::new()
            };
            let image = if args.len() >= 4 {
                args[3].as_ref()?
            } else {
                None
            };
            if let Some(o) = vm.heap.get_obj_mut(this) {
                if let NativeData::Displayable(d) = &mut o.native {
                    d.title = title;
                    d.kind = DisplayableKind::Alert {
                        text,
                        alert_type: 1,
                        timeout: 2000,
                        image,
                    };
                }
            }
            Ok(None)
        }
        "setString" => {
            let s = args[1]
                .as_ref()?
                .and_then(|r| vm.heap.get_string(r))
                .unwrap_or_default();
            if let Some(o) = vm.heap.get_obj_mut(this) {
                if let NativeData::Displayable(d) = &mut o.native {
                    if let DisplayableKind::Alert { text, .. } = &mut d.kind {
                        *text = s;
                    }
                }
            }
            Ok(None)
        }
        "setTimeout" => {
            let t = args[1].as_int()?;
            if let Some(o) = vm.heap.get_obj_mut(this) {
                if let NativeData::Displayable(d) = &mut o.native {
                    if let DisplayableKind::Alert { timeout, .. } = &mut d.kind {
                        *timeout = t;
                    }
                }
            }
            Ok(None)
        }
        "getString" => {
            let s = match vm.heap.get_obj(this).map(|o| &o.native) {
                Some(NativeData::Displayable(d)) => match &d.kind {
                    DisplayableKind::Alert { text, .. } => text.clone(),
                    _ => String::new(),
                },
                _ => String::new(),
            };
            Ok(Some(Value::Ref(Some(vm.heap.alloc_string(&s)))))
        }
        _ => dispatch_displayable(vm, method, desc, args),
    }
}

fn dispatch_textbox(
    vm: &mut Vm,
    method: &str,
    desc: &str,
    args: Vec<Value>,
) -> Result<Option<Value>, String> {
    let this = req_ref(args[0], "TextBox")?;
    match method {
        "<init>" => {
            let title = args[1].as_ref()?.and_then(|r| vm.heap.get_string(r));
            let text = args[2]
                .as_ref()?
                .and_then(|r| vm.heap.get_string(r))
                .unwrap_or_default();
            let max_size = args[3].as_int()?;
            let constraints = args[4].as_int()?;
            if let Some(o) = vm.heap.get_obj_mut(this) {
                if let NativeData::Displayable(d) = &mut o.native {
                    d.title = title;
                    d.kind = DisplayableKind::TextBox {
                        text,
                        max_size,
                        constraints,
                    };
                }
            }
            Ok(None)
        }
        "getString" => {
            let s = match vm.heap.get_obj(this).map(|o| &o.native) {
                Some(NativeData::Displayable(d)) => match &d.kind {
                    DisplayableKind::TextBox { text, .. } => text.clone(),
                    _ => String::new(),
                },
                _ => String::new(),
            };
            Ok(Some(Value::Ref(Some(vm.heap.alloc_string(&s)))))
        }
        "setString" => {
            let s = args[1]
                .as_ref()?
                .and_then(|r| vm.heap.get_string(r))
                .unwrap_or_default();
            if let Some(o) = vm.heap.get_obj_mut(this) {
                if let NativeData::Displayable(d) = &mut o.native {
                    if let DisplayableKind::TextBox { text, .. } = &mut d.kind {
                        *text = s;
                    }
                }
            }
            Ok(None)
        }
        _ => dispatch_displayable(vm, method, desc, args),
    }
}

fn dispatch_item(
    vm: &mut Vm,
    cls: &str,
    method: &str,
    _desc: &str,
    args: Vec<Value>,
) -> Result<Option<Value>, String> {
    let this = req_ref(args[0], "Item")?;
    match (cls, method) {
        ("javax/microedition/lcdui/StringItem", "<init>") => {
            let label = args[1].as_ref()?.and_then(|r| vm.heap.get_string(r)).unwrap_or_default();
            let text = args[2].as_ref()?.and_then(|r| vm.heap.get_string(r)).unwrap_or_default();
            if let Some(o) = vm.heap.get_obj_mut(this) {
                o.native = NativeData::Item(ItemData {
                    label,
                    kind: ItemKind::StringItem { text },
                });
            }
            Ok(None)
        }
        ("javax/microedition/lcdui/ImageItem", "<init>") => {
            let label = args[1].as_ref()?.and_then(|r| vm.heap.get_string(r)).unwrap_or_default();
            let image = args[2].as_ref()?;
            let alt_text = args[4].as_ref()?.and_then(|r| vm.heap.get_string(r)).unwrap_or_default();
            if let Some(o) = vm.heap.get_obj_mut(this) {
                o.native = NativeData::Item(ItemData {
                    label,
                    kind: ItemKind::ImageItem { image, alt_text },
                });
            }
            Ok(None)
        }
        ("javax/microedition/lcdui/TextField", "<init>") => {
            let label = args[1].as_ref()?.and_then(|r| vm.heap.get_string(r)).unwrap_or_default();
            let text = args[2].as_ref()?.and_then(|r| vm.heap.get_string(r)).unwrap_or_default();
            let max_size = args[3].as_int()?;
            let constraints = args[4].as_int()?;
            if let Some(o) = vm.heap.get_obj_mut(this) {
                o.native = NativeData::Item(ItemData {
                    label,
                    kind: ItemKind::TextField {
                        text,
                        max_size,
                        constraints,
                    },
                });
            }
            Ok(None)
        }
        ("javax/microedition/lcdui/Gauge", "<init>") => {
            let label = args[1].as_ref()?.and_then(|r| vm.heap.get_string(r)).unwrap_or_default();
            let interactive = args[2].as_int()? != 0;
            let max_value = args[3].as_int()?;
            let value = args[4].as_int()?;
            if let Some(o) = vm.heap.get_obj_mut(this) {
                o.native = NativeData::Item(ItemData {
                    label,
                    kind: ItemKind::Gauge {
                        max_value,
                        value,
                        interactive,
                    },
                });
            }
            Ok(None)
        }
        ("javax/microedition/lcdui/ChoiceGroup", "<init>") => {
            let label = args[1].as_ref()?.and_then(|r| vm.heap.get_string(r)).unwrap_or_default();
            let choice_type = args[2].as_int()?;
            if let Some(o) = vm.heap.get_obj_mut(this) {
                o.native = NativeData::Item(ItemData {
                    label,
                    kind: ItemKind::ChoiceGroup {
                        choice_type,
                        items: Vec::new(),
                        selected_index: 0,
                    },
                });
            }
            Ok(None)
        }
        (_, "setText") => {
            let s = args[1].as_ref()?.and_then(|r| vm.heap.get_string(r)).unwrap_or_default();
            if let Some(o) = vm.heap.get_obj_mut(this) {
                if let NativeData::Item(it) = &mut o.native {
                    if let ItemKind::StringItem { text } = &mut it.kind {
                        *text = s;
                    }
                }
            }
            vm.repaint_requested = true;
            Ok(None)
        }
        (_, "getText") | (_, "getString") => {
            let s = match vm.heap.get_obj(this).map(|o| &o.native) {
                Some(NativeData::Item(it)) => match &it.kind {
                    ItemKind::StringItem { text } => text.clone(),
                    ItemKind::TextField { text, .. } => text.clone(),
                    _ => String::new(),
                },
                _ => String::new(),
            };
            Ok(Some(Value::Ref(Some(vm.heap.alloc_string(&s)))))
        }
        (_, "setValue") => {
            let v = args[1].as_int()?;
            if let Some(o) = vm.heap.get_obj_mut(this) {
                if let NativeData::Item(it) = &mut o.native {
                    if let ItemKind::Gauge { value, .. } = &mut it.kind {
                        *value = v;
                    }
                }
            }
            vm.repaint_requested = true;
            Ok(None)
        }
        (_, "getValue") => {
            let v = match vm.heap.get_obj(this).map(|o| &o.native) {
                Some(NativeData::Item(it)) => match &it.kind {
                    ItemKind::Gauge { value, .. } => *value,
                    _ => 0,
                },
                _ => 0,
            };
            Ok(Some(Value::Int(v)))
        }
        _ => Ok(None),
    }
}

fn dispatch_layer(vm: &mut Vm, method: &str, args: Vec<Value>) -> Result<Option<Value>, String> {
    let this = req_ref(args[0], "Layer")?;
    match method {
        "setPosition" => {
            let (nx, ny) = (args[1].as_int()?, args[2].as_int()?);
            if let Some(o) = vm.heap.get_obj_mut(this) {
                match &mut o.native {
                    NativeData::Sprite(s) => {
                        s.x = nx;
                        s.y = ny;
                    }
                    NativeData::TiledLayer(t) => {
                        t.x = nx;
                        t.y = ny;
                    }
                    _ => {}
                }
            }
            Ok(None)
        }
        "move" => {
            let (dx, dy) = (args[1].as_int()?, args[2].as_int()?);
            if let Some(o) = vm.heap.get_obj_mut(this) {
                match &mut o.native {
                    NativeData::Sprite(s) => {
                        s.x += dx;
                        s.y += dy;
                    }
                    NativeData::TiledLayer(t) => {
                        t.x += dx;
                        t.y += dy;
                    }
                    _ => {}
                }
            }
            Ok(None)
        }
        "getX" => {
            let v = match vm.heap.get_obj(this).map(|o| &o.native) {
                Some(NativeData::Sprite(s)) => s.x,
                Some(NativeData::TiledLayer(t)) => t.x,
                _ => 0,
            };
            Ok(Some(Value::Int(v)))
        }
        "getY" => {
            let v = match vm.heap.get_obj(this).map(|o| &o.native) {
                Some(NativeData::Sprite(s)) => s.y,
                Some(NativeData::TiledLayer(t)) => t.y,
                _ => 0,
            };
            Ok(Some(Value::Int(v)))
        }
        "getWidth" => {
            let v = match vm.heap.get_obj(this).map(|o| &o.native) {
                Some(NativeData::Sprite(s)) => {
                    let (w, _) = transformed_dims(s.frame_w as usize, s.frame_h as usize, s.transform);
                    w as i32
                }
                Some(NativeData::TiledLayer(t)) => t.cols as i32 * t.tile_w,
                _ => 0,
            };
            Ok(Some(Value::Int(v)))
        }
        "getHeight" => {
            let v = match vm.heap.get_obj(this).map(|o| &o.native) {
                Some(NativeData::Sprite(s)) => {
                    let (_, h) = transformed_dims(s.frame_w as usize, s.frame_h as usize, s.transform);
                    h as i32
                }
                Some(NativeData::TiledLayer(t)) => t.rows as i32 * t.tile_h,
                _ => 0,
            };
            Ok(Some(Value::Int(v)))
        }
        "setVisible" => {
            let vis = args[1].as_int()? != 0;
            if let Some(o) = vm.heap.get_obj_mut(this) {
                match &mut o.native {
                    NativeData::Sprite(s) => s.visible = vis,
                    NativeData::TiledLayer(t) => t.visible = vis,
                    _ => {}
                }
            }
            Ok(None)
        }
        "isVisible" => {
            let vis = match vm.heap.get_obj(this).map(|o| &o.native) {
                Some(NativeData::Sprite(s)) => s.visible,
                Some(NativeData::TiledLayer(t)) => t.visible,
                _ => false,
            };
            Ok(Some(Value::Int(if vis { 1 } else { 0 })))
        }
        _ => Ok(None),
    }
}

fn dispatch_sprite(
    vm: &mut Vm,
    method: &str,
    desc: &str,
    args: Vec<Value>,
) -> Result<Option<Value>, String> {
    let this = req_ref(args[0], "Sprite")?;
    match method {
        "<init>" => {
            let sp = if desc == "(Ljavax/microedition/lcdui/game/Sprite;)V" {
                let other = req_ref(args[1], "Sprite copy")?;
                match vm.heap.get_obj(other).map(|o| &o.native) {
                    Some(NativeData::Sprite(s)) => s.clone(),
                    _ => return Err("Invalid Sprite copy".into()),
                }
            } else {
                let img_ref = req_ref(args[1], "Sprite image")?;
                let (iw, ih) = match vm.heap.get_obj(img_ref).map(|o| &o.native) {
                    Some(NativeData::Image(s)) => (s.width as i32, s.height as i32),
                    _ => (1, 1),
                };
                let (fw, fh) = if args.len() >= 4 {
                    (args[2].as_int()?.max(1), args[3].as_int()?.max(1))
                } else {
                    (iw, ih)
                };
                let cols = (iw / fw).max(1);
                let rows = (ih / fh).max(1);
                let total = (cols * rows) as usize;
                SpriteData {
                    image: img_ref,
                    frame_w: fw,
                    frame_h: fh,
                    x: 0,
                    y: 0,
                    visible: true,
                    frame_seq: (0..total as i32).collect(),
                    seq_index: 0,
                    ref_x: 0,
                    ref_y: 0,
                    transform: TRANS_NONE,
                    coll_x: 0,
                    coll_y: 0,
                    coll_w: fw,
                    coll_h: fh,
                }
            };
            if let Some(o) = vm.heap.get_obj_mut(this) {
                o.native = NativeData::Sprite(sp);
            }
            Ok(None)
        }
        "setFrame" => {
            let idx = args[1].as_int()?.max(0) as usize;
            if let Some(o) = vm.heap.get_obj_mut(this) {
                if let NativeData::Sprite(s) = &mut o.native {
                    if idx < s.frame_seq.len() {
                        s.seq_index = idx;
                    }
                }
            }
            Ok(None)
        }
        "getFrame" => {
            let v = match vm.heap.get_obj(this).map(|o| &o.native) {
                Some(NativeData::Sprite(s)) => s.seq_index as i32,
                _ => 0,
            };
            Ok(Some(Value::Int(v)))
        }
        "nextFrame" => {
            if let Some(o) = vm.heap.get_obj_mut(this) {
                if let NativeData::Sprite(s) = &mut o.native {
                    if !s.frame_seq.is_empty() {
                        s.seq_index = (s.seq_index + 1) % s.frame_seq.len();
                    }
                }
            }
            Ok(None)
        }
        "prevFrame" => {
            if let Some(o) = vm.heap.get_obj_mut(this) {
                if let NativeData::Sprite(s) = &mut o.native {
                    if !s.frame_seq.is_empty() {
                        s.seq_index = (s.seq_index + s.frame_seq.len() - 1) % s.frame_seq.len();
                    }
                }
            }
            Ok(None)
        }
        "setFrameSequence" => {
            let seq = match args[1].as_ref()? {
                Some(arr_ref) => match vm.heap.get_array(arr_ref).map(|a| &a.data) {
                    Some(ArrayData::Int(v)) => Some(v.clone()),
                    _ => None,
                },
                None => None,
            };
            if let Some(o) = vm.heap.get_obj_mut(this) {
                if let NativeData::Sprite(s) = &mut o.native {
                    if let Some(v) = seq {
                        s.frame_seq = v;
                        s.seq_index = 0;
                    }
                }
            }
            Ok(None)
        }
        "getFrameSequenceLength" => {
            let v = match vm.heap.get_obj(this).map(|o| &o.native) {
                Some(NativeData::Sprite(s)) => s.frame_seq.len() as i32,
                _ => 0,
            };
            Ok(Some(Value::Int(v)))
        }
        "defineReferencePixel" => {
            let (rx, ry) = (args[1].as_int()?, args[2].as_int()?);
            if let Some(o) = vm.heap.get_obj_mut(this) {
                if let NativeData::Sprite(s) = &mut o.native {
                    s.ref_x = rx;
                    s.ref_y = ry;
                }
            }
            Ok(None)
        }
        "setRefPixelPosition" => {
            let (px, py) = (args[1].as_int()?, args[2].as_int()?);
            if let Some(o) = vm.heap.get_obj_mut(this) {
                if let NativeData::Sprite(s) = &mut o.native {
                    s.x = px - s.ref_x;
                    s.y = py - s.ref_y;
                }
            }
            Ok(None)
        }
        "getRefPixelX" => {
            let v = match vm.heap.get_obj(this).map(|o| &o.native) {
                Some(NativeData::Sprite(s)) => s.x + s.ref_x,
                _ => 0,
            };
            Ok(Some(Value::Int(v)))
        }
        "getRefPixelY" => {
            let v = match vm.heap.get_obj(this).map(|o| &o.native) {
                Some(NativeData::Sprite(s)) => s.y + s.ref_y,
                _ => 0,
            };
            Ok(Some(Value::Int(v)))
        }
        "setTransform" => {
            let t = args[1].as_int()?;
            if let Some(o) = vm.heap.get_obj_mut(this) {
                if let NativeData::Sprite(s) = &mut o.native {
                    s.transform = t;
                }
            }
            Ok(None)
        }
        "defineCollisionRectangle" => {
            let (cx, cy, cw, ch) = (
                args[1].as_int()?,
                args[2].as_int()?,
                args[3].as_int()?,
                args[4].as_int()?,
            );
            if let Some(o) = vm.heap.get_obj_mut(this) {
                if let NativeData::Sprite(s) = &mut o.native {
                    s.coll_x = cx;
                    s.coll_y = cy;
                    s.coll_w = cw;
                    s.coll_h = ch;
                }
            }
            Ok(None)
        }
        "collidesWith" => {
            let s1 = match vm.heap.get_obj(this).map(|o| &o.native) {
                Some(NativeData::Sprite(s)) if s.visible => s.clone(),
                _ => return Ok(Some(Value::Int(0))),
            };
            let other_ref = req_ref(args[1], "Sprite.collidesWith")?;
            let (r1x, r1y, r1w, r1h) = (s1.x + s1.coll_x, s1.y + s1.coll_y, s1.coll_w, s1.coll_h);
            let hit = match vm.heap.get_obj(other_ref).map(|o| &o.native) {
                Some(NativeData::Sprite(s2)) if s2.visible => {
                    let (r2x, r2y, r2w, r2h) =
                        (s2.x + s2.coll_x, s2.y + s2.coll_y, s2.coll_w, s2.coll_h);
                    r1x < r2x + r2w && r1x + r1w > r2x && r1y < r2y + r2h && r1y + r1h > r2y
                }
                Some(NativeData::TiledLayer(tl)) if tl.visible => {
                    let mut collided = false;
                    for row in 0..tl.rows {
                        for col in 0..tl.cols {
                            if tl.cells[row * tl.cols + col] != 0 {
                                let tx = tl.x + col as i32 * tl.tile_w;
                                let ty = tl.y + row as i32 * tl.tile_h;
                                if r1x < tx + tl.tile_w
                                    && r1x + r1w > tx
                                    && r1y < ty + tl.tile_h
                                    && r1y + r1h > ty
                                {
                                    collided = true;
                                    break;
                                }
                            }
                        }
                        if collided {
                            break;
                        }
                    }
                    collided
                }
                _ => false,
            };
            Ok(Some(Value::Int(if hit { 1 } else { 0 })))
        }
        "paint" => {
            let gfx_ref = req_ref(args[1], "Sprite.paint")?;
            let Some(sp) = vm.heap.get_obj(this).and_then(|o| match &o.native {
                NativeData::Sprite(s) if s.visible => Some(s.clone()),
                _ => None,
            }) else {
                return Ok(None);
            };
            let Some(src) = vm.heap.get_obj(sp.image).and_then(|o| match &o.native {
                NativeData::Image(s) => Some(s.clone()),
                _ => None,
            }) else {
                return Ok(None);
            };
            let frame_idx = sp.frame_seq.get(sp.seq_index).copied().unwrap_or(0);
            let cols = (src.width as i32 / sp.frame_w).max(1);
            let sx = (frame_idx % cols) * sp.frame_w;
            let sy = (frame_idx / cols) * sp.frame_h;
            with_graphics_target(vm, gfx_ref, |st, surf| {
                st.draw_region(
                    surf,
                    &src,
                    sx,
                    sy,
                    sp.frame_w,
                    sp.frame_h,
                    sp.transform,
                    sp.x,
                    sp.y,
                    crate::graphics::LEFT | crate::graphics::TOP,
                );
            })?;
            Ok(None)
        }
        _ => dispatch_layer(vm, method, args),
    }
}

fn dispatch_tiled_layer(
    vm: &mut Vm,
    method: &str,
    _desc: &str,
    args: Vec<Value>,
) -> Result<Option<Value>, String> {
    let this = req_ref(args[0], "TiledLayer")?;
    match method {
        "<init>" => {
            let cols = args[1].as_int()?.max(1) as usize;
            let rows = args[2].as_int()?.max(1) as usize;
            let img_ref = req_ref(args[3], "TiledLayer image")?;
            let tile_w = args[4].as_int()?.max(1);
            let tile_h = args[5].as_int()?.max(1);
            let tl = TiledLayerData {
                image: img_ref,
                cols,
                rows,
                tile_w,
                tile_h,
                x: 0,
                y: 0,
                visible: true,
                cells: vec![0; cols * rows],
                animated_tiles: Vec::new(),
            };
            if let Some(o) = vm.heap.get_obj_mut(this) {
                o.native = NativeData::TiledLayer(tl);
            }
            Ok(None)
        }
        "setCell" => {
            let col = args[1].as_int()? as usize;
            let row = args[2].as_int()? as usize;
            let tile = args[3].as_int()?;
            if let Some(o) = vm.heap.get_obj_mut(this) {
                if let NativeData::TiledLayer(t) = &mut o.native {
                    if col < t.cols && row < t.rows {
                        t.cells[row * t.cols + col] = tile;
                    }
                }
            }
            Ok(None)
        }
        "getCell" => {
            let col = args[1].as_int()? as usize;
            let row = args[2].as_int()? as usize;
            let v = match vm.heap.get_obj(this).map(|o| &o.native) {
                Some(NativeData::TiledLayer(t)) if col < t.cols && row < t.rows => {
                    t.cells[row * t.cols + col]
                }
                _ => 0,
            };
            Ok(Some(Value::Int(v)))
        }
        "fillCells" => {
            let (c, r, nc, nr, tile) = (
                args[1].as_int()? as usize,
                args[2].as_int()? as usize,
                args[3].as_int()? as usize,
                args[4].as_int()? as usize,
                args[5].as_int()?,
            );
            if let Some(o) = vm.heap.get_obj_mut(this) {
                if let NativeData::TiledLayer(t) = &mut o.native {
                    for row in r..(r + nr).min(t.rows) {
                        for col in c..(c + nc).min(t.cols) {
                            t.cells[row * t.cols + col] = tile;
                        }
                    }
                }
            }
            Ok(None)
        }
        "createAnimatedTile" => {
            let static_tile = args[1].as_int()?;
            let mut idx = -1;
            if let Some(o) = vm.heap.get_obj_mut(this) {
                if let NativeData::TiledLayer(t) = &mut o.native {
                    t.animated_tiles.push(static_tile);
                    idx = -(t.animated_tiles.len() as i32);
                }
            }
            Ok(Some(Value::Int(idx)))
        }
        "setAnimatedTile" => {
            let anim_idx = args[1].as_int()?;
            let static_tile = args[2].as_int()?;
            if anim_idx < 0 {
                let i = (-anim_idx - 1) as usize;
                if let Some(o) = vm.heap.get_obj_mut(this) {
                    if let NativeData::TiledLayer(t) = &mut o.native {
                        if i < t.animated_tiles.len() {
                            t.animated_tiles[i] = static_tile;
                        }
                    }
                }
            }
            Ok(None)
        }
        "getColumns" => {
            let v = match vm.heap.get_obj(this).map(|o| &o.native) {
                Some(NativeData::TiledLayer(t)) => t.cols as i32,
                _ => 0,
            };
            Ok(Some(Value::Int(v)))
        }
        "getRows" => {
            let v = match vm.heap.get_obj(this).map(|o| &o.native) {
                Some(NativeData::TiledLayer(t)) => t.rows as i32,
                _ => 0,
            };
            Ok(Some(Value::Int(v)))
        }
        "getCellWidth" => {
            let v = match vm.heap.get_obj(this).map(|o| &o.native) {
                Some(NativeData::TiledLayer(t)) => t.tile_w,
                _ => 0,
            };
            Ok(Some(Value::Int(v)))
        }
        "getCellHeight" => {
            let v = match vm.heap.get_obj(this).map(|o| &o.native) {
                Some(NativeData::TiledLayer(t)) => t.tile_h,
                _ => 0,
            };
            Ok(Some(Value::Int(v)))
        }
        "paint" => {
            let gfx_ref = req_ref(args[1], "TiledLayer.paint")?;
            let Some(tl) = vm.heap.get_obj(this).and_then(|o| match &o.native {
                NativeData::TiledLayer(t) if t.visible => Some(t.clone()),
                _ => None,
            }) else {
                return Ok(None);
            };
            let Some(src) = vm.heap.get_obj(tl.image).and_then(|o| match &o.native {
                NativeData::Image(s) => Some(s.clone()),
                _ => None,
            }) else {
                return Ok(None);
            };
            let img_cols = (src.width as i32 / tl.tile_w).max(1);
            with_graphics_target(vm, gfx_ref, |st, surf| {
                for row in 0..tl.rows {
                    for col in 0..tl.cols {
                        let mut tile = tl.cells[row * tl.cols + col];
                        if tile < 0 {
                            let idx = (-tile - 1) as usize;
                            tile = tl.animated_tiles.get(idx).copied().unwrap_or(0);
                        }
                        if tile <= 0 {
                            continue;
                        }
                        let t0 = tile - 1;
                        let sx = (t0 % img_cols) * tl.tile_w;
                        let sy = (t0 / img_cols) * tl.tile_h;
                        let dx = tl.x + col as i32 * tl.tile_w;
                        let dy = tl.y + row as i32 * tl.tile_h;
                        st.draw_region(
                            surf,
                            &src,
                            sx,
                            sy,
                            tl.tile_w,
                            tl.tile_h,
                            TRANS_NONE,
                            dx,
                            dy,
                            crate::graphics::LEFT | crate::graphics::TOP,
                        );
                    }
                }
            })?;
            Ok(None)
        }
        _ => dispatch_layer(vm, method, args),
    }
}

fn dispatch_layer_manager(
    vm: &mut Vm,
    method: &str,
    _desc: &str,
    args: Vec<Value>,
) -> Result<Option<Value>, String> {
    let this = req_ref(args[0], "LayerManager")?;
    match method {
        "<init>" => Ok(None),
        "append" => {
            let layer = req_ref(args[1], "LayerManager.append")?;
            if let Some(o) = vm.heap.get_obj_mut(this) {
                if let NativeData::LayerManager { layers, .. } = &mut o.native {
                    layers.retain(|&l| l != layer);
                    layers.push(layer);
                }
            }
            Ok(None)
        }
        "insert" => {
            let layer = req_ref(args[1], "LayerManager.insert")?;
            let idx = args[2].as_int()?.max(0) as usize;
            if let Some(o) = vm.heap.get_obj_mut(this) {
                if let NativeData::LayerManager { layers, .. } = &mut o.native {
                    layers.retain(|&l| l != layer);
                    let pos = idx.min(layers.len());
                    layers.insert(pos, layer);
                }
            }
            Ok(None)
        }
        "remove" => {
            let layer = req_ref(args[1], "LayerManager.remove")?;
            if let Some(o) = vm.heap.get_obj_mut(this) {
                if let NativeData::LayerManager { layers, .. } = &mut o.native {
                    layers.retain(|&l| l != layer);
                }
            }
            Ok(None)
        }
        "getLayerAt" => {
            let idx = args[1].as_int()? as usize;
            let r = match vm.heap.get_obj(this).map(|o| &o.native) {
                Some(NativeData::LayerManager { layers, .. }) => layers.get(idx).copied(),
                _ => None,
            };
            Ok(Some(Value::Ref(r)))
        }
        "getSize" => {
            let sz = match vm.heap.get_obj(this).map(|o| &o.native) {
                Some(NativeData::LayerManager { layers, .. }) => layers.len() as i32,
                _ => 0,
            };
            Ok(Some(Value::Int(sz)))
        }
        "setViewWindow" => {
            let (vx, vy, vw, vh) = (
                args[1].as_int()?,
                args[2].as_int()?,
                args[3].as_int()?,
                args[4].as_int()?,
            );
            if let Some(o) = vm.heap.get_obj_mut(this) {
                if let NativeData::LayerManager {
                    view_x,
                    view_y,
                    view_w,
                    view_h,
                    ..
                } = &mut o.native
                {
                    *view_x = vx;
                    *view_y = vy;
                    *view_w = vw;
                    *view_h = vh;
                }
            }
            Ok(None)
        }
        "paint" => {
            let gfx_ref = req_ref(args[1], "LayerManager.paint")?;
            let x = args[2].as_int()?;
            let y = args[3].as_int()?;
            let Some((layers, vx, vy, vw, vh)) =
                vm.heap.get_obj(this).and_then(|o| match &o.native {
                    NativeData::LayerManager {
                        layers,
                        view_x,
                        view_y,
                        view_w,
                        view_h,
                    } => Some((layers.clone(), *view_x, *view_y, *view_w, *view_h)),
                    _ => None,
                })
            else {
                return Ok(None);
            };
            // Save graphics state, clip & translate for view window
            let saved = match vm.heap.get_obj(gfx_ref).map(|o| &o.native) {
                Some(NativeData::Graphics { state, .. }) => state.clone(),
                _ => return Ok(None),
            };
            if let Some(o) = vm.heap.get_obj_mut(gfx_ref) {
                if let NativeData::Graphics { state, .. } = &mut o.native {
                    if vw < i32::MAX / 2 && vh < i32::MAX / 2 {
                        state.clip_rect(x, y, vw, vh);
                    }
                    state.translate_x += x - vx;
                    state.translate_y += y - vy;
                }
            }
            // MIDP LayerManager paints back-to-front (highest index first)
            for layer_ref in layers.into_iter().rev() {
                if let Some(cls) = vm.heap.get_obj(layer_ref).map(|o| o.class_name.clone()) {
                    let _ = vm.invoke_method_sync(
                        &cls,
                        "paint",
                        "(Ljavax/microedition/lcdui/Graphics;)V",
                        vec![Value::Ref(Some(layer_ref)), Value::Ref(Some(gfx_ref))],
                    );
                }
            }
            // Restore graphics state
            if let Some(o) = vm.heap.get_obj_mut(gfx_ref) {
                if let NativeData::Graphics { state, .. } = &mut o.native {
                    *state = saved;
                }
            }
            Ok(None)
        }
        _ => Ok(None),
    }
}

fn dispatch_record_store(
    vm: &mut Vm,
    method: &str,
    desc: &str,
    args: Vec<Value>,
) -> Result<Option<Value>, String> {
    match method {
        "openRecordStore" => {
            let name_ref = req_ref(args[0], "openRecordStore")?;
            let name = vm.heap.get_string(name_ref).unwrap_or_default();
            let create = args[1].as_int()? != 0;
            vm.rms.open_store(&name, create).map_err(|e| {
                format!("EX:javax/microedition/rms/RecordStoreNotFoundException:{e}")
            })?;
            let r = vm.heap.alloc_object(
                "javax/microedition/rms/RecordStore".into(),
                NativeData::RecordStore {
                    name,
                    closed: false,
                },
            );
            Ok(Some(Value::Ref(Some(r))))
        }
        "deleteRecordStore" => {
            let name_ref = req_ref(args[0], "deleteRecordStore")?;
            let name = vm.heap.get_string(name_ref).unwrap_or_default();
            vm.rms.delete_store(&name).map_err(|e| {
                format!("EX:javax/microedition/rms/RecordStoreNotFoundException:{e}")
            })?;
            Ok(None)
        }
        "listRecordStores" => {
            let names = vm.rms.list_stores();
            if names.is_empty() {
                return Ok(Some(Value::Ref(None)));
            }
            let refs: Vec<Option<ObjRef>> =
                names.into_iter().map(|s| Some(vm.heap.alloc_string(&s))).collect();
            let arr = vm
                .heap
                .alloc_array("[Ljava/lang/String;".into(), ArrayData::Ref(refs));
            Ok(Some(Value::Ref(Some(arr))))
        }
        _ => {
            let this = req_ref(args[0], "RecordStore")?;
            let name = match vm.heap.get_obj(this).map(|o| &o.native) {
                Some(NativeData::RecordStore { name, .. }) => name.clone(),
                _ => return Err("EX:javax/microedition/rms/RecordStoreNotOpenException:closed".into()),
            };
            match method {
                "closeRecordStore" => {
                    if let Some(o) = vm.heap.get_obj_mut(this) {
                        if let NativeData::RecordStore { closed, .. } = &mut o.native {
                            *closed = true;
                        }
                    }
                    Ok(None)
                }
                "addRecord" => {
                    let data = extract_byte_slice(vm, args[1], args[2].as_int()?, args[3].as_int()?)?;
                    let id = vm
                        .rms
                        .add_record(&name, data)
                        .map_err(|e| format!("EX:javax/microedition/rms/RecordStoreException:{e}"))?;
                    Ok(Some(Value::Int(id)))
                }
                "setRecord" => {
                    let id = args[1].as_int()?;
                    let data = extract_byte_slice(vm, args[2], args[3].as_int()?, args[4].as_int()?)?;
                    vm.rms
                        .set_record(&name, id, data)
                        .map_err(|e| format!("EX:javax/microedition/rms/InvalidRecordIDException:{e}"))?;
                    Ok(None)
                }
                "getRecord" => {
                    let id = args[1].as_int()?;
                    let data = vm
                        .rms
                        .get_record(&name, id)
                        .map_err(|e| format!("EX:javax/microedition/rms/InvalidRecordIDException:{e}"))?;
                    if desc == "(I)[B" {
                        let signed: Vec<i8> = data.into_iter().map(|b| b as i8).collect();
                        let arr = vm.heap.alloc_array("[B".into(), ArrayData::Byte(signed));
                        Ok(Some(Value::Ref(Some(arr))))
                    } else {
                        let dst = req_ref(args[2], "getRecord dst")?;
                        let off = args[3].as_int()? as usize;
                        let len = data.len() as i32;
                        if let Some(a) = vm.heap.get_array_mut(dst) {
                            if let ArrayData::Byte(v) = &mut a.data {
                                for (i, b) in data.into_iter().enumerate() {
                                    if off + i < v.len() {
                                        v[off + i] = b as i8;
                                    }
                                }
                            }
                        }
                        Ok(Some(Value::Int(len)))
                    }
                }
                "getRecordSize" => {
                    let id = args[1].as_int()?;
                    let data = vm
                        .rms
                        .get_record(&name, id)
                        .map_err(|e| format!("EX:javax/microedition/rms/InvalidRecordIDException:{e}"))?;
                    Ok(Some(Value::Int(data.len() as i32)))
                }
                "deleteRecord" => {
                    let id = args[1].as_int()?;
                    vm.rms
                        .delete_record(&name, id)
                        .map_err(|e| format!("EX:javax/microedition/rms/InvalidRecordIDException:{e}"))?;
                    Ok(None)
                }
                "getNumRecords" => {
                    let n = vm.rms.get_num_records(&name).unwrap_or(0);
                    Ok(Some(Value::Int(n)))
                }
                "getNextRecordID" => {
                    let n = vm.rms.get_next_record_id(&name).unwrap_or(1);
                    Ok(Some(Value::Int(n)))
                }
                "getSize" => Ok(Some(Value::Int(vm.rms.get_size(&name).unwrap_or(0)))),
                "getSizeAvailable" => Ok(Some(Value::Int(1024 * 1024))),
                "getVersion" => Ok(Some(Value::Int(vm.rms.get_version(&name).unwrap_or(0)))),
                "getLastModified" => Ok(Some(Value::Long(vm.rms.get_last_modified(&name).unwrap_or(0)))),
                "getName" => Ok(Some(Value::Ref(Some(vm.heap.alloc_string(&name))))),
                "enumerateRecords" => {
                    let ids = vm.rms.get_record_ids(&name).unwrap_or_default();
                    let en = vm.heap.alloc_object(
                        "javax/microedition/rms/RecordEnumeration".into(),
                        NativeData::RecordEnumeration {
                            store_name: name,
                            ids,
                            pos: 0,
                        },
                    );
                    Ok(Some(Value::Ref(Some(en))))
                }
                _ => Ok(None),
            }
        }
    }
}

fn dispatch_record_enum(
    vm: &mut Vm,
    method: &str,
    _desc: &str,
    args: Vec<Value>,
) -> Result<Option<Value>, String> {
    let this = req_ref(args[0], "RecordEnumeration")?;
    match method {
        "numRecords" => {
            let n = match vm.heap.get_obj(this).map(|o| &o.native) {
                Some(NativeData::RecordEnumeration { ids, .. }) => ids.len() as i32,
                _ => 0,
            };
            Ok(Some(Value::Int(n)))
        }
        "hasNextElement" => {
            let has = match vm.heap.get_obj(this).map(|o| &o.native) {
                Some(NativeData::RecordEnumeration { ids, pos, .. }) => *pos < ids.len(),
                _ => false,
            };
            Ok(Some(Value::Int(if has { 1 } else { 0 })))
        }
        "nextRecordId" => {
            let id = match vm.heap.get_obj_mut(this).map(|o| &mut o.native) {
                Some(NativeData::RecordEnumeration { ids, pos, .. }) if *pos < ids.len() => {
                    let v = ids[*pos];
                    *pos += 1;
                    Some(v)
                }
                _ => None,
            };
            match id {
                Some(v) => Ok(Some(Value::Int(v))),
                None => Err("EX:javax/microedition/rms/InvalidRecordIDException:end".into()),
            }
        }
        "nextRecord" => {
            let rec = match vm.heap.get_obj_mut(this).map(|o| &mut o.native) {
                Some(NativeData::RecordEnumeration {
                    store_name,
                    ids,
                    pos,
                }) if *pos < ids.len() => {
                    let id = ids[*pos];
                    *pos += 1;
                    Some((store_name.clone(), id))
                }
                _ => None,
            };
            match rec {
                Some((sname, id)) => {
                    let data = vm
                        .rms
                        .get_record(&sname, id)
                        .map_err(|e| format!("EX:javax/microedition/rms/InvalidRecordIDException:{e}"))?;
                    let signed: Vec<i8> = data.into_iter().map(|b| b as i8).collect();
                    let arr = vm.heap.alloc_array("[B".into(), ArrayData::Byte(signed));
                    Ok(Some(Value::Ref(Some(arr))))
                }
                None => Err("EX:javax/microedition/rms/InvalidRecordIDException:end".into()),
            }
        }
        "reset" => {
            if let Some(o) = vm.heap.get_obj_mut(this) {
                if let NativeData::RecordEnumeration { pos, .. } = &mut o.native {
                    *pos = 0;
                }
            }
            Ok(None)
        }
        "destroy" => Ok(None),
        _ => Ok(None),
    }
}

fn dispatch_media_manager(
    vm: &mut Vm,
    method: &str,
    desc: &str,
    args: Vec<Value>,
) -> Result<Option<Value>, String> {
    match method {
        "createPlayer" => {
            let (ct, data) = if desc.starts_with("(Ljava/io/InputStream;") {
                let stream_ref = req_ref(args[0], "createPlayer stream")?;
                let ct = args[1]
                    .as_ref()?
                    .and_then(|r| vm.heap.get_string(r))
                    .unwrap_or_else(|| "audio/midi".into());
                let mut bytes = Vec::new();
                loop {
                    let b = stream_read_byte(vm, stream_ref)?;
                    if b < 0 {
                        break;
                    }
                    bytes.push(b as u8);
                }
                (ct, Some(bytes))
            } else if desc.starts_with("(Ljava/lang/String;)") {
                let loc = args[0]
                    .as_ref()?
                    .and_then(|r| vm.heap.get_string(r))
                    .unwrap_or_default();
                let res = vm.jar.get_resource(&loc).map(|b| b.to_vec());
                let ct = if loc.ends_with(".wav") {
                    "audio/x-wav".into()
                } else {
                    "audio/midi".into()
                };
                (ct, res)
            } else {
                ("audio/midi".into(), None)
            };
            let p = vm.heap.alloc_object(
                "javax/microedition/media/Player".into(),
                NativeData::Player {
                    content_type: ct,
                    data,
                    state: 100, // UNREALIZED
                    loop_count: 1,
                    media_time: 0,
                    volume: 100,
                },
            );
            Ok(Some(Value::Ref(Some(p))))
        }
        "playTone" => {
            let note = args[0].as_int()?;
            let dur = args[1].as_int()?;
            let vol = args[2].as_int()?;
            vm.audio.play_tone(note, dur, vol);
            Ok(None)
        }
        "getSupportedContentTypes" => {
            let types = ["audio/midi", "audio/x-wav", "audio/x-tone-seq"];
            let refs: Vec<Option<ObjRef>> =
                types.iter().map(|s| Some(vm.heap.alloc_string(s))).collect();
            let arr = vm
                .heap
                .alloc_array("[Ljava/lang/String;".into(), ArrayData::Ref(refs));
            Ok(Some(Value::Ref(Some(arr))))
        }
        _ => Ok(None),
    }
}

fn dispatch_player(
    vm: &mut Vm,
    method: &str,
    _desc: &str,
    args: Vec<Value>,
) -> Result<Option<Value>, String> {
    let this = req_ref(args[0], "Player")?;
    match method {
        "realize" => {
            if let Some(o) = vm.heap.get_obj_mut(this) {
                if let NativeData::Player { state, .. } = &mut o.native {
                    *state = 200;
                }
            }
            Ok(None)
        }
        "prefetch" => {
            if let Some(o) = vm.heap.get_obj_mut(this) {
                if let NativeData::Player { state, .. } = &mut o.native {
                    *state = 300;
                }
            }
            Ok(None)
        }
        "start" => {
            let play_info = if let Some(o) = vm.heap.get_obj_mut(this) {
                if let NativeData::Player {
                    content_type,
                    data,
                    state,
                    loop_count,
                    volume,
                    ..
                } = &mut o.native
                {
                    *state = 400;
                    data.clone().map(|d| (d, content_type.clone(), *volume, *loop_count))
                } else {
                    None
                }
            } else {
                None
            };
            if let Some((bytes, ct, vol, loops)) = play_info {
                vm.audio.play_encoded(&bytes, &ct, vol, loops);
            }
            Ok(None)
        }
        "stop" | "deallocate" => {
            if let Some(o) = vm.heap.get_obj_mut(this) {
                if let NativeData::Player { state, .. } = &mut o.native {
                    *state = 300;
                }
            }
            vm.audio.stop_all();
            Ok(None)
        }
        "close" => {
            if let Some(o) = vm.heap.get_obj_mut(this) {
                if let NativeData::Player { state, .. } = &mut o.native {
                    *state = 0;
                }
            }
            Ok(None)
        }
        "getState" => {
            let st = match vm.heap.get_obj(this).map(|o| &o.native) {
                Some(NativeData::Player { state, .. }) => *state,
                _ => 0,
            };
            Ok(Some(Value::Int(st)))
        }
        "setLoopCount" => {
            let c = args[1].as_int()?;
            if let Some(o) = vm.heap.get_obj_mut(this) {
                if let NativeData::Player { loop_count, .. } = &mut o.native {
                    *loop_count = c;
                }
            }
            Ok(None)
        }
        "setMediaTime" => {
            let t = args[1].as_long()?;
            if let Some(o) = vm.heap.get_obj_mut(this) {
                if let NativeData::Player { media_time, .. } = &mut o.native {
                    *media_time = t;
                }
            }
            Ok(Some(Value::Long(t)))
        }
        "getMediaTime" => {
            let t = match vm.heap.get_obj(this).map(|o| &o.native) {
                Some(NativeData::Player { media_time, .. }) => *media_time,
                _ => 0,
            };
            Ok(Some(Value::Long(t)))
        }
        "getControl" => Ok(Some(Value::Ref(Some(this)))),
        "setLevel" => {
            let lvl = args[1].as_int()?.clamp(0, 100);
            if let Some(o) = vm.heap.get_obj_mut(this) {
                if let NativeData::Player { volume, .. } = &mut o.native {
                    *volume = lvl;
                }
            }
            Ok(Some(Value::Int(lvl)))
        }
        "getLevel" => {
            let v = match vm.heap.get_obj(this).map(|o| &o.native) {
                Some(NativeData::Player { volume, .. }) => *volume,
                _ => 100,
            };
            Ok(Some(Value::Int(v)))
        }
        "isMuted" => Ok(Some(Value::Int(if vm.audio.is_muted() { 1 } else { 0 }))),
        _ => Ok(None),
    }
}

fn extract_byte_slice(vm: &Vm, arr_val: Value, off: i32, len: i32) -> Result<Vec<u8>, String> {
    let Some(arr_ref) = arr_val.as_ref()? else {
        return Ok(Vec::new());
    };
    let o = off.max(0) as usize;
    let l = len.max(0) as usize;
    match vm.heap.get_array(arr_ref).map(|a| &a.data) {
        Some(ArrayData::Byte(v)) => Ok(v[o.min(v.len())..(o + l).min(v.len())]
            .iter()
            .map(|&b| b as u8)
            .collect()),
        _ => Ok(Vec::new()),
    }
}
