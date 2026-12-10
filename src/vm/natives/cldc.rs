use std::time::{Duration, Instant};

use crate::classfile::decode_mutf8;
use crate::vm::heap::{ArrayData, NativeData};
use crate::vm::natives::{java_objects_equal, obj_to_string, value_to_string};
use crate::vm::value::{ObjRef, Value};
use crate::vm::{ThreadStatus, Vm};

fn req_ref(val: Value, ctx: &str) -> Result<ObjRef, String> {
    val.as_ref()?
        .ok_or_else(|| format!("EX:java/lang/NullPointerException:{ctx}"))
}

pub fn dispatch(
    vm: &mut Vm,
    class_name: &str,
    method_name: &str,
    desc: &str,
    args: Vec<Value>,
) -> Result<Option<Value>, String> {
    match class_name {
        "java/lang/Object" => dispatch_object(vm, method_name, desc, args),
        "java/lang/String" => dispatch_string(vm, method_name, desc, args),
        "java/lang/StringBuffer" | "java/lang/StringBuilder" => {
            dispatch_string_buffer(vm, method_name, desc, args)
        }
        "java/lang/System" => dispatch_system(vm, method_name, desc, args),
        "java/lang/Runtime" => dispatch_runtime(vm, method_name, desc, args),
        "java/lang/Math" => dispatch_math(method_name, desc, args),
        "java/lang/Thread" => dispatch_thread(vm, method_name, desc, args),
        "java/lang/Class" => dispatch_class(vm, method_name, desc, args),
        "java/lang/Integer" => dispatch_integer(vm, method_name, desc, args),
        "java/lang/Long" => dispatch_long(vm, method_name, desc, args),
        "java/lang/Short" | "java/lang/Byte" | "java/lang/Float" | "java/lang/Double"
        | "java/lang/Boolean" | "java/lang/Character" => {
            dispatch_wrappers(vm, class_name, method_name, desc, args)
        }
        "java/io/PrintStream" => dispatch_print_stream(vm, method_name, desc, args),
        "java/io/ByteArrayInputStream" => dispatch_bais(vm, method_name, desc, args),
        "java/io/ByteArrayOutputStream" => dispatch_baos(vm, method_name, desc, args),
        "java/io/DataInputStream" => dispatch_dis(vm, method_name, desc, args),
        "java/io/DataOutputStream" => dispatch_dos(vm, method_name, desc, args),
        "java/io/InputStream" | "java/io/OutputStream" | "java/io/Reader"
        | "java/io/InputStreamReader" => dispatch_io_base(vm, class_name, method_name, desc, args),
        "java/util/Vector" | "java/util/Stack" => dispatch_vector(vm, method_name, desc, args),
        "java/util/Hashtable" => dispatch_hashtable(vm, method_name, desc, args),
        "java/util/Enumeration" => dispatch_enumeration(vm, method_name, args),
        "java/util/Random" => dispatch_random(vm, method_name, desc, args),
        "java/util/Date" => dispatch_date(vm, method_name, desc, args),
        "java/util/Calendar" => dispatch_calendar(vm, method_name, desc, args),
        "java/util/TimeZone" => dispatch_timezone(vm, method_name, args),
        "java/util/Timer" => dispatch_timer(vm, method_name, desc, args),
        "java/util/TimerTask" => dispatch_timer_task(vm, method_name, args),
        cls if cls.ends_with("Exception")
            || cls.ends_with("Error")
            || cls == "java/lang/Throwable" =>
        {
            dispatch_throwable(vm, method_name, desc, args)
        }
        _ => {
            if method_name == "<init>" {
                Ok(None)
            } else {
                Ok(None)
            }
        }
    }
}

fn dispatch_object(
    vm: &mut Vm,
    method: &str,
    desc: &str,
    args: Vec<Value>,
) -> Result<Option<Value>, String> {
    match method {
        "<init>" => Ok(None),
        "getClass" => {
            let r = req_ref(args[0], "getClass")?;
            let cls = vm
                .heap
                .get(r)
                .map(|e| e.class_name().to_string())
                .unwrap_or_else(|| "java/lang/Object".into());
            Ok(Some(Value::Ref(Some(vm.get_class_object(&cls)))))
        }
        "hashCode" => {
            let r = req_ref(args[0], "hashCode")?;
            Ok(Some(Value::Int(r as i32)))
        }
        "equals" => {
            let a = args[0].as_ref()?;
            let b = args[1].as_ref()?;
            Ok(Some(Value::Int(if a == b { 1 } else { 0 })))
        }
        "toString" => {
            let r = req_ref(args[0], "toString")?;
            let s = obj_to_string(vm, r);
            Ok(Some(Value::Ref(Some(vm.heap.alloc_string(&s)))))
        }
        "clone" => {
            let r = req_ref(args[0], "clone")?;
            Ok(Some(Value::Ref(vm.heap.clone_entry(r))))
        }
        "wait" => {
            let mon = req_ref(args[0], "wait")?;
            let tid = vm.current_thread;
            let deadline = match desc {
                "(J)V" => {
                    let ms = args[1].as_long()?;
                    if ms > 0 {
                        Some(Instant::now() + Duration::from_millis(ms as u64))
                    } else {
                        None
                    }
                }
                "(JI)V" => {
                    let ms = args[1].as_long()?;
                    if ms > 0 {
                        Some(Instant::now() + Duration::from_millis(ms as u64))
                    } else {
                        None
                    }
                }
                _ => None,
            };
            vm.threads[tid].status = ThreadStatus::Waiting {
                monitor: mon,
                deadline,
            };
            Ok(None)
        }
        "notify" => {
            let mon = req_ref(args[0], "notify")?;
            vm.notify_monitor(mon, false);
            Ok(None)
        }
        "notifyAll" => {
            let mon = req_ref(args[0], "notifyAll")?;
            vm.notify_monitor(mon, true);
            Ok(None)
        }
        _ => Ok(None),
    }
}

fn dispatch_throwable(
    vm: &mut Vm,
    method: &str,
    desc: &str,
    args: Vec<Value>,
) -> Result<Option<Value>, String> {
    match method {
        "<init>" => {
            let this = req_ref(args[0], "Throwable.<init>")?;
            if desc == "(Ljava/lang/String;)V" {
                if let Some(o) = vm.heap.get_obj_mut(this) {
                    o.fields.insert("detailMessage".into(), args[1]);
                }
            }
            Ok(None)
        }
        "getMessage" => {
            let this = req_ref(args[0], "Throwable.getMessage")?;
            let msg = vm
                .heap
                .get_obj(this)
                .and_then(|o| o.fields.get("detailMessage").copied())
                .unwrap_or(Value::Ref(None));
            Ok(Some(msg))
        }
        "toString" => {
            let this = req_ref(args[0], "Throwable.toString")?;
            let cls = vm
                .heap
                .get_obj(this)
                .map(|o| o.class_name.replace('/', "."))
                .unwrap_or_default();
            let msg = vm
                .heap
                .get_obj(this)
                .and_then(|o| o.fields.get("detailMessage").copied())
                .and_then(|v| v.as_ref().ok().flatten())
                .and_then(|r| vm.heap.get_string(r));
            let s = match msg {
                Some(m) => format!("{cls}: {m}"),
                None => cls,
            };
            Ok(Some(Value::Ref(Some(vm.heap.alloc_string(&s)))))
        }
        "printStackTrace" => {
            let this = req_ref(args[0], "Throwable.printStackTrace")?;
            let cls = vm
                .heap
                .get_obj(this)
                .map(|o| o.class_name.replace('/', "."))
                .unwrap_or_default();
            let msg = vm
                .heap
                .get_obj(this)
                .and_then(|o| o.fields.get("detailMessage").copied())
                .and_then(|v| v.as_ref().ok().flatten())
                .and_then(|r| vm.heap.get_string(r))
                .unwrap_or_default();
            eprintln!("[J2ME Exception] {cls}: {msg}");
            Ok(None)
        }
        _ => Ok(None),
    }
}

