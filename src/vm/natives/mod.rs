pub mod cldc;
pub mod m3g;
pub mod midp;
pub mod nokia;
pub mod vendors;

use std::collections::HashMap;

use crate::vm::value::{ObjRef, Value};
use crate::vm::{BuiltinClass, LoadedClass, Vm};

fn reg(vm: &mut Vm, name: &str, sup: Option<&str>, ifaces: &[&str], is_interface: bool) {
    vm.classes.insert(
        name.to_string(),
        LoadedClass::Builtin(BuiltinClass {
            name: name.to_string(),
            super_class: sup.map(|s| s.to_string()),
            interfaces: ifaces.iter().map(|s| s.to_string()).collect(),
            is_interface,
            static_defaults: HashMap::new(),
        }),
    );
}

fn reg_const(vm: &mut Vm, cls: &str, field: &str, desc: &str, val: Value) {
    vm.static_fields
        .insert((cls.to_string(), field.to_string(), desc.to_string()), val);
    if let Some(LoadedClass::Builtin(bc)) = vm.classes.get_mut(cls) {
        bc.static_defaults
            .insert((field.to_string(), desc.to_string()), val);
    }
}

pub fn register_builtins(vm: &mut Vm) {
    // java.lang
    reg(vm, "java/lang/Object", None, &[], false);
    reg(vm, "java/lang/Cloneable", None, &[], true);
    reg(vm, "java/lang/Runnable", None, &[], true);
    reg(vm, "java/lang/Comparable", None, &[], true);
    reg(vm, "java/lang/CharSequence", None, &[], true);
    reg(vm, "java/lang/String", Some("java/lang/Object"), &["java/lang/CharSequence", "java/lang/Comparable"], false);
    reg(vm, "java/lang/StringBuffer", Some("java/lang/Object"), &["java/lang/CharSequence"], false);
    reg(vm, "java/lang/StringBuilder", Some("java/lang/Object"), &["java/lang/CharSequence"], false);
    reg(vm, "java/lang/System", Some("java/lang/Object"), &[], false);
    reg(vm, "java/lang/Math", Some("java/lang/Object"), &[], false);
    reg(vm, "java/lang/Thread", Some("java/lang/Object"), &["java/lang/Runnable"], false);
    reg(vm, "java/lang/Class", Some("java/lang/Object"), &[], false);
    reg(vm, "java/lang/Runtime", Some("java/lang/Object"), &[], false);
    reg(vm, "java/lang/Number", Some("java/lang/Object"), &[], false);
    reg(vm, "java/lang/Integer", Some("java/lang/Number"), &[], false);
    reg(vm, "java/lang/Long", Some("java/lang/Number"), &[], false);
    reg(vm, "java/lang/Short", Some("java/lang/Number"), &[], false);
    reg(vm, "java/lang/Byte", Some("java/lang/Number"), &[], false);
    reg(vm, "java/lang/Float", Some("java/lang/Number"), &[], false);
    reg(vm, "java/lang/Double", Some("java/lang/Number"), &[], false);
    reg(vm, "java/lang/Boolean", Some("java/lang/Object"), &[], false);
    reg(vm, "java/lang/Character", Some("java/lang/Object"), &[], false);

    // Exceptions & Errors
    reg(vm, "java/lang/Throwable", Some("java/lang/Object"), &[], false);
    reg(vm, "java/lang/Error", Some("java/lang/Throwable"), &[], false);
    reg(vm, "java/lang/OutOfMemoryError", Some("java/lang/Error"), &[], false);
    reg(vm, "java/lang/VirtualMachineError", Some("java/lang/Error"), &[], false);
    reg(vm, "java/lang/Exception", Some("java/lang/Throwable"), &[], false);
    reg(vm, "java/lang/RuntimeException", Some("java/lang/Exception"), &[], false);
    reg(vm, "java/lang/NullPointerException", Some("java/lang/RuntimeException"), &[], false);
    reg(vm, "java/lang/ArithmeticException", Some("java/lang/RuntimeException"), &[], false);
    reg(vm, "java/lang/IndexOutOfBoundsException", Some("java/lang/RuntimeException"), &[], false);
    reg(vm, "java/lang/ArrayIndexOutOfBoundsException", Some("java/lang/IndexOutOfBoundsException"), &[], false);
    reg(vm, "java/lang/StringIndexOutOfBoundsException", Some("java/lang/IndexOutOfBoundsException"), &[], false);
    reg(vm, "java/lang/IllegalArgumentException", Some("java/lang/RuntimeException"), &[], false);
    reg(vm, "java/lang/IllegalStateException", Some("java/lang/RuntimeException"), &[], false);
    reg(vm, "java/lang/IllegalMonitorStateException", Some("java/lang/RuntimeException"), &[], false);
    reg(vm, "java/lang/NumberFormatException", Some("java/lang/IllegalArgumentException"), &[], false);
    reg(vm, "java/lang/ClassCastException", Some("java/lang/RuntimeException"), &[], false);
    reg(vm, "java/lang/NegativeArraySizeException", Some("java/lang/RuntimeException"), &[], false);
    reg(vm, "java/lang/SecurityException", Some("java/lang/RuntimeException"), &[], false);
    reg(vm, "java/lang/UnsupportedOperationException", Some("java/lang/RuntimeException"), &[], false);
    reg(vm, "java/lang/InterruptedException", Some("java/lang/Exception"), &[], false);
    reg(vm, "java/lang/ClassNotFoundException", Some("java/lang/Exception"), &[], false);
    reg(vm, "java/lang/InstantiationException", Some("java/lang/Exception"), &[], false);
    reg(vm, "java/lang/IllegalAccessException", Some("java/lang/Exception"), &[], false);

    // java.io
    reg(vm, "java/io/InputStream", Some("java/lang/Object"), &[], false);
    reg(vm, "java/io/OutputStream", Some("java/lang/Object"), &[], false);
    reg(vm, "java/io/ByteArrayInputStream", Some("java/io/InputStream"), &[], false);
    reg(vm, "java/io/ByteArrayOutputStream", Some("java/io/OutputStream"), &[], false);
    reg(vm, "java/io/DataInput", None, &[], true);
    reg(vm, "java/io/DataOutput", None, &[], true);
    reg(vm, "java/io/DataInputStream", Some("java/io/InputStream"), &["java/io/DataInput"], false);
    reg(vm, "java/io/DataOutputStream", Some("java/io/OutputStream"), &["java/io/DataOutput"], false);
    reg(vm, "java/io/Reader", Some("java/lang/Object"), &[], false);
    reg(vm, "java/io/InputStreamReader", Some("java/io/Reader"), &[], false);
    reg(vm, "java/io/PrintStream", Some("java/io/OutputStream"), &[], false);
    reg(vm, "java/io/IOException", Some("java/lang/Exception"), &[], false);
    reg(vm, "java/io/EOFException", Some("java/io/IOException"), &[], false);
    reg(vm, "java/io/UTFDataFormatException", Some("java/io/IOException"), &[], false);
    reg(vm, "java/io/UnsupportedEncodingException", Some("java/io/IOException"), &[], false);

    // java.util
    reg(vm, "java/util/Enumeration", None, &[], true);
    reg(vm, "java/util/Vector", Some("java/lang/Object"), &[], false);
    reg(vm, "java/util/Stack", Some("java/util/Vector"), &[], false);
    reg(vm, "java/util/Hashtable", Some("java/lang/Object"), &[], false);
    reg(vm, "java/util/Random", Some("java/lang/Object"), &[], false);
    reg(vm, "java/util/Date", Some("java/lang/Object"), &[], false);
    reg(vm, "java/util/Calendar", Some("java/lang/Object"), &[], false);
    reg(vm, "java/util/TimeZone", Some("java/lang/Object"), &[], false);
    reg(vm, "java/util/Timer", Some("java/lang/Object"), &[], false);
    reg(vm, "java/util/TimerTask", Some("java/lang/Object"), &["java/lang/Runnable"], false);
    reg(vm, "java/util/NoSuchElementException", Some("java/lang/RuntimeException"), &[], false);
    reg(vm, "java/util/EmptyStackException", Some("java/lang/RuntimeException"), &[], false);

    // javax.microedition.midlet
    reg(vm, "javax/microedition/midlet/MIDlet", Some("java/lang/Object"), &[], false);
    reg(vm, "javax/microedition/midlet/MIDletStateChangeException", Some("java/lang/Exception"), &[], false);

    // javax.microedition.lcdui
    reg(vm, "javax/microedition/lcdui/Display", Some("java/lang/Object"), &[], false);
    reg(vm, "javax/microedition/lcdui/Displayable", Some("java/lang/Object"), &[], false);
    reg(vm, "javax/microedition/lcdui/Canvas", Some("javax/microedition/lcdui/Displayable"), &[], false);
    reg(vm, "javax/microedition/lcdui/Screen", Some("javax/microedition/lcdui/Displayable"), &[], false);
    reg(vm, "javax/microedition/lcdui/Form", Some("javax/microedition/lcdui/Screen"), &[], false);
    reg(vm, "javax/microedition/lcdui/Choice", None, &[], true);
    reg(vm, "javax/microedition/lcdui/List", Some("javax/microedition/lcdui/Screen"), &["javax/microedition/lcdui/Choice"], false);
    reg(vm, "javax/microedition/lcdui/Alert", Some("javax/microedition/lcdui/Screen"), &[], false);
    reg(vm, "javax/microedition/lcdui/AlertType", Some("java/lang/Object"), &[], false);
    reg(vm, "javax/microedition/lcdui/TextBox", Some("javax/microedition/lcdui/Screen"), &[], false);
    reg(vm, "javax/microedition/lcdui/Graphics", Some("java/lang/Object"), &[], false);
    reg(vm, "javax/microedition/lcdui/Image", Some("java/lang/Object"), &[], false);
    reg(vm, "javax/microedition/lcdui/Font", Some("java/lang/Object"), &[], false);
    reg(vm, "javax/microedition/lcdui/Command", Some("java/lang/Object"), &[], false);
    reg(vm, "javax/microedition/lcdui/CommandListener", None, &[], true);
    reg(vm, "javax/microedition/lcdui/ItemStateListener", None, &[], true);
    reg(vm, "javax/microedition/lcdui/ItemCommandListener", None, &[], true);
    reg(vm, "javax/microedition/lcdui/Ticker", Some("java/lang/Object"), &[], false);
    reg(vm, "javax/microedition/lcdui/Item", Some("java/lang/Object"), &[], false);
    reg(vm, "javax/microedition/lcdui/StringItem", Some("javax/microedition/lcdui/Item"), &[], false);
    reg(vm, "javax/microedition/lcdui/ImageItem", Some("javax/microedition/lcdui/Item"), &[], false);
    reg(vm, "javax/microedition/lcdui/TextField", Some("javax/microedition/lcdui/Item"), &[], false);
    reg(vm, "javax/microedition/lcdui/Gauge", Some("javax/microedition/lcdui/Item"), &[], false);
    reg(vm, "javax/microedition/lcdui/ChoiceGroup", Some("javax/microedition/lcdui/Item"), &["javax/microedition/lcdui/Choice"], false);

    // javax.microedition.lcdui.game
    reg(vm, "javax/microedition/lcdui/game/GameCanvas", Some("javax/microedition/lcdui/Canvas"), &[], false);
    reg(vm, "javax/microedition/lcdui/game/Layer", Some("java/lang/Object"), &[], false);
    reg(vm, "javax/microedition/lcdui/game/Sprite", Some("javax/microedition/lcdui/game/Layer"), &[], false);
    reg(vm, "javax/microedition/lcdui/game/TiledLayer", Some("javax/microedition/lcdui/game/Layer"), &[], false);
    reg(vm, "javax/microedition/lcdui/game/LayerManager", Some("java/lang/Object"), &[], false);

    // javax.microedition.rms
    reg(vm, "javax/microedition/rms/RecordStore", Some("java/lang/Object"), &[], false);
    reg(vm, "javax/microedition/rms/RecordEnumeration", None, &[], true);
    reg(vm, "javax/microedition/rms/RecordFilter", None, &[], true);
    reg(vm, "javax/microedition/rms/RecordComparator", None, &[], true);
    reg(vm, "javax/microedition/rms/RecordListener", None, &[], true);
    reg(vm, "javax/microedition/rms/RecordStoreException", Some("java/lang/Exception"), &[], false);
    reg(vm, "javax/microedition/rms/RecordStoreNotFoundException", Some("javax/microedition/rms/RecordStoreException"), &[], false);
    reg(vm, "javax/microedition/rms/RecordStoreFullException", Some("javax/microedition/rms/RecordStoreException"), &[], false);
    reg(vm, "javax/microedition/rms/RecordStoreNotOpenException", Some("javax/microedition/rms/RecordStoreException"), &[], false);
    reg(vm, "javax/microedition/rms/InvalidRecordIDException", Some("javax/microedition/rms/RecordStoreException"), &[], false);

    // javax.microedition.media
    reg(vm, "javax/microedition/media/Manager", Some("java/lang/Object"), &[], false);
    reg(vm, "javax/microedition/media/Player", None, &[], true);
    reg(vm, "javax/microedition/media/PlayerListener", None, &[], true);
    reg(vm, "javax/microedition/media/Control", None, &[], true);
    reg(vm, "javax/microedition/media/Controllable", None, &[], true);
    reg(vm, "javax/microedition/media/control/VolumeControl", None, &["javax/microedition/media/Control"], true);
    reg(vm, "javax/microedition/media/control/ToneControl", None, &["javax/microedition/media/Control"], true);
    reg(vm, "javax/microedition/media/MediaException", Some("java/lang/Exception"), &[], false);

    // javax.microedition.io
    reg(vm, "javax/microedition/io/Connector", Some("java/lang/Object"), &[], false);
    reg(vm, "javax/microedition/io/Connection", None, &[], true);
    reg(vm, "javax/microedition/io/InputConnection", None, &["javax/microedition/io/Connection"], true);
    reg(vm, "javax/microedition/io/OutputConnection", None, &["javax/microedition/io/Connection"], true);
    reg(vm, "javax/microedition/io/StreamConnection", None, &["javax/microedition/io/InputConnection", "javax/microedition/io/OutputConnection"], true);
    reg(vm, "javax/microedition/io/ContentConnection", None, &["javax/microedition/io/StreamConnection"], true);
    reg(vm, "javax/microedition/io/HttpConnection", None, &["javax/microedition/io/ContentConnection"], true);

    // Nokia UI & Sound APIs
    reg(vm, "com/nokia/mid/ui/FullCanvas", Some("javax/microedition/lcdui/Canvas"), &[], false);
    reg(vm, "com/nokia/mid/ui/DirectUtils", Some("java/lang/Object"), &[], false);
    reg(vm, "com/nokia/mid/ui/DirectGraphics", None, &[], true);
    reg(vm, "com/nokia/mid/ui/DeviceControl", Some("java/lang/Object"), &[], false);
    reg(vm, "com/nokia/mid/sound/Sound", Some("java/lang/Object"), &[], false);
    reg(vm, "com/nokia/mid/sound/SoundListener", None, &[], true);

    // JSR-184 Mobile 3D Graphics (M3G)
    reg(vm, "javax/microedition/m3g/Object3D", Some("java/lang/Object"), &[], false);
    reg(vm, "javax/microedition/m3g/Transformable", Some("javax/microedition/m3g/Object3D"), &[], false);
    reg(vm, "javax/microedition/m3g/Node", Some("javax/microedition/m3g/Transformable"), &[], false);
    reg(vm, "javax/microedition/m3g/Group", Some("javax/microedition/m3g/Node"), &[], false);
    reg(vm, "javax/microedition/m3g/World", Some("javax/microedition/m3g/Group"), &[], false);
    reg(vm, "javax/microedition/m3g/Mesh", Some("javax/microedition/m3g/Node"), &[], false);
    reg(vm, "javax/microedition/m3g/SkinnedMesh", Some("javax/microedition/m3g/Mesh"), &[], false);
    reg(vm, "javax/microedition/m3g/Camera", Some("javax/microedition/m3g/Node"), &[], false);
    reg(vm, "javax/microedition/m3g/Light", Some("javax/microedition/m3g/Node"), &[], false);
    reg(vm, "javax/microedition/m3g/Background", Some("javax/microedition/m3g/Object3D"), &[], false);
    reg(vm, "javax/microedition/m3g/Appearance", Some("javax/microedition/m3g/Object3D"), &[], false);
    reg(vm, "javax/microedition/m3g/Material", Some("javax/microedition/m3g/Object3D"), &[], false);
    reg(vm, "javax/microedition/m3g/PolygonMode", Some("javax/microedition/m3g/Object3D"), &[], false);
    reg(vm, "javax/microedition/m3g/Texture2D", Some("javax/microedition/m3g/Transformable"), &[], false);
    reg(vm, "javax/microedition/m3g/Image2D", Some("javax/microedition/m3g/Object3D"), &[], false);
    reg(vm, "javax/microedition/m3g/VertexArray", Some("javax/microedition/m3g/Object3D"), &[], false);
    reg(vm, "javax/microedition/m3g/VertexBuffer", Some("javax/microedition/m3g/Object3D"), &[], false);
    reg(vm, "javax/microedition/m3g/IndexBuffer", Some("javax/microedition/m3g/Object3D"), &[], false);
    reg(vm, "javax/microedition/m3g/TriangleStripArray", Some("javax/microedition/m3g/IndexBuffer"), &[], false);
    reg(vm, "javax/microedition/m3g/Transform", Some("java/lang/Object"), &[], false);
    reg(vm, "javax/microedition/m3g/Graphics3D", Some("java/lang/Object"), &[], false);
    reg(vm, "javax/microedition/m3g/Loader", Some("java/lang/Object"), &[], false);

    // Mascot Capsule Micro3D v3
    reg(vm, "com/mascotcapsule/micro3d/v3/Graphics3D", Some("java/lang/Object"), &[], false);
    reg(vm, "com/mascotcapsule/micro3d/v3/AffineTrans", Some("java/lang/Object"), &[], false);
    reg(vm, "com/mascotcapsule/micro3d/v3/Vector3D", Some("java/lang/Object"), &[], false);
    reg(vm, "com/mascotcapsule/micro3d/v3/FigureLayout", Some("java/lang/Object"), &[], false);
    reg(vm, "com/mascotcapsule/micro3d/v3/Figure", Some("java/lang/Object"), &[], false);
    reg(vm, "com/mascotcapsule/micro3d/v3/ActionTable", Some("java/lang/Object"), &[], false);
    reg(vm, "com/mascotcapsule/micro3d/v3/Texture", Some("java/lang/Object"), &[], false);
    reg(vm, "com/mascotcapsule/micro3d/v3/Light", Some("java/lang/Object"), &[], false);
    reg(vm, "com/mascotcapsule/micro3d/v3/Effect3D", Some("java/lang/Object"), &[], false);
    reg(vm, "com/mascotcapsule/micro3d/v3/Util3D", Some("java/lang/Object"), &[], false);

    // JSR-75 FileConnection, JSR-82 Bluetooth, JSR-120 WMA
    reg(vm, "javax/microedition/io/file/FileSystemRegistry", Some("java/lang/Object"), &[], false);
    reg(vm, "javax/microedition/io/file/FileConnection", None, &["javax/microedition/io/StreamConnection"], true);
    reg(vm, "javax/bluetooth/LocalDevice", Some("java/lang/Object"), &[], false);
    reg(vm, "javax/bluetooth/DiscoveryAgent", Some("java/lang/Object"), &[], false);
    reg(vm, "javax/wireless/messaging/MessageConnection", None, &["javax/microedition/io/Connection"], true);

    // Siemens, Samsung, Motorola, Vodafone, SonyEricsson vendor APIs
    reg(vm, "com/samsung/util/AudioClip", Some("java/lang/Object"), &[], false);
    reg(vm, "com/samsung/util/Vibration", Some("java/lang/Object"), &[], false);
    reg(vm, "com/samsung/util/LCDLight", Some("java/lang/Object"), &[], false);
    reg(vm, "com/siemens/mp/game/Sound", Some("java/lang/Object"), &[], false);
    reg(vm, "com/siemens/mp/game/Melody", Some("java/lang/Object"), &[], false);
    reg(vm, "com/siemens/mp/game/Light", Some("java/lang/Object"), &[], false);
    reg(vm, "com/siemens/mp/game/Vibrator", Some("java/lang/Object"), &[], false);
    reg(vm, "com/siemens/mp/game/ExtendedImage", Some("java/lang/Object"), &[], false);

    // Static object constants
    let select_cmd = vm.heap.alloc_object(
        "javax/microedition/lcdui/Command".into(),
        crate::vm::heap::NativeData::Command {
            label: "Select".into(),
            long_label: None,
            command_type: 1,
            priority: 0,
        },
    );
    reg_const(
        vm,
        "javax/microedition/lcdui/List",
        "SELECT_COMMAND",
        "Ljavax/microedition/lcdui/Command;",
        Value::Ref(Some(select_cmd)),
    );

    for (name, id) in [
        ("INFO", 1),
        ("WARNING", 2),
        ("ERROR", 3),
        ("ALARM", 4),
        ("CONFIRMATION", 5),
    ] {
        let r = vm.heap.alloc_object(
            "javax/microedition/lcdui/AlertType".into(),
            crate::vm::heap::NativeData::None,
        );
        if let Some(o) = vm.heap.get_obj_mut(r) {
            o.fields.insert("type".into(), Value::Int(id));
        }
        reg_const(
            vm,
            "javax/microedition/lcdui/AlertType",
            name,
            "Ljavax/microedition/lcdui/AlertType;",
            Value::Ref(Some(r)),
        );
    }

    let bool_true = vm
        .heap
        .alloc_object("java/lang/Boolean".into(), crate::vm::heap::NativeData::None);
    vm.heap
        .get_obj_mut(bool_true)
        .unwrap()
        .fields
        .insert("value".into(), Value::Int(1));
    reg_const(
        vm,
        "java/lang/Boolean",
        "TRUE",
        "Ljava/lang/Boolean;",
        Value::Ref(Some(bool_true)),
    );

    let bool_false = vm
        .heap
        .alloc_object("java/lang/Boolean".into(), crate::vm::heap::NativeData::None);
    vm.heap
        .get_obj_mut(bool_false)
        .unwrap()
        .fields
        .insert("value".into(), Value::Int(0));
    reg_const(
        vm,
        "java/lang/Boolean",
        "FALSE",
        "Ljava/lang/Boolean;",
        Value::Ref(Some(bool_false)),
    );
    reg_const(vm, "java/lang/Math", "PI", "D", Value::Double(std::f64::consts::PI));
    reg_const(vm, "java/lang/Math", "E", "D", Value::Double(std::f64::consts::E));
    reg_const(vm, "java/lang/Integer", "MAX_VALUE", "I", Value::Int(i32::MAX));
    reg_const(vm, "java/lang/Integer", "MIN_VALUE", "I", Value::Int(i32::MIN));
    reg_const(vm, "java/lang/Long", "MAX_VALUE", "J", Value::Long(i64::MAX));
    reg_const(vm, "java/lang/Long", "MIN_VALUE", "J", Value::Long(i64::MIN));
    reg_const(vm, "java/lang/Thread", "MIN_PRIORITY", "I", Value::Int(1));
    reg_const(vm, "java/lang/Thread", "NORM_PRIORITY", "I", Value::Int(5));
    reg_const(vm, "java/lang/Thread", "MAX_PRIORITY", "I", Value::Int(10));
}

