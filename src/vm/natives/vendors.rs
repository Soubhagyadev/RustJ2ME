use std::fs;
use std::path::PathBuf;

use crate::audio::Waveform;
use crate::vm::heap::{ArrayData, NativeData};
use crate::vm::value::{ObjRef, Value};
use crate::vm::Vm;

fn req_ref(val: Value, ctx: &str) -> Result<ObjRef, String> {
    val.as_ref()?
        .ok_or_else(|| format!("EX:java/lang/NullPointerException:{ctx}"))
}

/// JSR-75 FileConnection, JSR-82 Bluetooth, JSR-120 WMA, and
/// Siemens / Samsung / Motorola / Vodafone vendor extensions.
pub fn dispatch(
    vm: &mut Vm,
    class_name: &str,
    method: &str,
    desc: &str,
    args: Vec<Value>,
) -> Result<Option<Value>, String> {
    match class_name {
        "javax/microedition/io/Connector" => dispatch_connector(vm, method, desc, args),
        "javax/microedition/io/file/FileSystemRegistry" => {
            dispatch_fs_registry(vm, method, args)
        }
        "javax/microedition/io/file/FileConnection" => {
            dispatch_file_connection(vm, method, desc, args)
        }
        // JSR-82 Bluetooth
        cls if cls.starts_with("javax/bluetooth/") => dispatch_bluetooth(vm, cls, method, args),
        // JSR-120 Wireless Messaging (SMS)
        cls if cls.starts_with("javax/wireless/messaging/") => Ok(None),
        // Samsung vendor API
        "com/samsung/util/AudioClip" => dispatch_samsung_audio(vm, method, desc, args),
        "com/samsung/util/Vibration" | "com/samsung/util/LCDLight" => match method {
            "isSupported" => Ok(Some(Value::Int(1))),
            _ => Ok(None),
        },
        // Siemens vendor API
        "com/siemens/mp/game/Sound" => {
            if method == "playTone" && args.len() >= 2 {
                let freq = args[0].as_int()? as f32;
                let dur = args[1].as_int()?;
                vm.audio.play_freq(freq, dur, 75, Waveform::Square);
            }
            Ok(None)
        }
        "com/siemens/mp/game/Melody" => {
            if method == "play" {
                vm.audio.play_tone(69, 120, 70);
            }
            Ok(None)
        }
        cls if cls.starts_with("com/siemens/mp/") => Ok(None),
        // Motorola / Vodafone / SonyEricsson vendor APIs
        cls if cls.starts_with("com/motorola/")
            || cls.starts_with("com/vodafone/")
            || cls.starts_with("com/sonyericsson/") =>
        {
            Ok(None)
        }
        _ => Ok(None),
    }
}

fn resolve_sandbox_path(vm: &Vm, url: &str) -> PathBuf {
    let stripped = url
        .strip_prefix("file:///")
        .or_else(|| url.strip_prefix("file://"))
        .unwrap_or(url);
    let mut path = vm.fs_root.clone();
    for comp in stripped.split('/') {
        if !comp.is_empty() && comp != "." && comp != ".." {
            path.push(comp);
        }
    }
    path
}

fn dispatch_connector(
    vm: &mut Vm,
    method: &str,
    _desc: &str,
    args: Vec<Value>,
) -> Result<Option<Value>, String> {
    if method == "open" {
        let url_ref = req_ref(args[0], "Connector.open")?;
        let url = vm.heap.get_string(url_ref).unwrap_or_default();
        if url.starts_with("file://") {
            let host_path = resolve_sandbox_path(vm, &url);
            let _ = fs::create_dir_all(&vm.fs_root);
            let r = vm.heap.alloc_object(
                "javax/microedition/io/file/FileConnection".into(),
                NativeData::FileConnection {
                    url,
                    host_path,
                    closed: false,
                },
            );
            return Ok(Some(Value::Ref(Some(r))));
        }
        return Err(format!("EX:java/io/IOException:Unsupported connection URL: {url}"));
    }
    Ok(None)
}