fn dispatch_string(
    vm: &mut Vm,
    method: &str,
    desc: &str,
    args: Vec<Value>,
) -> Result<Option<Value>, String> {
    match method {
        "<init>" => {
            let this = req_ref(args[0], "String.<init>")?;
            let units: Vec<u16> = match desc {
                "()V" => Vec::new(),
                "(Ljava/lang/String;)V" | "(Ljava/lang/StringBuffer;)V" => {
                    let src = req_ref(args[1], "String(String)")?;
                    vm.heap.get_string_utf16(src).unwrap_or(&[]).to_vec()
                }
                "([C)V" => {
                    let arr = req_ref(args[1], "String(char[])")?;
                    match vm.heap.get_array(arr).map(|a| &a.data) {
                        Some(ArrayData::Char(v)) => v.clone(),
                        _ => Vec::new(),
                    }
                }
                "([CII)V" => {
                    let arr = req_ref(args[1], "String(char[],int,int)")?;
                    let off = args[2].as_int()? as usize;
                    let len = args[3].as_int()? as usize;
                    match vm.heap.get_array(arr).map(|a| &a.data) {
                        Some(ArrayData::Char(v)) => {
                            let end = (off + len).min(v.len());
                            v[off.min(v.len())..end].to_vec()
                        }
                        _ => Vec::new(),
                    }
                }
                "([B)V" | "([BLjava/lang/String;)V" => {
                    let arr = req_ref(args[1], "String(byte[])")?;
                    let bytes: Vec<u8> = match vm.heap.get_array(arr).map(|a| &a.data) {
                        Some(ArrayData::Byte(v)) => v.iter().map(|&b| b as u8).collect(),
                        _ => Vec::new(),
                    };
                    String::from_utf8_lossy(&bytes).encode_utf16().collect()
                }
                "([BII)V" | "([BIILjava/lang/String;)V" => {
                    let arr = req_ref(args[1], "String(byte[],int,int)")?;
                    let off = args[2].as_int()? as usize;
                    let len = args[3].as_int()? as usize;
                    let bytes: Vec<u8> = match vm.heap.get_array(arr).map(|a| &a.data) {
                        Some(ArrayData::Byte(v)) => {
                            let end = (off + len).min(v.len());
                            v[off.min(v.len())..end].iter().map(|&b| b as u8).collect()
                        }
                        _ => Vec::new(),
                    };
                    String::from_utf8_lossy(&bytes).encode_utf16().collect()
                }
                _ => Vec::new(),
            };
            if let Some(o) = vm.heap.get_obj_mut(this) {
                o.native = NativeData::String(units);
            }
            Ok(None)
        }
        "length" => {
            let this = req_ref(args[0], "String.length")?;
            let len = vm.heap.get_string_utf16(this).map(|u| u.len()).unwrap_or(0);
            Ok(Some(Value::Int(len as i32)))
        }
        "charAt" => {
            let this = req_ref(args[0], "String.charAt")?;
            let idx = args[1].as_int()?;
            let u = vm.heap.get_string_utf16(this).unwrap_or(&[]);
            if idx < 0 || (idx as usize) >= u.len() {
                return Err(format!("EX:java/lang/StringIndexOutOfBoundsException:{idx}"));
            }
            Ok(Some(Value::Int(u[idx as usize] as i32)))
        }
        "getChars" => {
            let this = req_ref(args[0], "String.getChars")?;
            let src_begin = args[1].as_int()? as usize;
            let src_end = args[2].as_int()? as usize;
            let dst = req_ref(args[3], "String.getChars dst")?;
            let dst_begin = args[4].as_int()? as usize;
            let slice = vm
                .heap
                .get_string_utf16(this)
                .map(|u| u[src_begin.min(u.len())..src_end.min(u.len())].to_vec())
                .unwrap_or_default();
            if let Some(a) = vm.heap.get_array_mut(dst) {
                if let ArrayData::Char(v) = &mut a.data {
                    for (i, ch) in slice.into_iter().enumerate() {
                        if dst_begin + i < v.len() {
                            v[dst_begin + i] = ch;
                        }
                    }
                }
            }
            Ok(None)
        }
        "getBytes" => {
            let this = req_ref(args[0], "String.getBytes")?;
            let s = vm.heap.get_string(this).unwrap_or_default();
            let bytes: Vec<i8> = s.as_bytes().iter().map(|&b| b as i8).collect();
            let arr = vm.heap.alloc_array("[B".into(), ArrayData::Byte(bytes));
            Ok(Some(Value::Ref(Some(arr))))
        }
        "toCharArray" => {
            let this = req_ref(args[0], "String.toCharArray")?;
            let u = vm.heap.get_string_utf16(this).unwrap_or(&[]).to_vec();
            let arr = vm.heap.alloc_array("[C".into(), ArrayData::Char(u));
            Ok(Some(Value::Ref(Some(arr))))
        }
        "equals" => {
            let this = req_ref(args[0], "String.equals")?;
            let res = match args[1].as_ref()? {
                Some(other) => {
                    vm.heap.get_string_utf16(this) == vm.heap.get_string_utf16(other)
                        && vm.heap.get_string_utf16(other).is_some()
                }
                None => false,
            };
            Ok(Some(Value::Int(if res { 1 } else { 0 })))
        }
        "equalsIgnoreCase" => {
            let this = req_ref(args[0], "String.equalsIgnoreCase")?;
            let res = match args[1].as_ref()? {
                Some(other) => {
                    let a = vm.heap.get_string(this).unwrap_or_default();
                    let b = vm.heap.get_string(other).unwrap_or_default();
                    a.eq_ignore_ascii_case(&b)
                }
                None => false,
            };
            Ok(Some(Value::Int(if res { 1 } else { 0 })))
        }
        "compareTo" => {
            let this = req_ref(args[0], "String.compareTo")?;
            let other = req_ref(args[1], "String.compareTo other")?;
            let a = vm.heap.get_string_utf16(this).unwrap_or(&[]);
            let b = vm.heap.get_string_utf16(other).unwrap_or(&[]);
            let mut diff = (a.len() as i32) - (b.len() as i32);
            for (&ca, &cb) in a.iter().zip(b.iter()) {
                if ca != cb {
                    diff = (ca as i32) - (cb as i32);
                    break;
                }
            }
            Ok(Some(Value::Int(diff)))
        }
        "startsWith" => {
            let this = req_ref(args[0], "String.startsWith")?;
            let prefix = req_ref(args[1], "String.startsWith prefix")?;
            let off = if args.len() >= 3 {
                args[2].as_int()? as usize
            } else {
                0
            };
            let a = vm.heap.get_string_utf16(this).unwrap_or(&[]);
            let p = vm.heap.get_string_utf16(prefix).unwrap_or(&[]);
            let ok = off <= a.len() && a[off..].starts_with(p);
            Ok(Some(Value::Int(if ok { 1 } else { 0 })))
        }
        "endsWith" => {
            let this = req_ref(args[0], "String.endsWith")?;
            let suffix = req_ref(args[1], "String.endsWith suffix")?;
            let a = vm.heap.get_string_utf16(this).unwrap_or(&[]);
            let s = vm.heap.get_string_utf16(suffix).unwrap_or(&[]);
            Ok(Some(Value::Int(if a.ends_with(s) { 1 } else { 0 })))
        }
        "hashCode" => {
            let this = req_ref(args[0], "String.hashCode")?;
            let u = vm.heap.get_string_utf16(this).unwrap_or(&[]);
            let mut h: i32 = 0;
            for &c in u {
                h = h.wrapping_mul(31).wrapping_add(c as i32);
            }
            Ok(Some(Value::Int(h)))
        }
        "indexOf" => {
            let this = req_ref(args[0], "String.indexOf")?;
            let hay = vm.heap.get_string_utf16(this).unwrap_or(&[]);
            let res: i32 = match desc {
                "(I)I" | "(II)I" => {
                    let ch = args[1].as_int()? as u16;
                    let from = if args.len() >= 3 {
                        args[2].as_int()?.max(0) as usize
                    } else {
                        0
                    };
                    if from >= hay.len() {
                        -1
                    } else {
                        hay[from..]
                            .iter()
                            .position(|&c| c == ch)
                            .map(|p| (from + p) as i32)
                            .unwrap_or(-1)
                    }
                }
                "(Ljava/lang/String;)I" | "(Ljava/lang/String;I)I" => {
                    let needle_ref = req_ref(args[1], "String.indexOf needle")?;
                    let needle = vm.heap.get_string_utf16(needle_ref).unwrap_or(&[]);
                    let from = if args.len() >= 3 {
                        args[2].as_int()?.max(0) as usize
                    } else {
                        0
                    };
                    if needle.is_empty() {
                        from.min(hay.len()) as i32
                    } else if from + needle.len() > hay.len() {
                        -1
                    } else {
                        hay[from..]
                            .windows(needle.len())
                            .position(|w| w == needle)
                            .map(|p| (from + p) as i32)
                            .unwrap_or(-1)
                    }
                }
                _ => -1,
            };
            Ok(Some(Value::Int(res)))
        }
        "lastIndexOf" => {
            let this = req_ref(args[0], "String.lastIndexOf")?;
            let hay = vm.heap.get_string_utf16(this).unwrap_or(&[]);
            let res: i32 = match desc {
                "(I)I" | "(II)I" => {
                    let ch = args[1].as_int()? as u16;
                    let from = if args.len() >= 3 {
                        args[2].as_int()?
                    } else {
                        hay.len() as i32 - 1
                    };
                    if from < 0 || hay.is_empty() {
                        -1
                    } else {
                        let end = (from as usize).min(hay.len() - 1);
                        hay[..=end]
                            .iter()
                            .rposition(|&c| c == ch)
                            .map(|p| p as i32)
                            .unwrap_or(-1)
                    }
                }
                _ => -1,
            };
            Ok(Some(Value::Int(res)))
        }
        "substring" => {
            let this = req_ref(args[0], "String.substring")?;
            let u = vm.heap.get_string_utf16(this).unwrap_or(&[]).to_vec();
            let begin = args[1].as_int()?;
            let end = if args.len() >= 3 {
                args[2].as_int()?
            } else {
                u.len() as i32
            };
            if begin < 0 || end < begin || (end as usize) > u.len() {
                return Err(format!(
                    "EX:java/lang/StringIndexOutOfBoundsException:{begin}..{end}"
                ));
            }
            let r = vm
                .heap
                .alloc_string_utf16(u[begin as usize..end as usize].to_vec());
            Ok(Some(Value::Ref(Some(r))))
        }
        "concat" => {
            let this = req_ref(args[0], "String.concat")?;
            let other = req_ref(args[1], "String.concat other")?;
            let mut u = vm.heap.get_string_utf16(this).unwrap_or(&[]).to_vec();
            if let Some(o) = vm.heap.get_string_utf16(other) {
                u.extend_from_slice(o);
            }
            Ok(Some(Value::Ref(Some(vm.heap.alloc_string_utf16(u)))))
        }
        "replace" => {
            let this = req_ref(args[0], "String.replace")?;
            let old_c = args[1].as_int()? as u16;
            let new_c = args[2].as_int()? as u16;
            let u: Vec<u16> = vm
                .heap
                .get_string_utf16(this)
                .unwrap_or(&[])
                .iter()
                .map(|&c| if c == old_c { new_c } else { c })
                .collect();
            Ok(Some(Value::Ref(Some(vm.heap.alloc_string_utf16(u)))))
        }
        "toLowerCase" => {
            let this = req_ref(args[0], "String.toLowerCase")?;
            let s = vm.heap.get_string(this).unwrap_or_default().to_lowercase();
            Ok(Some(Value::Ref(Some(vm.heap.alloc_string(&s)))))
        }
        "toUpperCase" => {
            let this = req_ref(args[0], "String.toUpperCase")?;
            let s = vm.heap.get_string(this).unwrap_or_default().to_uppercase();
            Ok(Some(Value::Ref(Some(vm.heap.alloc_string(&s)))))
        }
        "trim" => {
            let this = req_ref(args[0], "String.trim")?;
            let u = vm.heap.get_string_utf16(this).unwrap_or(&[]);
            let mut s = 0;
            let mut e = u.len();
            while s < e && u[s] <= 0x20 {
                s += 1;
            }
            while e > s && u[e - 1] <= 0x20 {
                e -= 1;
            }
            let r = vm.heap.alloc_string_utf16(u[s..e].to_vec());
            Ok(Some(Value::Ref(Some(r))))
        }
        "toString" => Ok(Some(args[0])),
        "intern" => {
            let this = req_ref(args[0], "String.intern")?;
            let s = vm.heap.get_string(this).unwrap_or_default();
            Ok(Some(Value::Ref(Some(vm.heap.intern_string(&s)))))
        }
        "valueOf" => {
            let s = match desc {
                "(Z)Ljava/lang/String;" => {
                    if args[0].as_int()? != 0 {
                        "true".to_string()
                    } else {
                        "false".to_string()
                    }
                }
                "(C)Ljava/lang/String;" => {
                    let r = vm
                        .heap
                        .alloc_string_utf16(vec![args[0].as_int()? as u16]);
                    return Ok(Some(Value::Ref(Some(r))));
                }
                "([C)Ljava/lang/String;" => {
                    let arr = req_ref(args[0], "String.valueOf(char[])")?;
                    let u = match vm.heap.get_array(arr).map(|a| &a.data) {
                        Some(ArrayData::Char(v)) => v.clone(),
                        _ => Vec::new(),
                    };
                    return Ok(Some(Value::Ref(Some(vm.heap.alloc_string_utf16(u)))));
                }
                "([CII)Ljava/lang/String;" => {
                    let arr = req_ref(args[0], "String.valueOf(char[],int,int)")?;
                    let off = args[1].as_int()? as usize;
                    let len = args[2].as_int()? as usize;
                    let u = match vm.heap.get_array(arr).map(|a| &a.data) {
                        Some(ArrayData::Char(v)) => {
                            v[off.min(v.len())..(off + len).min(v.len())].to_vec()
                        }
                        _ => Vec::new(),
                    };
                    return Ok(Some(Value::Ref(Some(vm.heap.alloc_string_utf16(u)))));
                }
                _ => value_to_string(vm, args[0]),
            };
            Ok(Some(Value::Ref(Some(vm.heap.alloc_string(&s)))))
        }
        _ => Ok(None),
    }
}