pub fn has_native_method(class_name: &str, method_name: &str, _desc: &str) -> bool {
    // Allow java/lang/Object methods to always fall through when walking up the hierarchy
    if class_name == "java/lang/Object" {
        return matches!(
            method_name,
            "<init>" | "equals" | "hashCode" | "toString" | "getClass" | "wait" | "notify" | "notifyAll" | "clone"
        );
    }
    class_name.starts_with("java/")
        || class_name.starts_with("javax/microedition/")
        || class_name.starts_with("javax/bluetooth/")
        || class_name.starts_with("javax/wireless/")
        || class_name.starts_with("com/nokia/mid/")
        || class_name.starts_with("com/mascotcapsule/")
        || class_name.starts_with("com/samsung/")
        || class_name.starts_with("com/siemens/")
        || class_name.starts_with("com/motorola/")
        || class_name.starts_with("com/vodafone/")
        || class_name.starts_with("com/sonyericsson/")
}

pub fn dispatch(
    vm: &mut Vm,
    class_name: &str,
    method_name: &str,
    descriptor: &str,
    args: Vec<Value>,
) -> Result<Option<Value>, String> {
    if vm.config.trace_natives {
        eprintln!("[native] {class_name}.{method_name}{descriptor}");
    }
    // Final methods on java/lang/Object inherited by every builtin class & array
    if matches!(method_name, "getClass" | "wait" | "notify" | "notifyAll") {
        return cldc::dispatch(vm, "java/lang/Object", method_name, descriptor, args);
    }
    if class_name.starts_with("java/") {
        cldc::dispatch(vm, class_name, method_name, descriptor, args)
    } else if class_name.starts_with("javax/microedition/m3g/")
        || class_name.starts_with("com/mascotcapsule/micro3d/v3/")
    {
        m3g::dispatch(vm, class_name, method_name, descriptor, args)
    } else if class_name.starts_with("javax/microedition/io/file/")
        || class_name == "javax/microedition/io/Connector"
        || class_name.starts_with("javax/bluetooth/")
        || class_name.starts_with("javax/wireless/")
        || class_name.starts_with("com/samsung/")
        || class_name.starts_with("com/siemens/")
        || class_name.starts_with("com/motorola/")
        || class_name.starts_with("com/vodafone/")
        || class_name.starts_with("com/sonyericsson/")
    {
        vendors::dispatch(vm, class_name, method_name, descriptor, args)
    } else if class_name.starts_with("javax/microedition/") {
        midp::dispatch(vm, class_name, method_name, descriptor, args)
    } else if class_name.starts_with("com/nokia/mid/") {
        nokia::dispatch(vm, class_name, method_name, descriptor, args)
    } else if class_name.starts_with('[') && method_name == "clone" {
        let arr_ref = args[0].as_ref()?.ok_or("EX:java/lang/NullPointerException:clone null")?;
        let cloned = vm.heap.clone_entry(arr_ref);
        Ok(Some(Value::Ref(cloned)))
    } else {
        // Graceful fallback for unknown vendor stubs (Samsung, Siemens, SonyEricsson, Motorola, etc.)
        if method_name == "<init>" || method_name == "<clinit>" {
            return Ok(None);
        }
        if vm.config.trace_natives {
            eprintln!("[j2me-rust] Stubbed call: {class_name}.{method_name}{descriptor}");
        }
        Ok(None)
    }
}