fn dispatch_fs_registry(
    vm: &mut Vm,
    method: &str,
    _args: Vec<Value>,
) -> Result<Option<Value>, String> {
    match method {
        "listRoots" => {
            let root = vm.heap.alloc_string("root1/");
            let en = vm.heap.alloc_object(
                "java/util/Enumeration".into(),
                NativeData::Enumeration {
                    items: vec![Some(root)],
                    pos: 0,
                },
            );
            Ok(Some(Value::Ref(Some(en))))
        }
        "addFileSystemListener" | "removeFileSystemListener" => Ok(Some(Value::Int(1))),
        _ => Ok(None),
    }
}

fn dispatch_file_connection(
    vm: &mut Vm,
    method: &str,
    _desc: &str,
    args: Vec<Value>,
) -> Result<Option<Value>, String> {
    let this = req_ref(args[0], "FileConnection")?;
    let (url, host_path) = match vm.heap.get_obj(this).map(|o| &o.native) {
        Some(NativeData::FileConnection { url, host_path, .. }) => {
            (url.clone(), host_path.clone())
        }
        _ => return Err("EX:java/io/IOException:Not a FileConnection".into()),
    };

    match method {
        "exists" => Ok(Some(Value::Int(if host_path.exists() { 1 } else { 0 }))),
        "isDirectory" => Ok(Some(Value::Int(if host_path.is_dir() { 1 } else { 0 }))),
        "canRead" | "canWrite" => Ok(Some(Value::Int(1))),
        "isHidden" => Ok(Some(Value::Int(0))),
        "fileSize" => {
            let sz = fs::metadata(&host_path).map(|m| m.len() as i64).unwrap_or(-1);
            Ok(Some(Value::Long(sz)))
        }
        "create" => {
            if let Some(p) = host_path.parent() {
                let _ = fs::create_dir_all(p);
            }
            fs::write(&host_path, &[])
                .map_err(|e| format!("EX:java/io/IOException:{e}"))?;
            Ok(None)
        }
        "mkdir" => {
            fs::create_dir_all(&host_path)
                .map_err(|e| format!("EX:java/io/IOException:{e}"))?;
            Ok(None)
        }
        "delete" => {
            if host_path.is_dir() {
                let _ = fs::remove_dir_all(&host_path);
            } else {
                let _ = fs::remove_file(&host_path);
            }
            Ok(None)
        }
        "openInputStream" | "openDataInputStream" => {
            let data = fs::read(&host_path)
                .map_err(|e| format!("EX:java/io/IOException:{e}"))?;
            let bais = vm.heap.alloc_object(
                "java/io/ByteArrayInputStream".into(),
                NativeData::ByteArrayInputStream {
                    data,
                    pos: 0,
                    mark: 0,
                },
            );
            if method == "openDataInputStream" {
                let dis = vm.heap.alloc_object(
                    "java/io/DataInputStream".into(),
                    NativeData::DataInputStream { inner: bais },
                );
                Ok(Some(Value::Ref(Some(dis))))
            } else {
                Ok(Some(Value::Ref(Some(bais))))
            }
        }
        "openOutputStream" | "openDataOutputStream" => {
            let baos = vm.heap.alloc_object(
                "java/io/ByteArrayOutputStream".into(),
                NativeData::ByteArrayOutputStream { data: Vec::new() },
            );
            // Remember the buffer in a field so close() flushes to disk
            if let Some(o) = vm.heap.get_obj_mut(this) {
                o.fields
                    .insert("__out_buf".into(), Value::Ref(Some(baos)));
            }
            if method == "openDataOutputStream" {
                let dos = vm.heap.alloc_object(
                    "java/io/DataOutputStream".into(),
                    NativeData::DataOutputStream { inner: baos },
                );
                Ok(Some(Value::Ref(Some(dos))))
            } else {
                Ok(Some(Value::Ref(Some(baos))))
            }
        }
        "close" => {
            let out_buf = vm
                .heap
                .get_obj(this)
                .and_then(|o| o.fields.get("__out_buf").copied())
                .and_then(|v| v.as_ref().ok().flatten());
            if let Some(buf_ref) = out_buf {
                if let Some(NativeData::ByteArrayOutputStream { data }) =
                    vm.heap.get_obj(buf_ref).map(|o| &o.native)
                {
                    if let Some(p) = host_path.parent() {
                        let _ = fs::create_dir_all(p);
                    }
                    let _ = fs::write(&host_path, data);
                }
            }
            if let Some(o) = vm.heap.get_obj_mut(this) {
                if let NativeData::FileConnection { closed, .. } = &mut o.native {
                    *closed = true;
                }
            }
            Ok(None)
        }
        "list" => {
            let mut items = Vec::new();
            if let Ok(rd) = fs::read_dir(&host_path) {
                for entry in rd.flatten() {
                    let mut name = entry.file_name().to_string_lossy().to_string();
                    if entry.path().is_dir() {
                        name.push('/');
                    }
                    items.push(Some(vm.heap.alloc_string(&name)));
                }
            }
            let en = vm.heap.alloc_object(
                "java/util/Enumeration".into(),
                NativeData::Enumeration { items, pos: 0 },
            );
            Ok(Some(Value::Ref(Some(en))))
        }
        "getURL" => Ok(Some(Value::Ref(Some(vm.heap.alloc_string(&url))))),
        "getName" => {
            let name = host_path
                .file_name()
                .map(|s| s.to_string_lossy().to_string())
                .unwrap_or_default();
            Ok(Some(Value::Ref(Some(vm.heap.alloc_string(&name)))))
        }
        "totalSize" | "availableSize" => Ok(Some(Value::Long(64 * 1024 * 1024))),
        _ => Ok(None),
    }
}