fn dispatch_string_buffer(
    vm: &mut Vm,
    method: &str,
    desc: &str,
    args: Vec<Value>,
) -> Result<Option<Value>, String> {
    let this = req_ref(args[0], "StringBuffer")?;
    match method {
        "<init>" => {
            let init_units = if desc == "(Ljava/lang/String;)V" {
                args[1]
                    .as_ref()?
                    .and_then(|r| vm.heap.get_string_utf16(r).map(|u| u.to_vec()))
                    .unwrap_or_default()
            } else {
                Vec::new()
            };
            if let Some(o) = vm.heap.get_obj_mut(this) {
                o.native = NativeData::StringBuffer(init_units);
            }
            Ok(None)
        }
        "length" => {
            let len = vm.heap.get_string_utf16(this).map(|u| u.len()).unwrap_or(0);
            Ok(Some(Value::Int(len as i32)))
        }
        "capacity" => {
            let len = vm.heap.get_string_utf16(this).map(|u| u.len()).unwrap_or(0);
            Ok(Some(Value::Int((len + 16) as i32)))
        }
        "ensureCapacity" => Ok(None),
        "setLength" => {
            let new_len = args[1].as_int()?.max(0) as usize;
            if let Some(o) = vm.heap.get_obj_mut(this) {
                if let NativeData::StringBuffer(buf) = &mut o.native {
                    buf.resize(new_len, 0);
                }
            }
            Ok(None)
        }
        "charAt" => {
            let idx = args[1].as_int()? as usize;
            let ch = vm
                .heap
                .get_string_utf16(this)
                .and_then(|u| u.get(idx).copied())
                .ok_or_else(|| format!("EX:java/lang/StringIndexOutOfBoundsException:{idx}"))?;
            Ok(Some(Value::Int(ch as i32)))
        }
        "setCharAt" => {
            let idx = args[1].as_int()? as usize;
            let ch = args[2].as_int()? as u16;
            if let Some(o) = vm.heap.get_obj_mut(this) {
                if let NativeData::StringBuffer(buf) = &mut o.native {
                    if idx < buf.len() {
                        buf[idx] = ch;
                    }
                }
            }
            Ok(None)
        }
        "append" => {
            let add_units: Vec<u16> = if desc.starts_with("(C)") {
                vec![args[1].as_int()? as u16]
            } else if desc.starts_with("(Z)") {
                let s = if args[1].as_int()? != 0 { "true" } else { "false" };
                s.encode_utf16().collect()
            } else if desc.starts_with("([C)") {
                let arr = req_ref(args[1], "append(char[])")?;
                match vm.heap.get_array(arr).map(|a| &a.data) {
                    Some(ArrayData::Char(v)) => v.clone(),
                    _ => Vec::new(),
                }
            } else if desc.starts_with("([CII)") {
                let arr = req_ref(args[1], "append(char[],int,int)")?;
                let off = args[2].as_int()? as usize;
                let len = args[3].as_int()? as usize;
                match vm.heap.get_array(arr).map(|a| &a.data) {
                    Some(ArrayData::Char(v)) => {
                        v[off.min(v.len())..(off + len).min(v.len())].to_vec()
                    }
                    _ => Vec::new(),
                }
            } else {
                value_to_string(vm, args[1]).encode_utf16().collect()
            };
            if let Some(o) = vm.heap.get_obj_mut(this) {
                if let NativeData::StringBuffer(buf) = &mut o.native {
                    buf.extend_from_slice(&add_units);
                }
            }
            Ok(Some(Value::Ref(Some(this))))
        }
        "insert" => {
            let off = args[1].as_int()?.max(0) as usize;
            let add_units: Vec<u16> = if desc.starts_with("(IC)") {
                vec![args[2].as_int()? as u16]
            } else if desc.starts_with("(IZ)") {
                let s = if args[2].as_int()? != 0 { "true" } else { "false" };
                s.encode_utf16().collect()
            } else {
                value_to_string(vm, args[2]).encode_utf16().collect()
            };
            if let Some(o) = vm.heap.get_obj_mut(this) {
                if let NativeData::StringBuffer(buf) = &mut o.native {
                    let pos = off.min(buf.len());
                    buf.splice(pos..pos, add_units);
                }
            }
            Ok(Some(Value::Ref(Some(this))))
        }
        "delete" => {
            let start = args[1].as_int()?.max(0) as usize;
            let end = args[2].as_int()?.max(0) as usize;
            if let Some(o) = vm.heap.get_obj_mut(this) {
                if let NativeData::StringBuffer(buf) = &mut o.native {
                    let s = start.min(buf.len());
                    let e = end.min(buf.len()).max(s);
                    buf.drain(s..e);
                }
            }
            Ok(Some(Value::Ref(Some(this))))
        }
        "deleteCharAt" => {
            let idx = args[1].as_int()? as usize;
            if let Some(o) = vm.heap.get_obj_mut(this) {
                if let NativeData::StringBuffer(buf) = &mut o.native {
                    if idx < buf.len() {
                        buf.remove(idx);
                    }
                }
            }
            Ok(Some(Value::Ref(Some(this))))
        }
        "reverse" => {
            if let Some(o) = vm.heap.get_obj_mut(this) {
                if let NativeData::StringBuffer(buf) = &mut o.native {
                    buf.reverse();
                }
            }
            Ok(Some(Value::Ref(Some(this))))
        }
        "toString" => {
            let u = vm.heap.get_string_utf16(this).unwrap_or(&[]).to_vec();
            let r = vm.heap.alloc_string_utf16(u);
            Ok(Some(Value::Ref(Some(r))))
        }
        _ => Ok(None),
    }
}

fn dispatch_system(
    vm: &mut Vm,
    method: &str,
    _desc: &str,
    args: Vec<Value>,
) -> Result<Option<Value>, String> {
    match method {
        "currentTimeMillis" => Ok(Some(Value::Long(vm.current_time_millis()))),
        "nanoTime" => Ok(Some(Value::Long(vm.start_time.elapsed().as_nanos() as i64))),
        "identityHashCode" => {
            let r = args[0].as_ref()?.unwrap_or(0) as i32;
            Ok(Some(Value::Int(r)))
        }
        "gc" => {
            vm.collect_garbage();
            Ok(None)
        }
        "exit" => {
            vm.midlet_destroyed = true;
            Ok(None)
        }
        "getProperty" => {
            let key_ref = req_ref(args[0], "System.getProperty")?;
            let key = vm.heap.get_string(key_ref).unwrap_or_default();
            let val = match key.as_str() {
                "microedition.profiles" => Some("MIDP-2.0"),
                "microedition.configuration" => Some("CLDC-1.1"),
                "microedition.platform" => Some("NokiaN95/j2me-rust"),
                "microedition.encoding" => Some("UTF-8"),
                "microedition.locale" => Some("en-US"),
                "microedition.commports" => Some(""),
                "microedition.hostname" => Some("localhost"),
                "fileconn.dir.photos" => Some("file:///photos/"),
                _ => None,
            };
            let res = val.map(|s| vm.heap.alloc_string(s));
            Ok(Some(Value::Ref(res)))
        }
        "arraycopy" => {
            let src_ref = req_ref(args[0], "arraycopy src")?;
            let src_pos = args[1].as_int()?;
            let dst_ref = req_ref(args[2], "arraycopy dst")?;
            let dst_pos = args[3].as_int()?;
            let length = args[4].as_int()?;
            if src_pos < 0 || dst_pos < 0 || length < 0 {
                return Err("EX:java/lang/ArrayIndexOutOfBoundsException:negative arraycopy arg".into());
            }
            let (sp, dp, len) = (src_pos as usize, dst_pos as usize, length as usize);
            let src_clone = vm
                .heap
                .get_array(src_ref)
                .ok_or("EX:java/lang/ArrayStoreException:src not array")?
                .data
                .clone();
            let dst = vm
                .heap
                .get_array_mut(dst_ref)
                .ok_or("EX:java/lang/ArrayStoreException:dst not array")?;
            if sp + len > src_clone.len() || dp + len > dst.data.len() {
                return Err("EX:java/lang/ArrayIndexOutOfBoundsException:arraycopy bounds".into());
            }
            match (&src_clone, &mut dst.data) {
                (ArrayData::Bool(s), ArrayData::Bool(d)) => d[dp..dp + len].copy_from_slice(&s[sp..sp + len]),
                (ArrayData::Byte(s), ArrayData::Byte(d)) => d[dp..dp + len].copy_from_slice(&s[sp..sp + len]),
                (ArrayData::Char(s), ArrayData::Char(d)) => d[dp..dp + len].copy_from_slice(&s[sp..sp + len]),
                (ArrayData::Short(s), ArrayData::Short(d)) => d[dp..dp + len].copy_from_slice(&s[sp..sp + len]),
                (ArrayData::Int(s), ArrayData::Int(d)) => d[dp..dp + len].copy_from_slice(&s[sp..sp + len]),
                (ArrayData::Long(s), ArrayData::Long(d)) => d[dp..dp + len].copy_from_slice(&s[sp..sp + len]),
                (ArrayData::Float(s), ArrayData::Float(d)) => d[dp..dp + len].copy_from_slice(&s[sp..sp + len]),
                (ArrayData::Double(s), ArrayData::Double(d)) => d[dp..dp + len].copy_from_slice(&s[sp..sp + len]),
                (ArrayData::Ref(s), ArrayData::Ref(d)) => d[dp..dp + len].copy_from_slice(&s[sp..sp + len]),
                _ => return Err("EX:java/lang/ArrayStoreException:incompatible array types".into()),
            }
            Ok(None)
        }
        _ => Ok(None),
    }
}

fn dispatch_runtime(
    vm: &mut Vm,
    method: &str,
    _desc: &str,
    _args: Vec<Value>,
) -> Result<Option<Value>, String> {
    match method {
        "getRuntime" => {
            let r = vm
                .heap
                .alloc_object("java/lang/Runtime".into(), NativeData::None);
            Ok(Some(Value::Ref(Some(r))))
        }
        "freeMemory" => Ok(Some(Value::Long(16 * 1024 * 1024))),
        "totalMemory" => Ok(Some(Value::Long(32 * 1024 * 1024))),
        "gc" => {
            vm.collect_garbage();
            Ok(None)
        }
        "exit" => {
            vm.midlet_destroyed = true;
            Ok(None)
        }
        _ => Ok(None),
    }
}

fn dispatch_math(method: &str, desc: &str, args: Vec<Value>) -> Result<Option<Value>, String> {
    match (method, desc) {
        ("abs", "(I)I") => Ok(Some(Value::Int(args[0].as_int()?.wrapping_abs()))),
        ("abs", "(J)J") => Ok(Some(Value::Long(args[0].as_long()?.wrapping_abs()))),
        ("abs", "(F)F") => Ok(Some(Value::Float(args[0].as_float()?.abs()))),
        ("abs", "(D)D") => Ok(Some(Value::Double(args[0].as_double()?.abs()))),
        ("max", "(II)I") => Ok(Some(Value::Int(args[0].as_int()?.max(args[1].as_int()?)))),
        ("max", "(JJ)J") => Ok(Some(Value::Long(args[0].as_long()?.max(args[1].as_long()?)))),
        ("max", "(FF)F") => Ok(Some(Value::Float(args[0].as_float()?.max(args[1].as_float()?)))),
        ("max", "(DD)D") => Ok(Some(Value::Double(args[0].as_double()?.max(args[1].as_double()?)))),
        ("min", "(II)I") => Ok(Some(Value::Int(args[0].as_int()?.min(args[1].as_int()?)))),
        ("min", "(JJ)J") => Ok(Some(Value::Long(args[0].as_long()?.min(args[1].as_long()?)))),
        ("min", "(FF)F") => Ok(Some(Value::Float(args[0].as_float()?.min(args[1].as_float()?)))),
        ("min", "(DD)D") => Ok(Some(Value::Double(args[0].as_double()?.min(args[1].as_double()?)))),
        ("sin", "(D)D") => Ok(Some(Value::Double(args[0].as_double()?.sin()))),
        ("cos", "(D)D") => Ok(Some(Value::Double(args[0].as_double()?.cos()))),
        ("tan", "(D)D") => Ok(Some(Value::Double(args[0].as_double()?.tan()))),
        ("asin", "(D)D") => Ok(Some(Value::Double(args[0].as_double()?.asin()))),
        ("acos", "(D)D") => Ok(Some(Value::Double(args[0].as_double()?.acos()))),
        ("atan", "(D)D") => Ok(Some(Value::Double(args[0].as_double()?.atan()))),
        ("atan2", "(DD)D") => Ok(Some(Value::Double(args[0].as_double()?.atan2(args[1].as_double()?)))),
        ("sqrt", "(D)D") => Ok(Some(Value::Double(args[0].as_double()?.sqrt()))),
        ("ceil", "(D)D") => Ok(Some(Value::Double(args[0].as_double()?.ceil()))),
        ("floor", "(D)D") => Ok(Some(Value::Double(args[0].as_double()?.floor()))),
        ("round", "(F)I") => Ok(Some(Value::Int((args[0].as_float()? + 0.5).floor() as i32))),
        ("round", "(D)J") => Ok(Some(Value::Long((args[0].as_double()? + 0.5).floor() as i64))),
        ("pow", "(DD)D") => Ok(Some(Value::Double(args[0].as_double()?.powf(args[1].as_double()?)))),
        ("exp", "(D)D") => Ok(Some(Value::Double(args[0].as_double()?.exp()))),
        ("log", "(D)D") => Ok(Some(Value::Double(args[0].as_double()?.ln()))),
        ("toDegrees", "(D)D") => Ok(Some(Value::Double(args[0].as_double()?.to_degrees()))),
        ("toRadians", "(D)D") => Ok(Some(Value::Double(args[0].as_double()?.to_radians()))),
        _ => Ok(None),
    }
}