pub fn value_to_string(vm: &mut Vm, val: Value) -> String {
    match val {
        Value::Int(v) => v.to_string(),
        Value::Long(v) => v.to_string(),
        Value::Float(v) => v.to_string(),
        Value::Double(v) => v.to_string(),
        Value::ReturnAddress(a) => format!("ret@{a}"),
        Value::Ref(None) => "null".to_string(),
        Value::Ref(Some(r)) => obj_to_string(vm, r),
    }
}

pub fn obj_to_string(vm: &mut Vm, r: ObjRef) -> String {
    if let Some(s) = vm.heap.get_string(r) {
        return s;
    }
    let Some(entry) = vm.heap.get(r) else {
        return "null".into();
    };
    let cls = entry.class_name().to_string();
    match cls.as_str() {
        "java/lang/Integer" | "java/lang/Short" | "java/lang/Byte" => vm
            .heap
            .get_obj(r)
            .and_then(|o| o.fields.get("value"))
            .and_then(|v| v.as_int().ok())
            .map(|v| v.to_string())
            .unwrap_or_else(|| "0".into()),
        "java/lang/Long" => vm
            .heap
            .get_obj(r)
            .and_then(|o| o.fields.get("value"))
            .and_then(|v| v.as_long().ok())
            .map(|v| v.to_string())
            .unwrap_or_else(|| "0".into()),
        "java/lang/Boolean" => {
            let b = vm
                .heap
                .get_obj(r)
                .and_then(|o| o.fields.get("value"))
                .and_then(|v| v.as_int().ok())
                .unwrap_or(0);
            if b != 0 { "true".into() } else { "false".into() }
        }
        "java/lang/Character" => {
            let c = vm
                .heap
                .get_obj(r)
                .and_then(|o| o.fields.get("value"))
                .and_then(|v| v.as_int().ok())
                .unwrap_or(0) as u32;
            char::from_u32(c).map(|c| c.to_string()).unwrap_or_default()
        }
        _ => format!("{}@{:x}", cls.replace('/', "."), r),
    }
}

pub fn java_objects_equal(vm: &Vm, a: ObjRef, b: ObjRef) -> bool {
    if a == b {
        return true;
    }
    if let (Some(sa), Some(sb)) = (vm.heap.get_string_utf16(a), vm.heap.get_string_utf16(b)) {
        return sa == sb;
    }
    if let (Some(oa), Some(ob)) = (vm.heap.get_obj(a), vm.heap.get_obj(b)) {
        if oa.class_name == ob.class_name {
            match oa.class_name.as_str() {
                "java/lang/Integer"
                | "java/lang/Long"
                | "java/lang/Short"
                | "java/lang/Byte"
                | "java/lang/Boolean"
                | "java/lang/Character"
                | "java/lang/Float"
                | "java/lang/Double" => {
                    return oa.fields.get("value") == ob.fields.get("value");
                }
                _ => {}
            }
        }
    }
    false
}