fn dispatch_bluetooth(
    vm: &mut Vm,
    cls: &str,
    method: &str,
    _args: Vec<Value>,
) -> Result<Option<Value>, String> {
    match (cls, method) {
        ("javax/bluetooth/LocalDevice", "getLocalDevice") => {
            let r = vm
                .heap
                .alloc_object("javax/bluetooth/LocalDevice".into(), NativeData::None);
            Ok(Some(Value::Ref(Some(r))))
        }
        ("javax/bluetooth/LocalDevice", "getFriendlyName") => {
            Ok(Some(Value::Ref(Some(vm.heap.alloc_string("j2me-rust")))))
        }
        ("javax/bluetooth/LocalDevice", "getBluetoothAddress") => {
            Ok(Some(Value::Ref(Some(vm.heap.alloc_string("001122334455")))))
        }
        ("javax/bluetooth/LocalDevice", "isPowerOn") => Ok(Some(Value::Int(0))),
        ("javax/bluetooth/LocalDevice", "getProperty") => Ok(Some(Value::Ref(None))),
        _ => Ok(None),
    }
}

fn dispatch_samsung_audio(
    vm: &mut Vm,
    method: &str,
    desc: &str,
    args: Vec<Value>,
) -> Result<Option<Value>, String> {
    let this = req_ref(args[0], "Samsung AudioClip")?;
    match method {
        "<init>" => {
            let mut bytes = Vec::new();
            if desc.contains("[B") {
                let arr = req_ref(args[2], "AudioClip data")?;
                let off = args[3].as_int()?.max(0) as usize;
                let len = args[4].as_int()?.max(0) as usize;
                if let Some(ArrayData::Byte(v)) = vm.heap.get_array(arr).map(|a| &a.data) {
                    bytes = v[off.min(v.len())..(off + len).min(v.len())]
                        .iter()
                        .map(|&b| b as u8)
                        .collect();
                }
            } else if desc.contains("Ljava/lang/String;") {
                let path = args[2]
                    .as_ref()?
                    .and_then(|r| vm.heap.get_string(r))
                    .unwrap_or_default();
                if let Some(b) = vm.jar.get_resource(&path) {
                    bytes = b.to_vec();
                }
            }
            if let Some(o) = vm.heap.get_obj_mut(this) {
                o.native = NativeData::VendorSound {
                    data: bytes,
                    content_type: "audio/midi".into(),
                    tone_freq: None,
                    tone_dur_ms: 0,
                    gain: 200,
                };
            }
            Ok(None)
        }
        "play" => {
            let loops = args.get(1).and_then(|v| v.as_int().ok()).unwrap_or(1);
            let vol = args.get(2).and_then(|v| v.as_int().ok()).unwrap_or(4) * 20;
            if let Some(NativeData::VendorSound { data, content_type, .. }) =
                vm.heap.get_obj(this).map(|o| &o.native).cloned()
            {
                if !data.is_empty() {
                    vm.audio.play_encoded(&data, &content_type, vol, loops);
                }
            }
            Ok(None)
        }
        "stop" => {
            vm.audio.stop_all();
            Ok(None)
        }
        "isSupported" => Ok(Some(Value::Int(1))),
        _ => Ok(None),
    }
}