fn dispatch_thread(
    vm: &mut Vm,
    method: &str,
    desc: &str,
    args: Vec<Value>,
) -> Result<Option<Value>, String> {
    match method {
        "<init>" => {
            let this = req_ref(args[0], "Thread.<init>")?;
            let (target, name) = match desc {
                "(Ljava/lang/Runnable;)V" => (args[1].as_ref()?, "Thread".to_string()),
                "(Ljava/lang/String;)V" => (
                    None,
                    args[1]
                        .as_ref()?
                        .and_then(|r| vm.heap.get_string(r))
                        .unwrap_or_else(|| "Thread".into()),
                ),
                "(Ljava/lang/Runnable;Ljava/lang/String;)V" => (
                    args[1].as_ref()?,
                    args[2]
                        .as_ref()?
                        .and_then(|r| vm.heap.get_string(r))
                        .unwrap_or_else(|| "Thread".into()),
                ),
                _ => (None, "Thread".to_string()),
            };
            if let Some(o) = vm.heap.get_obj_mut(this) {
                o.native = NativeData::Thread {
                    thread_id: None,
                    target,
                    name,
                    priority: 5,
                };
            }
            Ok(None)
        }
        "start" => {
            let this = req_ref(args[0], "Thread.start")?;
            vm.spawn_thread(this)?;
            Ok(None)
        }
        "sleep" => {
            let ms = args[0].as_long()?.max(0) as u64;
            let tid = vm.current_thread;
            vm.threads[tid].status =
                ThreadStatus::Sleeping(Instant::now() + Duration::from_millis(ms));
            Ok(None)
        }
        "yield" => {
            let tid = vm.current_thread;
            vm.threads[tid].status = ThreadStatus::Sleeping(Instant::now());
            Ok(None)
        }
        "currentThread" => {
            let obj = vm.threads[vm.current_thread].java_obj;
            Ok(Some(Value::Ref(Some(obj))))
        }
        "isAlive" => {
            let this = req_ref(args[0], "Thread.isAlive")?;
            let alive = match vm.heap.get_obj(this).map(|o| &o.native) {
                Some(NativeData::Thread {
                    thread_id: Some(tid),
                    ..
                }) => vm
                    .threads
                    .get(*tid)
                    .map(|t| t.status != ThreadStatus::Finished)
                    .unwrap_or(false),
                _ => false,
            };
            Ok(Some(Value::Int(if alive { 1 } else { 0 })))
        }
        "getName" => {
            let this = req_ref(args[0], "Thread.getName")?;
            let name = match vm.heap.get_obj(this).map(|o| &o.native) {
                Some(NativeData::Thread { name, .. }) => name.clone(),
                _ => "Thread".into(),
            };
            Ok(Some(Value::Ref(Some(vm.heap.alloc_string(&name)))))
        }
        "getPriority" => {
            let this = req_ref(args[0], "Thread.getPriority")?;
            let p = match vm.heap.get_obj(this).map(|o| &o.native) {
                Some(NativeData::Thread { priority, .. }) => *priority,
                _ => 5,
            };
            Ok(Some(Value::Int(p)))
        }
        "setPriority" => {
            let this = req_ref(args[0], "Thread.setPriority")?;
            let p = args[1].as_int()?;
            if let Some(o) = vm.heap.get_obj_mut(this) {
                if let NativeData::Thread { priority, .. } = &mut o.native {
                    *priority = p;
                }
            }
            Ok(None)
        }
        "activeCount" => {
            let cnt = vm
                .threads
                .iter()
                .filter(|t| t.status != ThreadStatus::Finished)
                .count() as i32;
            Ok(Some(Value::Int(cnt)))
        }
        "run" | "join" | "interrupt" => Ok(None),
        _ => Ok(None),
    }
}

fn dispatch_class(
    vm: &mut Vm,
    method: &str,
    _desc: &str,
    args: Vec<Value>,
) -> Result<Option<Value>, String> {
    match method {
        "forName" => {
            let name_ref = req_ref(args[0], "Class.forName")?;
            let name = vm.heap.get_string(name_ref).unwrap_or_default();
            let internal = name.replace('.', "/");
            if vm.jar.get_class_bytes(&internal).is_none() && !vm.classes.contains_key(&internal) {
                return Err(format!("EX:java/lang/ClassNotFoundException:{name}"));
            }
            vm.ensure_class_initialized(&internal)?;
            let r = vm.get_class_object(&internal);
            Ok(Some(Value::Ref(Some(r))))
        }
        "newInstance" => {
            let this = req_ref(args[0], "Class.newInstance")?;
            let cname = match vm.heap.get_obj(this).map(|o| &o.native) {
                Some(NativeData::ClassObject(c)) => c.clone(),
                _ => return Err("EX:java/lang/InstantiationException:not a class".into()),
            };
            let inst = vm.instantiate_object(&cname)?;
            vm.invoke_method_sync(&cname, "<init>", "()V", vec![Value::Ref(Some(inst))])?;
            Ok(Some(Value::Ref(Some(inst))))
        }
        "getName" => {
            let this = req_ref(args[0], "Class.getName")?;
            let cname = match vm.heap.get_obj(this).map(|o| &o.native) {
                Some(NativeData::ClassObject(c)) => c.replace('/', "."),
                _ => "java.lang.Object".into(),
            };
            Ok(Some(Value::Ref(Some(vm.heap.alloc_string(&cname)))))
        }
        "getResourceAsStream" => {
            let this = req_ref(args[0], "Class.getResourceAsStream")?;
            let path_ref = req_ref(args[1], "getResourceAsStream path")?;
            let raw_path = vm.heap.get_string(path_ref).unwrap_or_default();
            let full_path = if raw_path.starts_with('/') {
                raw_path.trim_start_matches('/').to_string()
            } else {
                // Relative to package of class
                let pkg = match vm.heap.get_obj(this).map(|o| &o.native) {
                    Some(NativeData::ClassObject(c)) => {
                        c.rsplit_once('/').map(|(p, _)| format!("{p}/")).unwrap_or_default()
                    }
                    _ => String::new(),
                };
                format!("{pkg}{raw_path}")
            };
            let res = vm.jar.get_resource(&full_path).or_else(|| vm.jar.get_resource(&raw_path));
            if let Some(bytes) = res {
                let data = bytes.to_vec();
                let stream = vm.heap.alloc_object(
                    "java/io/ByteArrayInputStream".into(),
                    NativeData::ByteArrayInputStream {
                        data,
                        pos: 0,
                        mark: 0,
                    },
                );
                Ok(Some(Value::Ref(Some(stream))))
            } else {
                Ok(Some(Value::Ref(None)))
            }
        }
        "isInstance" => {
            let this = req_ref(args[0], "Class.isInstance")?;
            let target = match vm.heap.get_obj(this).map(|o| &o.native) {
                Some(NativeData::ClassObject(c)) => c.clone(),
                _ => return Ok(Some(Value::Int(0))),
            };
            let ok = match args[1].as_ref()? {
                None => false,
                Some(r) => {
                    let cls = vm.heap.get(r).map(|e| e.class_name().to_string()).unwrap_or_default();
                    vm.is_subclass_of(&cls, &target)
                }
            };
            Ok(Some(Value::Int(if ok { 1 } else { 0 })))
        }
        _ => Ok(None),
    }
}

fn dispatch_integer(
    vm: &mut Vm,
    method: &str,
    desc: &str,
    args: Vec<Value>,
) -> Result<Option<Value>, String> {
    match method {
        "<init>" => {
            let this = req_ref(args[0], "Integer.<init>")?;
            let val = args[1].as_int()?;
            if let Some(o) = vm.heap.get_obj_mut(this) {
                o.fields.insert("value".into(), Value::Int(val));
            }
            Ok(None)
        }
        "intValue" => {
            let this = req_ref(args[0], "Integer.intValue")?;
            let v = vm
                .heap
                .get_obj(this)
                .and_then(|o| o.fields.get("value"))
                .and_then(|v| v.as_int().ok())
                .unwrap_or(0);
            Ok(Some(Value::Int(v)))
        }
        "valueOf" => {
            let v = if desc == "(I)Ljava/lang/Integer;" {
                args[0].as_int()?
            } else {
                let sref = req_ref(args[0], "Integer.valueOf")?;
                let s = vm.heap.get_string(sref).unwrap_or_default();
                let radix = if args.len() >= 2 { args[1].as_int()? as u32 } else { 10 };
                i32::from_str_radix(s.trim(), radix)
                    .map_err(|_| format!("EX:java/lang/NumberFormatException:{s}"))?
            };
            let r = vm.heap.alloc_object("java/lang/Integer".into(), NativeData::None);
            vm.heap.get_obj_mut(r).unwrap().fields.insert("value".into(), Value::Int(v));
            Ok(Some(Value::Ref(Some(r))))
        }
        "parseInt" => {
            let sref = req_ref(args[0], "Integer.parseInt")?;
            let s = vm.heap.get_string(sref).unwrap_or_default();
            let radix = if args.len() >= 2 { args[1].as_int()? as u32 } else { 10 };
            let v = i32::from_str_radix(s.trim(), radix)
                .map_err(|_| format!("EX:java/lang/NumberFormatException:{s}"))?;
            Ok(Some(Value::Int(v)))
        }
        "toString" => {
            let s = if desc == "()Ljava/lang/String;" {
                let this = req_ref(args[0], "Integer.toString")?;
                let v = vm
                    .heap
                    .get_obj(this)
                    .and_then(|o| o.fields.get("value"))
                    .and_then(|v| v.as_int().ok())
                    .unwrap_or(0);
                v.to_string()
            } else if desc == "(II)Ljava/lang/String;" {
                format_radix(args[0].as_int()? as i64, args[1].as_int()? as u32)
            } else {
                args[0].as_int()?.to_string()
            };
            Ok(Some(Value::Ref(Some(vm.heap.alloc_string(&s)))))
        }
        "toHexString" => {
            let s = format!("{:x}", args[0].as_int()? as u32);
            Ok(Some(Value::Ref(Some(vm.heap.alloc_string(&s)))))
        }
        "toBinaryString" => {
            let s = format!("{:b}", args[0].as_int()? as u32);
            Ok(Some(Value::Ref(Some(vm.heap.alloc_string(&s)))))
        }
        "toOctalString" => {
            let s = format!("{:o}", args[0].as_int()? as u32);
            Ok(Some(Value::Ref(Some(vm.heap.alloc_string(&s)))))
        }
        "hashCode" => {
            let this = req_ref(args[0], "Integer.hashCode")?;
            let v = vm
                .heap
                .get_obj(this)
                .and_then(|o| o.fields.get("value"))
                .and_then(|v| v.as_int().ok())
                .unwrap_or(0);
            Ok(Some(Value::Int(v)))
        }
        "equals" => {
            let a = req_ref(args[0], "Integer.equals")?;
            let eq = match args[1].as_ref()? {
                Some(b) => java_objects_equal(vm, a, b),
                None => false,
            };
            Ok(Some(Value::Int(if eq { 1 } else { 0 })))
        }
        _ => Ok(None),
    }
}

fn dispatch_long(
    vm: &mut Vm,
    method: &str,
    desc: &str,
    args: Vec<Value>,
) -> Result<Option<Value>, String> {
    match method {
        "<init>" => {
            let this = req_ref(args[0], "Long.<init>")?;
            let val = args[1].as_long()?;
            if let Some(o) = vm.heap.get_obj_mut(this) {
                o.fields.insert("value".into(), Value::Long(val));
            }
            Ok(None)
        }
        "longValue" => {
            let this = req_ref(args[0], "Long.longValue")?;
            let v = vm
                .heap
                .get_obj(this)
                .and_then(|o| o.fields.get("value"))
                .and_then(|v| v.as_long().ok())
                .unwrap_or(0);
            Ok(Some(Value::Long(v)))
        }
        "parseLong" => {
            let sref = req_ref(args[0], "Long.parseLong")?;
            let s = vm.heap.get_string(sref).unwrap_or_default();
            let radix = if args.len() >= 2 { args[1].as_int()? as u32 } else { 10 };
            let v = i64::from_str_radix(s.trim(), radix)
                .map_err(|_| format!("EX:java/lang/NumberFormatException:{s}"))?;
            Ok(Some(Value::Long(v)))
        }
        "toString" => {
            let s = if desc == "()Ljava/lang/String;" {
                let this = req_ref(args[0], "Long.toString")?;
                let v = vm
                    .heap
                    .get_obj(this)
                    .and_then(|o| o.fields.get("value"))
                    .and_then(|v| v.as_long().ok())
                    .unwrap_or(0);
                v.to_string()
            } else if desc == "(JI)Ljava/lang/String;" {
                format_radix(args[0].as_long()?, args[1].as_int()? as u32)
            } else {
                args[0].as_long()?.to_string()
            };
            Ok(Some(Value::Ref(Some(vm.heap.alloc_string(&s)))))
        }
        _ => Ok(None),
    }
}

fn dispatch_wrappers(
    vm: &mut Vm,
    cls: &str,
    method: &str,
    _desc: &str,
    args: Vec<Value>,
) -> Result<Option<Value>, String> {
    match (cls, method) {
        (_, "<init>") => {
            let this = req_ref(args[0], "Wrapper.<init>")?;
            if args.len() >= 2 {
                if let Some(o) = vm.heap.get_obj_mut(this) {
                    o.fields.insert("value".into(), args[1]);
                }
            }
            Ok(None)
        }
        ("java/lang/Boolean", "booleanValue")
        | ("java/lang/Byte", "byteValue")
        | ("java/lang/Short", "shortValue")
        | ("java/lang/Character", "charValue") => {
            let this = req_ref(args[0], "Wrapper.value")?;
            let v = vm
                .heap
                .get_obj(this)
                .and_then(|o| o.fields.get("value"))
                .and_then(|v| v.as_int().ok())
                .unwrap_or(0);
            Ok(Some(Value::Int(v)))
        }
        ("java/lang/Float", "floatValue") => {
            let this = req_ref(args[0], "Float.floatValue")?;
            let v = vm
                .heap
                .get_obj(this)
                .and_then(|o| o.fields.get("value"))
                .and_then(|v| v.as_float().ok())
                .unwrap_or(0.0);
            Ok(Some(Value::Float(v)))
        }
        ("java/lang/Double", "doubleValue") => {
            let this = req_ref(args[0], "Double.doubleValue")?;
            let v = vm
                .heap
                .get_obj(this)
                .and_then(|o| o.fields.get("value"))
                .and_then(|v| v.as_double().ok())
                .unwrap_or(0.0);
            Ok(Some(Value::Double(v)))
        }
        ("java/lang/Float", "floatToIntBits") => Ok(Some(Value::Int(args[0].as_float()?.to_bits() as i32))),
        ("java/lang/Float", "intBitsToFloat") => Ok(Some(Value::Float(f32::from_bits(args[0].as_int()? as u32)))),
        ("java/lang/Double", "doubleToLongBits") => Ok(Some(Value::Long(args[0].as_double()?.to_bits() as i64))),
        ("java/lang/Double", "longBitsToDouble") => Ok(Some(Value::Double(f64::from_bits(args[0].as_long()? as u64)))),
        ("java/lang/Float", "parseFloat") => {
            let sref = req_ref(args[0], "Float.parseFloat")?;
            let s = vm.heap.get_string(sref).unwrap_or_default();
            let v: f32 = s.trim().parse().map_err(|_| format!("EX:java/lang/NumberFormatException:{s}"))?;
            Ok(Some(Value::Float(v)))
        }
        ("java/lang/Double", "parseDouble") => {
            let sref = req_ref(args[0], "Double.parseDouble")?;
            let s = vm.heap.get_string(sref).unwrap_or_default();
            let v: f64 = s.trim().parse().map_err(|_| format!("EX:java/lang/NumberFormatException:{s}"))?;
            Ok(Some(Value::Double(v)))
        }
        ("java/lang/Character", "isDigit") => {
            let ch = char::from_u32(args[0].as_int()? as u32).unwrap_or('\0');
            Ok(Some(Value::Int(if ch.is_ascii_digit() { 1 } else { 0 })))
        }
        ("java/lang/Character", "isLowerCase") => {
            let ch = char::from_u32(args[0].as_int()? as u32).unwrap_or('\0');
            Ok(Some(Value::Int(if ch.is_lowercase() { 1 } else { 0 })))
        }
        ("java/lang/Character", "isUpperCase") => {
            let ch = char::from_u32(args[0].as_int()? as u32).unwrap_or('\0');
            Ok(Some(Value::Int(if ch.is_uppercase() { 1 } else { 0 })))
        }
        ("java/lang/Character", "toLowerCase") => {
            let ch = char::from_u32(args[0].as_int()? as u32).unwrap_or('\0');
            Ok(Some(Value::Int(ch.to_ascii_lowercase() as i32)))
        }
        ("java/lang/Character", "toUpperCase") => {
            let ch = char::from_u32(args[0].as_int()? as u32).unwrap_or('\0');
            Ok(Some(Value::Int(ch.to_ascii_uppercase() as i32)))
        }
        ("java/lang/Character", "digit") => {
            let ch = char::from_u32(args[0].as_int()? as u32).unwrap_or('\0');
            let radix = args[1].as_int()? as u32;
            Ok(Some(Value::Int(ch.to_digit(radix).map(|d| d as i32).unwrap_or(-1))))
        }
        _ => Ok(None),
    }
}

fn dispatch_print_stream(
    vm: &mut Vm,
    method: &str,
    desc: &str,
    args: Vec<Value>,
) -> Result<Option<Value>, String> {
    let this = req_ref(args[0], "PrintStream")?;
    let is_err = matches!(
        vm.heap.get_obj(this).map(|o| &o.native),
        Some(NativeData::PrintStream { is_err: true })
    );
    match method {
        "println" => {
            let s = if args.len() >= 2 {
                if desc == "(C)V" {
                    char::from_u32(args[1].as_int()? as u32)
                        .map(|c| c.to_string())
                        .unwrap_or_default()
                } else if desc == "(Z)V" {
                    if args[1].as_int()? != 0 { "true".into() } else { "false".into() }
                } else {
                    value_to_string(vm, args[1])
                }
            } else {
                String::new()
            };
            if is_err {
                eprintln!("[J2ME stderr] {s}");
            } else {
                println!("[J2ME stdout] {s}");
                vm.stdout_log.push(s);
            }
            Ok(None)
        }
        "print" => {
            if args.len() >= 2 {
                let s = value_to_string(vm, args[1]);
                if is_err {
                    eprint!("{s}");
                } else {
                    print!("{s}");
                    vm.stdout_log.push(s);
                }
            }
            Ok(None)
        }
        _ => Ok(None),
    }
}

fn dispatch_bais(
    vm: &mut Vm,
    method: &str,
    desc: &str,
    args: Vec<Value>,
) -> Result<Option<Value>, String> {
    let this = req_ref(args[0], "ByteArrayInputStream")?;
    match method {
        "<init>" => {
            let arr_ref = req_ref(args[1], "BAIS buf")?;
            let bytes: Vec<u8> = match vm.heap.get_array(arr_ref).map(|a| &a.data) {
                Some(ArrayData::Byte(v)) => {
                    if desc == "([BII)V" {
                        let off = args[2].as_int()?.max(0) as usize;
                        let len = args[3].as_int()?.max(0) as usize;
                        v[off.min(v.len())..(off + len).min(v.len())]
                            .iter()
                            .map(|&b| b as u8)
                            .collect()
                    } else {
                        v.iter().map(|&b| b as u8).collect()
                    }
                }
                _ => Vec::new(),
            };
            if let Some(o) = vm.heap.get_obj_mut(this) {
                o.native = NativeData::ByteArrayInputStream {
                    data: bytes,
                    pos: 0,
                    mark: 0,
                };
            }
            Ok(None)
        }
        "read" => {
            if desc == "()I" {
                let b = stream_read_byte(vm, this)?;
                Ok(Some(Value::Int(b)))
            } else {
                let dst = req_ref(args[1], "BAIS.read dst")?;
                let (off, len) = if desc == "([BII)I" {
                    (args[2].as_int()? as usize, args[3].as_int()? as usize)
                } else {
                    let l = vm.heap.get_array(dst).map(|a| a.data.len()).unwrap_or(0);
                    (0, l)
                };
                let n = stream_read_bytes(vm, this, dst, off, len)?;
                Ok(Some(Value::Int(n)))
            }
        }
        "available" => {
            let avail = match vm.heap.get_obj(this).map(|o| &o.native) {
                Some(NativeData::ByteArrayInputStream { data, pos, .. }) => {
                    data.len().saturating_sub(*pos) as i32
                }
                _ => 0,
            };
            Ok(Some(Value::Int(avail)))
        }
        "skip" => {
            let n = args[1].as_long()?.max(0) as usize;
            let skipped = match vm.heap.get_obj_mut(this).map(|o| &mut o.native) {
                Some(NativeData::ByteArrayInputStream { data, pos, .. }) => {
                    let s = n.min(data.len().saturating_sub(*pos));
                    *pos += s;
                    s as i64
                }
                _ => 0,
            };
            Ok(Some(Value::Long(skipped)))
        }
        "mark" => {
            if let Some(o) = vm.heap.get_obj_mut(this) {
                if let NativeData::ByteArrayInputStream { pos, mark, .. } = &mut o.native {
                    *mark = *pos;
                }
            }
            Ok(None)
        }
        "reset" => {
            if let Some(o) = vm.heap.get_obj_mut(this) {
                if let NativeData::ByteArrayInputStream { pos, mark, .. } = &mut o.native {
                    *pos = *mark;
                }
            }
            Ok(None)
        }
        "markSupported" => Ok(Some(Value::Int(1))),
        "close" => Ok(None),
        _ => Ok(None),
    }
}

fn dispatch_baos(
    vm: &mut Vm,
    method: &str,
    desc: &str,
    args: Vec<Value>,
) -> Result<Option<Value>, String> {
    let this = req_ref(args[0], "ByteArrayOutputStream")?;
    match method {
        "<init>" => {
            if let Some(o) = vm.heap.get_obj_mut(this) {
                o.native = NativeData::ByteArrayOutputStream { data: Vec::new() };
            }
            Ok(None)
        }
        "write" => {
            if desc == "(I)V" {
                let b = args[1].as_int()? as u8;
                stream_write_bytes(vm, this, &[b])?;
            } else {
                let arr = req_ref(args[1], "BAOS.write")?;
                let bytes: Vec<u8> = match vm.heap.get_array(arr).map(|a| &a.data) {
                    Some(ArrayData::Byte(v)) => {
                        if desc == "([BII)V" {
                            let off = args[2].as_int()? as usize;
                            let len = args[3].as_int()? as usize;
                            v[off.min(v.len())..(off + len).min(v.len())]
                                .iter()
                                .map(|&b| b as u8)
                                .collect()
                        } else {
                            v.iter().map(|&b| b as u8).collect()
                        }
                    }
                    _ => Vec::new(),
                };
                stream_write_bytes(vm, this, &bytes)?;
            }
            Ok(None)
        }
        "toByteArray" => {
            let bytes: Vec<i8> = match vm.heap.get_obj(this).map(|o| &o.native) {
                Some(NativeData::ByteArrayOutputStream { data }) => {
                    data.iter().map(|&b| b as i8).collect()
                }
                _ => Vec::new(),
            };
            let arr = vm.heap.alloc_array("[B".into(), ArrayData::Byte(bytes));
            Ok(Some(Value::Ref(Some(arr))))
        }
        "size" => {
            let sz = match vm.heap.get_obj(this).map(|o| &o.native) {
                Some(NativeData::ByteArrayOutputStream { data }) => data.len() as i32,
                _ => 0,
            };
            Ok(Some(Value::Int(sz)))
        }
        "reset" => {
            if let Some(o) = vm.heap.get_obj_mut(this) {
                if let NativeData::ByteArrayOutputStream { data } = &mut o.native {
                    data.clear();
                }
            }
            Ok(None)
        }
        "toString" => {
            let s = match vm.heap.get_obj(this).map(|o| &o.native) {
                Some(NativeData::ByteArrayOutputStream { data }) => {
                    String::from_utf8_lossy(data).to_string()
                }
                _ => String::new(),
            };
            Ok(Some(Value::Ref(Some(vm.heap.alloc_string(&s)))))
        }
        "flush" | "close" => Ok(None),
        _ => Ok(None),
    }
}

pub fn stream_read_byte(vm: &mut Vm, stream_ref: ObjRef) -> Result<i32, String> {
    let inner = match vm.heap.get_obj_mut(stream_ref).map(|o| &mut o.native) {
        Some(NativeData::ByteArrayInputStream { data, pos, .. }) => {
            if *pos >= data.len() {
                return Ok(-1);
            }
            let b = data[*pos];
            *pos += 1;
            return Ok(b as i32);
        }
        Some(NativeData::DataInputStream { inner }) => Some(*inner),
        Some(NativeData::InputStreamReader { inner }) => Some(*inner),
        _ => None,
    };
    if let Some(in_ref) = inner {
        return stream_read_byte(vm, in_ref);
    }
    // Custom Java InputStream subclass
    if let Some(cls) = vm.heap.get_obj(stream_ref).map(|o| o.class_name.clone()) {
        if let Some(v) =
            vm.invoke_method_sync(&cls, "read", "()I", vec![Value::Ref(Some(stream_ref))])?
        {
            return v.as_int();
        }
    }
    Ok(-1)
}

fn stream_read_exact(vm: &mut Vm, stream_ref: ObjRef, n: usize) -> Result<Vec<u8>, String> {
    let mut out = Vec::with_capacity(n);
    for _ in 0..n {
        let b = stream_read_byte(vm, stream_ref)?;
        if b < 0 {
            return Err("EX:java/io/EOFException:Unexpected EOF".into());
        }
        out.push(b as u8);
    }
    Ok(out)
}

fn stream_read_bytes(
    vm: &mut Vm,
    stream_ref: ObjRef,
    dst: ObjRef,
    off: usize,
    len: usize,
) -> Result<i32, String> {
    if len == 0 {
        return Ok(0);
    }
    let mut tmp = Vec::with_capacity(len);
    for _ in 0..len {
        let b = stream_read_byte(vm, stream_ref)?;
        if b < 0 {
            break;
        }
        tmp.push(b as i8);
    }
    if tmp.is_empty() {
        return Ok(-1);
    }
    let count = tmp.len();
    if let Some(a) = vm.heap.get_array_mut(dst) {
        if let ArrayData::Byte(v) = &mut a.data {
            for (i, b) in tmp.into_iter().enumerate() {
                if off + i < v.len() {
                    v[off + i] = b;
                }
            }
        }
    }
    Ok(count as i32)
}

fn stream_write_bytes(vm: &mut Vm, stream_ref: ObjRef, bytes: &[u8]) -> Result<(), String> {
    let inner = match vm.heap.get_obj_mut(stream_ref).map(|o| &mut o.native) {
        Some(NativeData::ByteArrayOutputStream { data }) => {
            data.extend_from_slice(bytes);
            return Ok(());
        }
        Some(NativeData::DataOutputStream { inner }) => Some(*inner),
        _ => None,
    };
    if let Some(in_ref) = inner {
        return stream_write_bytes(vm, in_ref, bytes);
    }
    Ok(())
}

fn dispatch_dis(
    vm: &mut Vm,
    method: &str,
    desc: &str,
    args: Vec<Value>,
) -> Result<Option<Value>, String> {
    let this = req_ref(args[0], "DataInputStream")?;
    match method {
        "<init>" => {
            let inner = req_ref(args[1], "DataInputStream(InputStream)")?;
            if let Some(o) = vm.heap.get_obj_mut(this) {
                o.native = NativeData::DataInputStream { inner };
            }
            Ok(None)
        }
        "read" => {
            if desc == "()I" {
                Ok(Some(Value::Int(stream_read_byte(vm, this)?)))
            } else {
                let dst = req_ref(args[1], "DIS.read dst")?;
                let (off, len) = if desc == "([BII)I" {
                    (args[2].as_int()? as usize, args[3].as_int()? as usize)
                } else {
                    (0, vm.heap.get_array(dst).map(|a| a.data.len()).unwrap_or(0))
                };
                Ok(Some(Value::Int(stream_read_bytes(vm, this, dst, off, len)?)))
            }
        }
        "readFully" => {
            let dst = req_ref(args[1], "DIS.readFully dst")?;
            let (off, len) = if desc == "([BII)V" {
                (args[2].as_int()? as usize, args[3].as_int()? as usize)
            } else {
                (0, vm.heap.get_array(dst).map(|a| a.data.len()).unwrap_or(0))
            };
            let buf = stream_read_exact(vm, this, len)?;
            if let Some(a) = vm.heap.get_array_mut(dst) {
                if let ArrayData::Byte(v) = &mut a.data {
                    for (i, b) in buf.into_iter().enumerate() {
                        if off + i < v.len() {
                            v[off + i] = b as i8;
                        }
                    }
                }
            }
            Ok(None)
        }
        "readBoolean" => {
            let b = stream_read_exact(vm, this, 1)?[0];
            Ok(Some(Value::Int(if b != 0 { 1 } else { 0 })))
        }
        "readByte" => {
            let b = stream_read_exact(vm, this, 1)?[0] as i8;
            Ok(Some(Value::Int(b as i32)))
        }
        "readUnsignedByte" => {
            let b = stream_read_exact(vm, this, 1)?[0];
            Ok(Some(Value::Int(b as i32)))
        }
        "readShort" => {
            let b = stream_read_exact(vm, this, 2)?;
            Ok(Some(Value::Int(i16::from_be_bytes([b[0], b[1]]) as i32)))
        }
        "readUnsignedShort" => {
            let b = stream_read_exact(vm, this, 2)?;
            Ok(Some(Value::Int(u16::from_be_bytes([b[0], b[1]]) as i32)))
        }
        "readChar" => {
            let b = stream_read_exact(vm, this, 2)?;
            Ok(Some(Value::Int(u16::from_be_bytes([b[0], b[1]]) as i32)))
        }
        "readInt" => {
            let b = stream_read_exact(vm, this, 4)?;
            Ok(Some(Value::Int(i32::from_be_bytes([b[0], b[1], b[2], b[3]]))))
        }
        "readLong" => {
            let b = stream_read_exact(vm, this, 8)?;
            Ok(Some(Value::Long(i64::from_be_bytes([
                b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7],
            ]))))
        }
        "readFloat" => {
            let b = stream_read_exact(vm, this, 4)?;
            Ok(Some(Value::Float(f32::from_be_bytes([b[0], b[1], b[2], b[3]]))))
        }
        "readDouble" => {
            let b = stream_read_exact(vm, this, 8)?;
            Ok(Some(Value::Double(f64::from_be_bytes([
                b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7],
            ]))))
        }
        "readUTF" => {
            let lb = stream_read_exact(vm, this, 2)?;
            let utflen = u16::from_be_bytes([lb[0], lb[1]]) as usize;
            let bytes = stream_read_exact(vm, this, utflen)?;
            let s = decode_mutf8(&bytes);
            Ok(Some(Value::Ref(Some(vm.heap.alloc_string(&s)))))
        }
        "skipBytes" => {
            let n = args[1].as_int()?.max(0) as usize;
            let mut skipped = 0;
            for _ in 0..n {
                if stream_read_byte(vm, this)? < 0 {
                    break;
                }
                skipped += 1;
            }
            Ok(Some(Value::Int(skipped)))
        }
        "skip" => {
            let n = args[1].as_long()?.max(0) as usize;
            let mut skipped = 0i64;
            for _ in 0..n {
                if stream_read_byte(vm, this)? < 0 {
                    break;
                }
                skipped += 1;
            }
            Ok(Some(Value::Long(skipped)))
        }
        "mark" => {
            let inner = match vm.heap.get_obj(this).map(|o| &o.native) {
                Some(NativeData::DataInputStream { inner }) => *inner,
                _ => return Ok(None),
            };
            if let Some(o) = vm.heap.get_obj_mut(inner) {
                if let NativeData::ByteArrayInputStream { pos, mark, .. } = &mut o.native {
                    *mark = *pos;
                }
            }
            Ok(None)
        }
        "reset" => {
            let inner = match vm.heap.get_obj(this).map(|o| &o.native) {
                Some(NativeData::DataInputStream { inner }) => *inner,
                _ => return Ok(None),
            };
            if let Some(o) = vm.heap.get_obj_mut(inner) {
                if let NativeData::ByteArrayInputStream { pos, mark, .. } = &mut o.native {
                    *pos = *mark;
                }
            }
            Ok(None)
        }
        "markSupported" => Ok(Some(Value::Int(1))),
        "available" => {
            let inner = match vm.heap.get_obj(this).map(|o| &o.native) {
                Some(NativeData::DataInputStream { inner }) => *inner,
                _ => return Ok(Some(Value::Int(0))),
            };
            let avail = match vm.heap.get_obj(inner).map(|o| &o.native) {
                Some(NativeData::ByteArrayInputStream { data, pos, .. }) => {
                    data.len().saturating_sub(*pos) as i32
                }
                _ => 0,
            };
            Ok(Some(Value::Int(avail)))
        }
        "close" => Ok(None),
        _ => Ok(None),
    }
}

fn dispatch_dos(
    vm: &mut Vm,
    method: &str,
    desc: &str,
    args: Vec<Value>,
) -> Result<Option<Value>, String> {
    let this = req_ref(args[0], "DataOutputStream")?;
    match method {
        "<init>" => {
            let inner = req_ref(args[1], "DataOutputStream(OutputStream)")?;
            if let Some(o) = vm.heap.get_obj_mut(this) {
                o.native = NativeData::DataOutputStream { inner };
            }
            Ok(None)
        }
        "write" => {
            if desc == "(I)V" {
                stream_write_bytes(vm, this, &[args[1].as_int()? as u8])?;
            } else {
                let arr = req_ref(args[1], "DOS.write")?;
                let bytes: Vec<u8> = match vm.heap.get_array(arr).map(|a| &a.data) {
                    Some(ArrayData::Byte(v)) => {
                        if desc == "([BII)V" {
                            let off = args[2].as_int()? as usize;
                            let len = args[3].as_int()? as usize;
                            v[off.min(v.len())..(off + len).min(v.len())]
                                .iter()
                                .map(|&b| b as u8)
                                .collect()
                        } else {
                            v.iter().map(|&b| b as u8).collect()
                        }
                    }
                    _ => Vec::new(),
                };
                stream_write_bytes(vm, this, &bytes)?;
            }
            Ok(None)
        }
        "writeBoolean" => {
            let b = if args[1].as_int()? != 0 { 1 } else { 0 };
            stream_write_bytes(vm, this, &[b])?;
            Ok(None)
        }
        "writeByte" => {
            stream_write_bytes(vm, this, &[args[1].as_int()? as u8])?;
            Ok(None)
        }
        "writeShort" => {
            stream_write_bytes(vm, this, &(args[1].as_int()? as i16).to_be_bytes())?;
            Ok(None)
        }
        "writeChar" => {
            stream_write_bytes(vm, this, &(args[1].as_int()? as u16).to_be_bytes())?;
            Ok(None)
        }
        "writeInt" => {
            stream_write_bytes(vm, this, &args[1].as_int()?.to_be_bytes())?;
            Ok(None)
        }
        "writeLong" => {
            stream_write_bytes(vm, this, &args[1].as_long()?.to_be_bytes())?;
            Ok(None)
        }
        "writeFloat" => {
            stream_write_bytes(vm, this, &args[1].as_float()?.to_be_bytes())?;
            Ok(None)
        }
        "writeDouble" => {
            stream_write_bytes(vm, this, &args[1].as_double()?.to_be_bytes())?;
            Ok(None)
        }
        "writeUTF" => {
            let sref = req_ref(args[1], "DOS.writeUTF")?;
            let s = vm.heap.get_string(sref).unwrap_or_default();
            let b = s.as_bytes();
            let mut out = Vec::with_capacity(2 + b.len());
            out.extend_from_slice(&(b.len() as u16).to_be_bytes());
            out.extend_from_slice(b);
            stream_write_bytes(vm, this, &out)?;
            Ok(None)
        }
        "flush" | "close" => Ok(None),
        _ => Ok(None),
    }
}

fn dispatch_io_base(
    vm: &mut Vm,
    cls: &str,
    method: &str,
    desc: &str,
    args: Vec<Value>,
) -> Result<Option<Value>, String> {
    if cls == "java/io/InputStreamReader" {
        let this = req_ref(args[0], "InputStreamReader")?;
        return match method {
            "<init>" => {
                let inner = req_ref(args[1], "ISR(InputStream)")?;
                if let Some(o) = vm.heap.get_obj_mut(this) {
                    o.native = NativeData::InputStreamReader { inner };
                }
                Ok(None)
            }
            "read" => {
                if desc == "()I" {
                    Ok(Some(Value::Int(stream_read_byte(vm, this)?)))
                } else {
                    let dst = req_ref(args[1], "ISR.read")?;
                    let off = if desc == "([CII)I" { args[2].as_int()? as usize } else { 0 };
                    let len = if desc == "([CII)I" {
                        args[3].as_int()? as usize
                    } else {
                        vm.heap.get_array(dst).map(|a| a.data.len()).unwrap_or(0)
                    };
                    let mut count = 0;
                    for i in 0..len {
                        let b = stream_read_byte(vm, this)?;
                        if b < 0 {
                            break;
                        }
                        if let Some(a) = vm.heap.get_array_mut(dst) {
                            if let ArrayData::Char(v) = &mut a.data {
                                if off + i < v.len() {
                                    v[off + i] = b as u16;
                                }
                            }
                        }
                        count += 1;
                    }
                    Ok(Some(Value::Int(if count == 0 { -1 } else { count })))
                }
            }
            _ => Ok(None),
        };
    }
    Ok(None)
}

fn dispatch_vector(
    vm: &mut Vm,
    method: &str,
    desc: &str,
    args: Vec<Value>,
) -> Result<Option<Value>, String> {
    let this = req_ref(args[0], "Vector")?;
    match method {
        "<init>" => {
            if let Some(o) = vm.heap.get_obj_mut(this) {
                o.native = NativeData::Vector(Vec::new());
            }
            Ok(None)
        }
        "addElement" | "push" => {
            let elem = args[1].as_ref()?;
            if let Some(o) = vm.heap.get_obj_mut(this) {
                if let NativeData::Vector(v) = &mut o.native {
                    v.push(elem);
                }
            }
            if method == "push" {
                Ok(Some(Value::Ref(elem)))
            } else {
                Ok(None)
            }
        }
        "pop" => {
            let res = match vm.heap.get_obj_mut(this).map(|o| &mut o.native) {
                Some(NativeData::Vector(v)) => v.pop(),
                _ => None,
            };
            match res {
                Some(e) => Ok(Some(Value::Ref(e))),
                None => Err("EX:java/util/EmptyStackException:empty stack".into()),
            }
        }
        "peek" | "lastElement" => {
            let res = match vm.heap.get_obj(this).map(|o| &o.native) {
                Some(NativeData::Vector(v)) => v.last().copied(),
                _ => None,
            };
            match res {
                Some(e) => Ok(Some(Value::Ref(e))),
                None => Err("EX:java/util/NoSuchElementException:empty".into()),
            }
        }
        "firstElement" => {
            let res = match vm.heap.get_obj(this).map(|o| &o.native) {
                Some(NativeData::Vector(v)) => v.first().copied(),
                _ => None,
            };
            match res {
                Some(e) => Ok(Some(Value::Ref(e))),
                None => Err("EX:java/util/NoSuchElementException:empty".into()),
            }
        }
        "elementAt" => {
            let idx = args[1].as_int()?;
            let v = match vm.heap.get_obj(this).map(|o| &o.native) {
                Some(NativeData::Vector(v)) => v,
                _ => return Err("EX:java/lang/ArrayIndexOutOfBoundsException:not vector".into()),
            };
            if idx < 0 || (idx as usize) >= v.len() {
                return Err(format!("EX:java/lang/ArrayIndexOutOfBoundsException:{idx}"));
            }
            Ok(Some(Value::Ref(v[idx as usize])))
        }
        "setElementAt" => {
            let elem = args[1].as_ref()?;
            let idx = args[2].as_int()? as usize;
            if let Some(o) = vm.heap.get_obj_mut(this) {
                if let NativeData::Vector(v) = &mut o.native {
                    if idx < v.len() {
                        v[idx] = elem;
                    }
                }
            }
            Ok(None)
        }
        "insertElementAt" => {
            let elem = args[1].as_ref()?;
            let idx = args[2].as_int()? as usize;
            if let Some(o) = vm.heap.get_obj_mut(this) {
                if let NativeData::Vector(v) = &mut o.native {
                    let i = idx.min(v.len());
                    v.insert(i, elem);
                }
            }
            Ok(None)
        }
        "removeElementAt" => {
            let idx = args[1].as_int()? as usize;
            if let Some(o) = vm.heap.get_obj_mut(this) {
                if let NativeData::Vector(v) = &mut o.native {
                    if idx < v.len() {
                        v.remove(idx);
                    }
                }
            }
            Ok(None)
        }
        "removeElement" => {
            let target = args[1].as_ref()?;
            let items = match vm.heap.get_obj(this).map(|o| &o.native) {
                Some(NativeData::Vector(v)) => v.clone(),
                _ => Vec::new(),
            };
            let pos = items.iter().position(|&e| match (e, target) {
                (Some(a), Some(b)) => java_objects_equal(vm, a, b),
                (None, None) => true,
                _ => false,
            });
            if let Some(idx) = pos {
                if let Some(o) = vm.heap.get_obj_mut(this) {
                    if let NativeData::Vector(v) = &mut o.native {
                        v.remove(idx);
                    }
                }
                Ok(Some(Value::Int(1)))
            } else {
                Ok(Some(Value::Int(0)))
            }
        }
        "removeAllElements" => {
            if let Some(o) = vm.heap.get_obj_mut(this) {
                if let NativeData::Vector(v) = &mut o.native {
                    v.clear();
                }
            }
            Ok(None)
        }
        "size" => {
            let sz = match vm.heap.get_obj(this).map(|o| &o.native) {
                Some(NativeData::Vector(v)) => v.len() as i32,
                _ => 0,
            };
            Ok(Some(Value::Int(sz)))
        }
        "isEmpty" | "empty" => {
            let empty = match vm.heap.get_obj(this).map(|o| &o.native) {
                Some(NativeData::Vector(v)) => v.is_empty(),
                _ => true,
            };
            Ok(Some(Value::Int(if empty { 1 } else { 0 })))
        }
        "contains" => {
            let target = args[1].as_ref()?;
            let items = match vm.heap.get_obj(this).map(|o| &o.native) {
                Some(NativeData::Vector(v)) => v.clone(),
                _ => Vec::new(),
            };
            let found = items.iter().any(|&e| match (e, target) {
                (Some(a), Some(b)) => java_objects_equal(vm, a, b),
                (None, None) => true,
                _ => false,
            });
            Ok(Some(Value::Int(if found { 1 } else { 0 })))
        }
        "indexOf" => {
            let target = args[1].as_ref()?;
            let from = if desc == "(Ljava/lang/Object;I)I" {
                args[2].as_int()?.max(0) as usize
            } else {
                0
            };
            let items = match vm.heap.get_obj(this).map(|o| &o.native) {
                Some(NativeData::Vector(v)) => v.clone(),
                _ => Vec::new(),
            };
            let pos = if from >= items.len() {
                -1
            } else {
                items[from..]
                    .iter()
                    .position(|&e| match (e, target) {
                        (Some(a), Some(b)) => java_objects_equal(vm, a, b),
                        (None, None) => true,
                        _ => false,
                    })
                    .map(|p| (from + p) as i32)
                    .unwrap_or(-1)
            };
            Ok(Some(Value::Int(pos)))
        }
        "elements" => {
            let items = match vm.heap.get_obj(this).map(|o| &o.native) {
                Some(NativeData::Vector(v)) => v.clone(),
                _ => Vec::new(),
            };
            let en = vm.heap.alloc_object(
                "java/util/Enumeration".into(),
                NativeData::Enumeration { items, pos: 0 },
            );
            Ok(Some(Value::Ref(Some(en))))
        }
        "copyInto" => {
            let dst = req_ref(args[1], "Vector.copyInto")?;
            let items = match vm.heap.get_obj(this).map(|o| &o.native) {
                Some(NativeData::Vector(v)) => v.clone(),
                _ => Vec::new(),
            };
            if let Some(a) = vm.heap.get_array_mut(dst) {
                if let ArrayData::Ref(r) = &mut a.data {
                    for (i, it) in items.into_iter().enumerate() {
                        if i < r.len() {
                            r[i] = it;
                        }
                    }
                }
            }
            Ok(None)
        }
        "setSize" => {
            let n = args[1].as_int()?.max(0) as usize;
            if let Some(o) = vm.heap.get_obj_mut(this) {
                if let NativeData::Vector(v) = &mut o.native {
                    v.resize(n, None);
                }
            }
            Ok(None)
        }
        "ensureCapacity" | "trimToSize" => Ok(None),
        _ => Ok(None),
    }
}

fn dispatch_hashtable(
    vm: &mut Vm,
    method: &str,
    _desc: &str,
    args: Vec<Value>,
) -> Result<Option<Value>, String> {
    let this = req_ref(args[0], "Hashtable")?;
    match method {
        "<init>" => {
            if let Some(o) = vm.heap.get_obj_mut(this) {
                o.native = NativeData::Hashtable(Vec::new());
            }
            Ok(None)
        }
        "put" => {
            let key = req_ref(args[1], "Hashtable.put key")?;
            let val = req_ref(args[2], "Hashtable.put value")?;
            let entries = match vm.heap.get_obj(this).map(|o| &o.native) {
                Some(NativeData::Hashtable(v)) => v.clone(),
                _ => Vec::new(),
            };
            let existing = entries.iter().position(|(k, _)| java_objects_equal(vm, *k, key));
            let old = if let Some(idx) = existing {
                let prev = entries[idx].1;
                if let Some(o) = vm.heap.get_obj_mut(this) {
                    if let NativeData::Hashtable(v) = &mut o.native {
                        v[idx].1 = val;
                    }
                }
                Some(prev)
            } else {
                if let Some(o) = vm.heap.get_obj_mut(this) {
                    if let NativeData::Hashtable(v) = &mut o.native {
                        v.push((key, val));
                    }
                }
                None
            };
            Ok(Some(Value::Ref(old)))
        }
        "get" => {
            let key = match args[1].as_ref()? {
                Some(k) => k,
                None => return Ok(Some(Value::Ref(None))),
            };
            let entries = match vm.heap.get_obj(this).map(|o| &o.native) {
                Some(NativeData::Hashtable(v)) => v.clone(),
                _ => Vec::new(),
            };
            let found = entries
                .iter()
                .find(|(k, _)| java_objects_equal(vm, *k, key))
                .map(|(_, v)| *v);
            Ok(Some(Value::Ref(found)))
        }
        "remove" => {
            let key = req_ref(args[1], "Hashtable.remove")?;
            let entries = match vm.heap.get_obj(this).map(|o| &o.native) {
                Some(NativeData::Hashtable(v)) => v.clone(),
                _ => Vec::new(),
            };
            let pos = entries.iter().position(|(k, _)| java_objects_equal(vm, *k, key));
            let removed = pos.map(|idx| {
                let prev = entries[idx].1;
                if let Some(o) = vm.heap.get_obj_mut(this) {
                    if let NativeData::Hashtable(v) = &mut o.native {
                        v.remove(idx);
                    }
                }
                prev
            });
            Ok(Some(Value::Ref(removed)))
        }
        "containsKey" => {
            let key = req_ref(args[1], "Hashtable.containsKey")?;
            let entries = match vm.heap.get_obj(this).map(|o| &o.native) {
                Some(NativeData::Hashtable(v)) => v.clone(),
                _ => Vec::new(),
            };
            let found = entries.iter().any(|(k, _)| java_objects_equal(vm, *k, key));
            Ok(Some(Value::Int(if found { 1 } else { 0 })))
        }
        "size" => {
            let sz = match vm.heap.get_obj(this).map(|o| &o.native) {
                Some(NativeData::Hashtable(v)) => v.len() as i32,
                _ => 0,
            };
            Ok(Some(Value::Int(sz)))
        }
        "isEmpty" => {
            let empty = match vm.heap.get_obj(this).map(|o| &o.native) {
                Some(NativeData::Hashtable(v)) => v.is_empty(),
                _ => true,
            };
            Ok(Some(Value::Int(if empty { 1 } else { 0 })))
        }
        "clear" => {
            if let Some(o) = vm.heap.get_obj_mut(this) {
                if let NativeData::Hashtable(v) = &mut o.native {
                    v.clear();
                }
            }
            Ok(None)
        }
        "keys" => {
            let items: Vec<Option<ObjRef>> = match vm.heap.get_obj(this).map(|o| &o.native) {
                Some(NativeData::Hashtable(v)) => v.iter().map(|(k, _)| Some(*k)).collect(),
                _ => Vec::new(),
            };
            let en = vm.heap.alloc_object(
                "java/util/Enumeration".into(),
                NativeData::Enumeration { items, pos: 0 },
            );
            Ok(Some(Value::Ref(Some(en))))
        }
        "elements" => {
            let items: Vec<Option<ObjRef>> = match vm.heap.get_obj(this).map(|o| &o.native) {
                Some(NativeData::Hashtable(v)) => v.iter().map(|(_, v)| Some(*v)).collect(),
                _ => Vec::new(),
            };
            let en = vm.heap.alloc_object(
                "java/util/Enumeration".into(),
                NativeData::Enumeration { items, pos: 0 },
            );
            Ok(Some(Value::Ref(Some(en))))
        }
        _ => Ok(None),
    }
}

fn dispatch_enumeration(
    vm: &mut Vm,
    method: &str,
    args: Vec<Value>,
) -> Result<Option<Value>, String> {
    let this = req_ref(args[0], "Enumeration")?;
    match method {
        "hasMoreElements" => {
            let more = match vm.heap.get_obj(this).map(|o| &o.native) {
                Some(NativeData::Enumeration { items, pos }) => *pos < items.len(),
                _ => false,
            };
            Ok(Some(Value::Int(if more { 1 } else { 0 })))
        }
        "nextElement" => {
            let next = match vm.heap.get_obj_mut(this).map(|o| &mut o.native) {
                Some(NativeData::Enumeration { items, pos }) if *pos < items.len() => {
                    let it = items[*pos];
                    *pos += 1;
                    Some(it)
                }
                _ => None,
            };
            match next {
                Some(it) => Ok(Some(Value::Ref(it))),
                None => Err("EX:java/util/NoSuchElementException:end of enumeration".into()),
            }
        }
        _ => Ok(None),
    }
}

fn lcg_next(seed: &mut u64, bits: u32) -> i32 {
    *seed = (seed.wrapping_mul(0x5DEECE66D).wrapping_add(0xB)) & ((1u64 << 48) - 1);
    (*seed >> (48 - bits)) as i32
}

fn dispatch_random(
    vm: &mut Vm,
    method: &str,
    desc: &str,
    args: Vec<Value>,
) -> Result<Option<Value>, String> {
    let this = req_ref(args[0], "Random")?;
    match method {
        "<init>" => {
            let raw = if desc == "(J)V" {
                args[1].as_long()? as u64
            } else {
                vm.start_time.elapsed().as_nanos() as u64 ^ (vm.current_time_millis() as u64)
            };
            let seed = (raw ^ 0x5DEECE66D) & ((1u64 << 48) - 1);
            if let Some(o) = vm.heap.get_obj_mut(this) {
                o.native = NativeData::Random { seed };
            }
            Ok(None)
        }
        "setSeed" => {
            let raw = args[1].as_long()? as u64;
            let seed = (raw ^ 0x5DEECE66D) & ((1u64 << 48) - 1);
            if let Some(o) = vm.heap.get_obj_mut(this) {
                o.native = NativeData::Random { seed };
            }
            Ok(None)
        }
        "nextInt" => {
            let Some(o) = vm.heap.get_obj_mut(this) else {
                return Ok(Some(Value::Int(0)));
            };
            let NativeData::Random { seed } = &mut o.native else {
                return Ok(Some(Value::Int(0)));
            };
            if desc == "(I)I" {
                let n = args[1].as_int()?;
                if n <= 0 {
                    return Err("EX:java/lang/IllegalArgumentException:n must be positive".into());
                }
                let val = (lcg_next(seed, 31) as u32 % n as u32) as i32;
                Ok(Some(Value::Int(val)))
            } else {
                Ok(Some(Value::Int(lcg_next(seed, 32))))
            }
        }
        "nextLong" => {
            let Some(o) = vm.heap.get_obj_mut(this) else {
                return Ok(Some(Value::Long(0)));
            };
            let NativeData::Random { seed } = &mut o.native else {
                return Ok(Some(Value::Long(0)));
            };
            let hi = lcg_next(seed, 32) as i64;
            let lo = lcg_next(seed, 32) as i64;
            Ok(Some(Value::Long((hi << 32).wrapping_add(lo))))
        }
        "nextFloat" => {
            let Some(o) = vm.heap.get_obj_mut(this) else {
                return Ok(Some(Value::Float(0.0)));
            };
            let NativeData::Random { seed } = &mut o.native else {
                return Ok(Some(Value::Float(0.0)));
            };
            let v = lcg_next(seed, 24) as f32 / ((1u32 << 24) as f32);
            Ok(Some(Value::Float(v)))
        }
        "nextDouble" => {
            let Some(o) = vm.heap.get_obj_mut(this) else {
                return Ok(Some(Value::Double(0.0)));
            };
            let NativeData::Random { seed } = &mut o.native else {
                return Ok(Some(Value::Double(0.0)));
            };
            let hi = (lcg_next(seed, 26) as i64) << 27;
            let lo = lcg_next(seed, 27) as i64;
            Ok(Some(Value::Double((hi + lo) as f64 / ((1u64 << 53) as f64))))
        }
        _ => Ok(None),
    }
}

fn dispatch_date(
    vm: &mut Vm,
    method: &str,
    desc: &str,
    args: Vec<Value>,
) -> Result<Option<Value>, String> {
    let this = req_ref(args[0], "Date")?;
    match method {
        "<init>" => {
            let t = if desc == "(J)V" {
                args[1].as_long()?
            } else {
                vm.current_time_millis()
            };
            if let Some(o) = vm.heap.get_obj_mut(this) {
                o.native = NativeData::Date(t);
            }
            Ok(None)
        }
        "getTime" => {
            let t = match vm.heap.get_obj(this).map(|o| &o.native) {
                Some(NativeData::Date(ms)) => *ms,
                _ => 0,
            };
            Ok(Some(Value::Long(t)))
        }
        "setTime" => {
            let t = args[1].as_long()?;
            if let Some(o) = vm.heap.get_obj_mut(this) {
                o.native = NativeData::Date(t);
            }
            Ok(None)
        }
        _ => Ok(None),
    }
}

fn dispatch_calendar(
    vm: &mut Vm,
    method: &str,
    _desc: &str,
    args: Vec<Value>,
) -> Result<Option<Value>, String> {
    match method {
        "getInstance" => {
            let now = vm.current_time_millis();
            let r = vm
                .heap
                .alloc_object("java/util/Calendar".into(), NativeData::Calendar(now));
            Ok(Some(Value::Ref(Some(r))))
        }
        "setTime" => {
            let this = req_ref(args[0], "Calendar.setTime")?;
            let date_ref = req_ref(args[1], "Calendar.setTime date")?;
            let ms = match vm.heap.get_obj(date_ref).map(|o| &o.native) {
                Some(NativeData::Date(t)) => *t,
                _ => vm.current_time_millis(),
            };
            if let Some(o) = vm.heap.get_obj_mut(this) {
                o.native = NativeData::Calendar(ms);
            }
            Ok(None)
        }
        "getTime" => {
            let this = req_ref(args[0], "Calendar.getTime")?;
            let ms = match vm.heap.get_obj(this).map(|o| &o.native) {
                Some(NativeData::Calendar(t)) => *t,
                _ => vm.current_time_millis(),
            };
            let d = vm
                .heap
                .alloc_object("java/util/Date".into(), NativeData::Date(ms));
            Ok(Some(Value::Ref(Some(d))))
        }
        "get" => {
            let this = req_ref(args[0], "Calendar.get")?;
            let field = args[1].as_int()?;
            let ms = match vm.heap.get_obj(this).map(|o| &o.native) {
                Some(NativeData::Calendar(t)) => *t,
                _ => vm.current_time_millis(),
            };
            let secs = ms / 1000;
            let val = match field {
                1 => 2026,                           // YEAR
                2 => 0,                              // MONTH
                5 => 1,                              // DAY_OF_MONTH
                10 => ((secs / 3600) % 12) as i32,   // HOUR
                11 => ((secs / 3600) % 24) as i32,   // HOUR_OF_DAY
                12 => ((secs / 60) % 60) as i32,     // MINUTE
                13 => (secs % 60) as i32,            // SECOND
                14 => (ms % 1000) as i32,            // MILLISECOND
                _ => 0,
            };
            Ok(Some(Value::Int(val)))
        }
        _ => Ok(None),
    }
}

fn dispatch_timezone(vm: &mut Vm, method: &str, _args: Vec<Value>) -> Result<Option<Value>, String> {
    match method {
        "getDefault" | "getTimeZone" => {
            let r = vm
                .heap
                .alloc_object("java/util/TimeZone".into(), NativeData::None);
            Ok(Some(Value::Ref(Some(r))))
        }
        "getID" => Ok(Some(Value::Ref(Some(vm.heap.alloc_string("UTC"))))),
        "getRawOffset" => Ok(Some(Value::Int(0))),
        _ => Ok(None),
    }
}

fn dispatch_timer(
    vm: &mut Vm,
    method: &str,
    desc: &str,
    args: Vec<Value>,
) -> Result<Option<Value>, String> {
    let this = req_ref(args[0], "Timer")?;
    match method {
        "<init>" => {
            if let Some(o) = vm.heap.get_obj_mut(this) {
                o.native = NativeData::Timer {
                    tasks: Vec::new(),
                    cancelled: false,
                };
            }
            vm.timers.push(this);
            Ok(None)
        }
        "schedule" | "scheduleAtFixedRate" => {
            let task = req_ref(args[1], "Timer.schedule task")?;
            let (delay, period) = match desc {
                "(Ljava/util/TimerTask;J)V" => (args[2].as_long()?.max(0) as u64, None),
                "(Ljava/util/TimerTask;JJ)V" => (
                    args[2].as_long()?.max(0) as u64,
                    Some(args[3].as_long()?.max(1) as u64),
                ),
                _ => (0, None),
            };
            let run_at = Instant::now() + Duration::from_millis(delay);
            if let Some(o) = vm.heap.get_obj_mut(this) {
                if let NativeData::Timer { tasks, .. } = &mut o.native {
                    tasks.push((task, run_at, period));
                }
            }
            Ok(None)
        }
        "cancel" => {
            if let Some(o) = vm.heap.get_obj_mut(this) {
                if let NativeData::Timer { tasks, cancelled } = &mut o.native {
                    *cancelled = true;
                    tasks.clear();
                }
            }
            Ok(None)
        }
        _ => Ok(None),
    }
}

fn dispatch_timer_task(
    _vm: &mut Vm,
    method: &str,
    _args: Vec<Value>,
) -> Result<Option<Value>, String> {
    match method {
        "cancel" => Ok(Some(Value::Int(1))),
        _ => Ok(None),
    }
}

fn format_radix(mut n: i64, radix: u32) -> String {
    let r = radix.clamp(2, 36) as i64;
    if n == 0 {
        return "0".into();
    }
    let neg = n < 0;
    if neg {
        n = n.wrapping_neg();
    }
    const DIGITS: &[u8] = b"0123456789abcdefghijklmnopqrstuvwxyz";
    let mut chars = Vec::new();
    let mut u = n as u64;
    while u > 0 {
        chars.push(DIGITS[(u % r as u64) as usize] as char);
        u /= r as u64;
    }
    if neg {
        chars.push('-');
    }
    chars.into_iter().rev().collect()
}
