pub mod heap;
pub mod interpreter;
pub mod natives;
pub mod value;

use std::collections::{HashMap, HashSet, VecDeque};
use std::path::PathBuf;
use std::rc::Rc;
use std::time::Instant;

use crate::audio::AudioEngine;
use crate::classfile::{ACC_STATIC, ClassFile, ConstantVal};
use crate::graphics::{GraphicsState, Surface};
use crate::jar::JarPackage;
use crate::keypad::KeyState;
use crate::m3g::Graphics3DState;
use crate::rms::RmsManager;
use crate::vm::heap::{DisplayableKind, GraphicsTarget, Heap, NativeData};
use crate::vm::value::{JavaType, ObjRef, Value, parse_method_descriptor};

#[derive(Debug, Clone)]
pub struct BuiltinClass {
    pub name: String,
    pub super_class: Option<String>,
    pub interfaces: Vec<String>,
    pub is_interface: bool,
    pub static_defaults: HashMap<(String, String), Value>,
}

#[derive(Debug, Clone)]
pub enum LoadedClass {
    Java(Rc<ClassFile>),
    Builtin(BuiltinClass),
}

impl LoadedClass {
    pub fn name(&self) -> &str {
        match self {
            LoadedClass::Java(cf) => &cf.this_class,
            LoadedClass::Builtin(bc) => &bc.name,
        }
    }

    pub fn super_class(&self) -> Option<&str> {
        match self {
            LoadedClass::Java(cf) => cf.super_class.as_deref(),
            LoadedClass::Builtin(bc) => bc.super_class.as_deref(),
        }
    }

    pub fn interfaces(&self) -> &[String] {
        match self {
            LoadedClass::Java(cf) => &cf.interfaces,
            LoadedClass::Builtin(bc) => &bc.interfaces,
        }
    }
}

#[derive(Debug, Clone)]
pub enum ResolvedMethod {
    Java {
        class_file: Rc<ClassFile>,
        method_idx: usize,
    },
    Native {
        class_name: String,
        method_name: String,
        descriptor: String,
    },
}

#[derive(Debug, Clone)]
pub struct CallFrame {
    pub class_file: Rc<ClassFile>,
    pub method_idx: usize,
    pub pc: usize,
    pub locals: Vec<Value>,
    pub stack: Vec<Value>,
    pub monitor: Option<ObjRef>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ThreadStatus {
    Runnable,
    Sleeping(Instant),
    Waiting {
        monitor: ObjRef,
        deadline: Option<Instant>,
    },
    Finished,
}

#[derive(Debug, Clone)]
pub struct GreenThread {
    pub id: usize,
    pub java_obj: ObjRef,
    pub frames: Vec<CallFrame>,
    pub status: ThreadStatus,
    pub last_return: Option<Value>,
}

#[derive(Debug, Clone)]
pub enum InputEvent {
    KeyPressed(i32),
    KeyReleased(i32),
    KeyRepeated(i32),
    PointerPressed(i32, i32),
    PointerReleased(i32, i32),
    PointerDragged(i32, i32),
}

#[derive(Debug, Clone)]
pub struct EmulatorConfig {
    pub screen_width: usize,
    pub screen_height: usize,
    pub rms_in_memory: bool,
    pub trace_natives: bool,
    pub enable_audio: bool,
}

impl Default for EmulatorConfig {
    fn default() -> Self {
        Self {
            screen_width: 240,
            screen_height: 320,
            rms_in_memory: false,
            trace_natives: false,
            enable_audio: true,
        }
    }
}

pub enum StepOutcome {
    Continue,
    YieldSlice,
    Blocked,
    Finished,
}

pub struct Vm {
    pub jar: JarPackage,
    pub config: EmulatorConfig,
    pub heap: Heap,
    pub classes: HashMap<String, LoadedClass>,
    pub initialized_classes: HashSet<String>,
    pub initializing_classes: HashSet<String>,
    pub static_fields: HashMap<(String, String, String), Value>,
    pub class_objects: HashMap<String, ObjRef>,
    pub threads: Vec<GreenThread>,
    pub current_thread: usize,

    // MIDP runtime state
    pub screen: Surface,
    pub display_obj: Option<ObjRef>,
    pub current_displayable: Option<ObjRef>,
    pub midlet_obj: Option<ObjRef>,
    pub g3d: Graphics3DState,
    pub g3d_obj: Option<ObjRef>,
    pub mascot_g3d_obj: Option<ObjRef>,
    pub audio: AudioEngine,
    pub fs_root: PathBuf,
    pub repaint_requested: bool,
    pub in_paint: bool,
    pub midlet_destroyed: bool,
    pub key_state: KeyState,
    pub event_queue: VecDeque<InputEvent>,
    pub rms: RmsManager,
    pub start_time: Instant,
    pub timers: Vec<ObjRef>,
    pub stdout_log: Vec<String>,
    pub last_error: Option<String>,
    pub total_instructions: u64,
    pub paint_count: u64,
}

impl Vm {
    pub fn new(jar: JarPackage, config: EmulatorConfig) -> Result<Self, String> {
        let suite_name = jar.suite_name();
        let rms_dir = if config.rms_in_memory {
            None
        } else {
            Some(RmsManager::default_suite_dir(&suite_name))
        };
        let fs_root = if config.rms_in_memory {
            std::env::temp_dir().join(format!("j2me_rust_fs_{}", std::process::id()))
        } else {
            RmsManager::default_suite_dir(&suite_name)
                .parent()
                .unwrap_or_else(|| std::path::Path::new("."))
                .join("fs")
        };
        let screen = Surface::new(config.screen_width, config.screen_height, 0xFF000000, true);
        let audio = AudioEngine::new(config.enable_audio);
        let mut g3d = Graphics3DState::default();
        g3d.viewport_w = config.screen_width as i32;
        g3d.viewport_h = config.screen_height as i32;
        let mut vm = Self {
            jar,
            config,
            heap: Heap::new(),
            classes: HashMap::new(),
            initialized_classes: HashSet::new(),
            initializing_classes: HashSet::new(),
            static_fields: HashMap::new(),
            class_objects: HashMap::new(),
            threads: Vec::new(),
            current_thread: 0,
            screen,
            display_obj: None,
            current_displayable: None,
            midlet_obj: None,
            g3d,
            g3d_obj: None,
            mascot_g3d_obj: None,
            audio,
            fs_root,
            repaint_requested: false,
            in_paint: false,
            midlet_destroyed: false,
            key_state: KeyState::default(),
            event_queue: VecDeque::new(),
            rms: RmsManager::new(rms_dir),
            start_time: Instant::now(),
            timers: Vec::new(),
            stdout_log: Vec::new(),
            last_error: None,
            total_instructions: 0,
            paint_count: 0,
        };

        // Register all builtin CLDC, MIDP, and Nokia classes
        natives::register_builtins(&mut vm);

        // Initialize System.out / System.err
        let out_ref = vm.heap.alloc_object(
            "java/io/PrintStream".into(),
            NativeData::PrintStream { is_err: false },
        );
        let err_ref = vm.heap.alloc_object(
            "java/io/PrintStream".into(),
            NativeData::PrintStream { is_err: true },
        );
        vm.static_fields.insert(
            (
                "java/lang/System".into(),
                "out".into(),
                "Ljava/io/PrintStream;".into(),
            ),
            Value::Ref(Some(out_ref)),
        );
        vm.static_fields.insert(
            (
                "java/lang/System".into(),
                "err".into(),
                "Ljava/io/PrintStream;".into(),
            ),
            Value::Ref(Some(err_ref)),
        );

        // Create main thread (id = 0)
        let main_thread_obj = vm.heap.alloc_object(
            "java/lang/Thread".into(),
            NativeData::Thread {
                thread_id: Some(0),
                target: None,
                name: "main".into(),
                priority: 5,
            },
        );
        vm.threads.push(GreenThread {
            id: 0,
            java_obj: main_thread_obj,
            frames: Vec::new(),
            status: ThreadStatus::Runnable,
            last_return: None,
        });

        Ok(vm)
    }

    pub fn load_class(&mut self, name: &str) -> Result<LoadedClass, String> {
        let clean = name.replace('.', "/");
        if let Some(cls) = self.classes.get(&clean) {
            return Ok(cls.clone());
        }
        // Array classes
        if clean.starts_with('[') {
            let bc = BuiltinClass {
                name: clean.clone(),
                super_class: Some("java/lang/Object".into()),
                interfaces: vec!["java/lang/Cloneable".into()],
                is_interface: false,
                static_defaults: HashMap::new(),
            };
            let loaded = LoadedClass::Builtin(bc);
            self.classes.insert(clean, loaded.clone());
            return Ok(loaded);
        }
        // Look up in JAR
        if let Some(bytes) = self.jar.get_class_bytes(&clean) {
            let cf = Rc::new(ClassFile::parse(bytes)?);
            let loaded = LoadedClass::Java(cf.clone());
            self.classes.insert(clean.clone(), loaded.clone());
            // Ensure superclass is loaded
            if let Some(sup) = &cf.super_class {
                let _ = self.load_class(sup);
            }
            for iface in &cf.interfaces {
                let _ = self.load_class(iface);
            }
            return Ok(loaded);
        }
        // Fallback stub builtin class so unknown optional JSR/vendor classes degrade gracefully
        if self.config.trace_natives {
            eprintln!("[j2me-rust] Warning: synthesizing stub class for {clean}");
        }
        let bc = BuiltinClass {
            name: clean.clone(),
            super_class: Some("java/lang/Object".into()),
            interfaces: Vec::new(),
            is_interface: false,
            static_defaults: HashMap::new(),
        };
        let loaded = LoadedClass::Builtin(bc);
        self.classes.insert(clean, loaded.clone());
        Ok(loaded)
    }

    pub fn ensure_class_initialized(&mut self, name: &str) -> Result<(), String> {
        let clean = name.replace('.', "/");
        if self.initialized_classes.contains(&clean) || self.initializing_classes.contains(&clean) {
            return Ok(());
        }
        let loaded = self.load_class(&clean)?;
        self.initializing_classes.insert(clean.clone());

        // Initialize superclass first
        if let Some(sup) = loaded.super_class().map(|s| s.to_string()) {
            self.ensure_class_initialized(&sup)?;
        }

        match loaded {
            LoadedClass::Builtin(bc) => {
                for ((fname, fdesc), val) in bc.static_defaults {
                    self.static_fields
                        .entry((clean.clone(), fname, fdesc))
                        .or_insert(val);
                }
            }
            LoadedClass::Java(cf) => {
                // Initialize static fields with ConstantValue or default
                for f in &cf.fields {
                    if (f.access_flags & ACC_STATIC) != 0 {
                        let val = match &f.constant_value {
                            Some(ConstantVal::Int(v)) => Value::Int(*v),
                            Some(ConstantVal::Float(v)) => Value::Float(*v),
                            Some(ConstantVal::Long(v)) => Value::Long(*v),
                            Some(ConstantVal::Double(v)) => Value::Double(*v),
                            Some(ConstantVal::String(s)) => {
                                Value::Ref(Some(self.heap.intern_string(s)))
                            }
                            None => Value::default_for_descriptor(&f.descriptor),
                        };
                        self.static_fields
                            .insert((clean.clone(), f.name.clone(), f.descriptor.clone()), val);
                    }
                }
                // Run <clinit>()V if present
                if let Some(&clinit_idx) = cf.method_map.get(&("<clinit>".into(), "()V".into())) {
                    self.run_java_method_sync(cf, clinit_idx, Vec::new())?;
                }
            }
        }

        self.initializing_classes.remove(&clean);
        self.initialized_classes.insert(clean);
        Ok(())
    }

    pub fn get_class_object(&mut self, name: &str) -> ObjRef {
        let clean = name.replace('.', "/");
        if let Some(&r) = self.class_objects.get(&clean) {
            return r;
        }
        let r = self.heap.alloc_object(
            "java/lang/Class".into(),
            NativeData::ClassObject(clean.clone()),
        );
        self.class_objects.insert(clean, r);
        r
    }

    pub fn instantiate_object(&mut self, class_name: &str) -> Result<ObjRef, String> {
        let clean = class_name.replace('.', "/");
        self.ensure_class_initialized(&clean)?;
        let native = self.default_native_data_for(&clean);
        let obj_ref = self.heap.alloc_object(clean.clone(), native);
        // Initialize all instance fields from class and its superclasses
        let mut chain = Vec::new();
        let mut cur = Some(clean);
        while let Some(c) = cur {
            if let Ok(loaded) = self.load_class(&c) {
                let next = loaded.super_class().map(|s| s.to_string());
                chain.push(loaded);
                cur = next;
            } else {
                break;
            }
        }
        if let Some(obj) = self.heap.get_obj_mut(obj_ref) {
            for loaded in chain.into_iter().rev() {
                if let LoadedClass::Java(cf) = loaded {
                    for f in &cf.fields {
                        if (f.access_flags & ACC_STATIC) == 0 {
                            let key = format!("{}.{}:{}", cf.this_class, f.name, f.descriptor);
                            obj.fields
                                .entry(key)
                                .or_insert_with(|| Value::default_for_descriptor(&f.descriptor));
                        }
                    }
                }
            }
        }
        Ok(obj_ref)
    }

    fn default_native_data_for(&mut self, class_name: &str) -> NativeData {
        if self.is_subclass_of(class_name, "javax/microedition/lcdui/game/GameCanvas") {
            let buf = Surface::new(self.config.screen_width, self.config.screen_height, 0xFFFFFFFF, true);
            let img_ref = self.heap.alloc_object(
                "javax/microedition/lcdui/Image".into(),
                NativeData::Image(buf),
            );
            return NativeData::Displayable(heap::DisplayableData {
                title: None,
                ticker: None,
                commands: Vec::new(),
                command_listener: None,
                full_screen: false,
                kind: DisplayableKind::Canvas {
                    game_buffer: Some(img_ref),
                    suppress_key_events: false,
                },
            });
        }
        if self.is_subclass_of(class_name, "com/nokia/mid/ui/FullCanvas") {
            return NativeData::Displayable(heap::DisplayableData {
                title: None,
                ticker: None,
                commands: Vec::new(),
                command_listener: None,
                full_screen: true,
                kind: DisplayableKind::Canvas {
                    game_buffer: None,
                    suppress_key_events: false,
                },
            });
        }
        if self.is_subclass_of(class_name, "javax/microedition/lcdui/Canvas") {
            return NativeData::Displayable(heap::DisplayableData {
                title: None,
                ticker: None,
                commands: Vec::new(),
                command_listener: None,
                full_screen: false,
                kind: DisplayableKind::Canvas {
                    game_buffer: None,
                    suppress_key_events: false,
                },
            });
        }
        if self.is_subclass_of(class_name, "javax/microedition/lcdui/List") {
            return NativeData::Displayable(heap::DisplayableData {
                title: None,
                ticker: None,
                commands: Vec::new(),
                command_listener: None,
                full_screen: false,
                kind: DisplayableKind::List {
                    list_type: 3,
                    items: Vec::new(),
                    selected_index: 0,
                    select_command: None,
                },
            });
        }
        if self.is_subclass_of(class_name, "javax/microedition/lcdui/Form") {
            return NativeData::Displayable(heap::DisplayableData {
                title: None,
                ticker: None,
                commands: Vec::new(),
                command_listener: None,
                full_screen: false,
                kind: DisplayableKind::Form {
                    items: Vec::new(),
                    scroll_y: 0,
                },
            });
        }
        if self.is_subclass_of(class_name, "javax/microedition/lcdui/Alert") {
            return NativeData::Displayable(heap::DisplayableData {
                title: None,
                ticker: None,
                commands: Vec::new(),
                command_listener: None,
                full_screen: false,
                kind: DisplayableKind::Alert {
                    text: String::new(),
                    alert_type: 0,
                    timeout: -2,
                    image: None,
                },
            });
        }
        if self.is_subclass_of(class_name, "javax/microedition/lcdui/TextBox") {
            return NativeData::Displayable(heap::DisplayableData {
                title: None,
                ticker: None,
                commands: Vec::new(),
                command_listener: None,
                full_screen: false,
                kind: DisplayableKind::TextBox {
                    text: String::new(),
                    max_size: 256,
                    constraints: 0,
                },
            });
        }
        if self.is_subclass_of(class_name, "java/lang/Thread") {
            return NativeData::Thread {
                thread_id: None,
                target: None,
                name: "Thread".into(),
                priority: 5,
            };
        }
        if self.is_subclass_of(class_name, "java/util/Vector") {
            return NativeData::Vector(Vec::new());
        }
        if self.is_subclass_of(class_name, "java/util/Hashtable") {
            return NativeData::Hashtable(Vec::new());
        }
        if self.is_subclass_of(class_name, "java/util/Random") {
            let seed = self.current_time_millis() as u64 ^ 0x5DEECE66D;
            return NativeData::Random {
                seed: (seed ^ 0x5DEECE66D) & ((1u64 << 48) - 1),
            };
        }
        if self.is_subclass_of(class_name, "java/lang/StringBuffer")
            || self.is_subclass_of(class_name, "java/lang/StringBuilder")
        {
            return NativeData::StringBuffer(Vec::new());
        }
        if class_name == "java/lang/String" {
            return NativeData::String(Vec::new());
        }
        if self.is_subclass_of(class_name, "java/io/ByteArrayOutputStream") {
            return NativeData::ByteArrayOutputStream { data: Vec::new() };
        }
        if self.is_subclass_of(class_name, "java/io/ByteArrayInputStream") {
            return NativeData::ByteArrayInputStream {
                data: Vec::new(),
                pos: 0,
                mark: 0,
            };
        }
        if self.is_subclass_of(class_name, "java/util/Date") {
            return NativeData::Date(self.current_time_millis());
        }
        if self.is_subclass_of(class_name, "java/util/Calendar") {
            return NativeData::Calendar(self.current_time_millis());
        }
        if self.is_subclass_of(class_name, "java/util/Timer") {
            return NativeData::Timer {
                tasks: Vec::new(),
                cancelled: false,
            };
        }
        if self.is_subclass_of(class_name, "javax/microedition/lcdui/game/LayerManager") {
            return NativeData::LayerManager {
                layers: Vec::new(),
                view_x: 0,
                view_y: 0,
                view_w: i32::MAX,
                view_h: i32::MAX,
            };
        }
        NativeData::None
    }

    pub fn is_subclass_of(&mut self, sub: &str, sup: &str) -> bool {
        if sub == sup {
            return true;
        }
        if sup == "java/lang/Object" {
            return true;
        }
        // Array covariance
        if sub.starts_with('[') && sup.starts_with('[') {
            return sub == sup
                || (sub.starts_with("[L") && sup == "[Ljava/lang/Object;");
        }
        let mut queue = VecDeque::new();
        let mut visited = HashSet::new();
        queue.push_back(sub.to_string());
        while let Some(cur) = queue.pop_front() {
            if !visited.insert(cur.clone()) {
                continue;
            }
            if cur == sup {
                return true;
            }
            if let Ok(loaded) = self.load_class(&cur) {
                if let Some(parent) = loaded.super_class() {
                    queue.push_back(parent.to_string());
                }
                for iface in loaded.interfaces() {
                    queue.push_back(iface.clone());
                }
            }
        }
        false
    }

    pub fn resolve_method(
        &mut self,
        start_class: &str,
        name: &str,
        desc: &str,
    ) -> Option<ResolvedMethod> {
        let mut cur = Some(start_class.to_string());
        while let Some(cls_name) = cur {
            let Ok(loaded) = self.load_class(&cls_name) else {
                break;
            };
            match &loaded {
                LoadedClass::Java(cf) => {
                    if let Some(&idx) = cf.method_map.get(&(name.to_string(), desc.to_string())) {
                        let m = &cf.methods[idx];
                        if m.code.is_some() {
                            return Some(ResolvedMethod::Java {
                                class_file: cf.clone(),
                                method_idx: idx,
                            });
                        } else {
                            return Some(ResolvedMethod::Native {
                                class_name: cls_name,
                                method_name: name.to_string(),
                                descriptor: desc.to_string(),
                            });
                        }
                    }
                }
                LoadedClass::Builtin(_) => {
                    if natives::has_native_method(&cls_name, name, desc) {
                        return Some(ResolvedMethod::Native {
                            class_name: cls_name,
                            method_name: name.to_string(),
                            descriptor: desc.to_string(),
                        });
                    }
                }
            }
            cur = loaded.super_class().map(|s| s.to_string());
        }
        // Fallback: allow native dispatch on the requested class directly
        Some(ResolvedMethod::Native {
            class_name: start_class.to_string(),
            method_name: name.to_string(),
            descriptor: desc.to_string(),
        })
    }

    pub fn resolve_static_field_owner(
        &mut self,
        class_name: &str,
        field_name: &str,
        desc: &str,
    ) -> String {
        let mut cur = Some(class_name.to_string());
        while let Some(c) = cur {
            if self
                .static_fields
                .contains_key(&(c.clone(), field_name.to_string(), desc.to_string()))
            {
                return c;
            }
            if let Ok(loaded) = self.load_class(&c) {
                for iface in loaded.interfaces().to_vec() {
                    let _ = self.ensure_class_initialized(&iface);
                    if self.static_fields.contains_key(&(
                        iface.clone(),
                        field_name.to_string(),
                        desc.to_string(),
                    )) {
                        return iface;
                    }
                }
                cur = loaded.super_class().map(|s| s.to_string());
            } else {
                break;
            }
        }
        class_name.to_string()
    }

    pub fn resolve_instance_field_key(
        &mut self,
        start_class: &str,
        field_name: &str,
        desc: &str,
    ) -> String {
        let mut cur = Some(start_class.to_string());
        while let Some(c) = cur {
            if let Ok(loaded) = self.load_class(&c) {
                if let LoadedClass::Java(cf) = &loaded {
                    if cf.fields.iter().any(|f| {
                        (f.access_flags & ACC_STATIC) == 0
                            && f.name == field_name
                            && f.descriptor == desc
                    }) {
                        return format!("{c}.{field_name}:{desc}");
                    }
                }
                cur = loaded.super_class().map(|s| s.to_string());
            } else {
                break;
            }
        }
        format!("{start_class}.{field_name}:{desc}")
    }

    pub fn start_midlet(&mut self, midlet_class_override: Option<&str>) -> Result<(), String> {
        let class_name = if let Some(c) = midlet_class_override {
            c.replace('.', "/")
        } else if let Some(first) = self.jar.midlets.first() {
            first.class_name.clone()
        } else {
            return Err("No MIDlet-1 entry found in MANIFEST.MF (pass --midlet to specify one)".into());
        };

        self.ensure_class_initialized(&class_name)?;
        let midlet_ref = self.instantiate_object(&class_name)?;
        self.midlet_obj = Some(midlet_ref);

        let display_ref = self.heap.alloc_object(
            "javax/microedition/lcdui/Display".into(),
            NativeData::None,
        );
        self.display_obj = Some(display_ref);

        // Call <init>()V
        self.invoke_method_sync(
            &class_name,
            "<init>",
            "()V",
            vec![Value::Ref(Some(midlet_ref))],
        )?;

        // Call startApp()V
        self.invoke_method_sync(
            &class_name,
            "startApp",
            "()V",
            vec![Value::Ref(Some(midlet_ref))],
        )?;

        self.repaint_requested = true;
        Ok(())
    }

    /// Runs a method synchronously on the current thread (used for <clinit>, startApp, paint, callbacks).
    pub fn invoke_method_sync(
        &mut self,
        class_name: &str,
        method_name: &str,
        desc: &str,
        args: Vec<Value>,
    ) -> Result<Option<Value>, String> {
        let resolved = self
            .resolve_method(class_name, method_name, desc)
            .ok_or_else(|| format!("Method not found: {class_name}.{method_name}{desc}"))?;
        match resolved {
            ResolvedMethod::Java {
                class_file,
                method_idx,
            } => self.run_java_method_sync(class_file, method_idx, args),
            ResolvedMethod::Native {
                class_name,
                method_name,
                descriptor,
            } => natives::dispatch(self, &class_name, &method_name, &descriptor, args),
        }
    }

    pub fn run_java_method_sync(
        &mut self,
        class_file: Rc<ClassFile>,
        method_idx: usize,
        args: Vec<Value>,
    ) -> Result<Option<Value>, String> {
        let (_, ret_type) = parse_method_descriptor(&class_file.methods[method_idx].descriptor)?;
        let tid = self.current_thread;
        let base_depth = self.threads[tid].frames.len();
        self.threads[tid].last_return = None;
        let frame = build_call_frame(class_file, method_idx, &args)?;
        self.threads[tid].frames.push(frame);
        self.threads[tid].status = ThreadStatus::Runnable;

        let max_steps = 5_000_000;
        let mut steps = 0;
        while self.threads[tid].frames.len() > base_depth {
            if steps >= max_steps {
                break;
            }
            match interpreter::step_one(self, tid)? {
                StepOutcome::Continue => steps += 1,
                StepOutcome::YieldSlice | StepOutcome::Blocked => {
                    break;
                }
                StepOutcome::Finished => break,
            }
        }

        if ret_type == JavaType::Void {
            Ok(None)
        } else if base_depth > 0 && self.threads[tid].frames.len() == base_depth {
            Ok(self.threads[tid].frames[base_depth - 1].stack.pop())
        } else {
            Ok(self.threads[tid].last_return.take())
        }
    }

    /// Advances all runnable threads, processes timers, input events, and renders the screen.
    pub fn tick(&mut self, instructions_per_thread: usize) {
        if self.midlet_destroyed {
            return;
        }

        // 1. Dispatch queued input events
        while let Some(ev) = self.event_queue.pop_front() {
            self.dispatch_input_event(ev);
        }

        // 2. Wake sleeping / timed-waiting threads
        let now = Instant::now();
        for t in &mut self.threads {
            match t.status {
                ThreadStatus::Sleeping(until) if now >= until => {
                    t.status = ThreadStatus::Runnable;
                }
                ThreadStatus::Waiting {
                    deadline: Some(until),
                    ..
                } if now >= until => {
                    t.status = ThreadStatus::Runnable;
                }
                _ => {}
            }
        }

        // 3. Fire due Timer tasks
        let timer_refs = self.timers.clone();
        for tref in timer_refs {
            let due_tasks: Vec<ObjRef> = if let Some(obj) = self.heap.get_obj_mut(tref) {
                if let NativeData::Timer { tasks, cancelled } = &mut obj.native {
                    if *cancelled {
                        Vec::new()
                    } else {
                        let mut due = Vec::new();
                        let mut remaining = Vec::new();
                        for (task_ref, next_run, period) in tasks.drain(..) {
                            if now >= next_run {
                                due.push(task_ref);
                                if let Some(p) = period {
                                    remaining.push((
                                        task_ref,
                                        now + std::time::Duration::from_millis(p),
                                        Some(p),
                                    ));
                                }
                            } else {
                                remaining.push((task_ref, next_run, period));
                            }
                        }
                        *tasks = remaining;
                        due
                    }
                } else {
                    Vec::new()
                }
            } else {
                Vec::new()
            };
            for task_ref in due_tasks {
                if let Some(cls) = self.heap.get_obj(task_ref).map(|o| o.class_name.clone()) {
                    let prev = self.current_thread;
                    self.current_thread = 0;
                    if let Err(e) =
                        self.invoke_method_sync(&cls, "run", "()V", vec![Value::Ref(Some(task_ref))])
                    {
                        self.last_error = Some(e);
                    }
                    self.current_thread = prev;
                }
            }
        }

        // 4. Step each runnable thread
        let num_threads = self.threads.len();
        for tid in 0..num_threads {
            if self.threads[tid].status != ThreadStatus::Runnable
                || self.threads[tid].frames.is_empty()
            {
                continue;
            }
            self.current_thread = tid;
            for _ in 0..instructions_per_thread {
                if self.threads[tid].status != ThreadStatus::Runnable
                    || self.threads[tid].frames.is_empty()
                {
                    break;
                }
                match interpreter::step_one(self, tid) {
                    Ok(StepOutcome::Continue) => {}
                    Ok(StepOutcome::YieldSlice | StepOutcome::Blocked | StepOutcome::Finished) => {
                        break;
                    }
                    Err(e) => {
                        eprintln!("[j2me-rust] Thread {tid} error: {e}");
                        self.last_error = Some(e);
                        self.threads[tid].status = ThreadStatus::Finished;
                        self.threads[tid].frames.clear();
                        break;
                    }
                }
            }
            if self.threads[tid].frames.is_empty() && tid != 0 {
                self.threads[tid].status = ThreadStatus::Finished;
            }
        }
        self.current_thread = 0;

        // 5. Repaint if dirty
        if self.repaint_requested {
            self.render_current_displayable();
        }

        // 6. Periodic safe-point Mark-and-Sweep GC
        if self.heap.alloc_since_gc >= 8192 {
            self.collect_garbage();
        }
    }

    pub fn collect_garbage(&mut self) -> usize {
        let mut roots = Vec::with_capacity(256);
        for t in &self.threads {
            roots.push(t.java_obj);
            if let Some(Value::Ref(Some(r))) = t.last_return {
                roots.push(r);
            }
            for f in &t.frames {
                if let Some(m) = f.monitor {
                    roots.push(m);
                }
                for v in &f.locals {
                    if let Value::Ref(Some(r)) = *v {
                        roots.push(r);
                    }
                }
                for v in &f.stack {
                    if let Value::Ref(Some(r)) = *v {
                        roots.push(r);
                    }
                }
            }
        }
        for v in self.static_fields.values() {
            if let Value::Ref(Some(r)) = *v {
                roots.push(r);
            }
        }
        for &r in self.class_objects.values() {
            roots.push(r);
        }
        for opt in [
            self.display_obj,
            self.current_displayable,
            self.midlet_obj,
            self.g3d_obj,
            self.g3d.bound_graphics,
            self.mascot_g3d_obj,
        ] {
            if let Some(r) = opt {
                roots.push(r);
            }
        }
        roots.extend_from_slice(&self.timers);
        self.heap.collect_garbage(&roots)
    }

    pub fn enqueue_key_pressed(&mut self, key_code: i32) {
        self.key_state.on_key_pressed(key_code);
        self.event_queue.push_back(InputEvent::KeyPressed(key_code));
    }

    pub fn enqueue_key_released(&mut self, key_code: i32) {
        self.key_state.on_key_released(key_code);
        self.event_queue
            .push_back(InputEvent::KeyReleased(key_code));
    }

    fn dispatch_input_event(&mut self, ev: InputEvent) {
        let Some(disp_ref) = self.current_displayable else {
            return;
        };
        let Some(obj) = self.heap.get_obj(disp_ref) else {
            return;
        };
        let cls = obj.class_name.clone();
        let is_canvas = matches!(
            &obj.native,
            NativeData::Displayable(d) if matches!(d.kind, DisplayableKind::Canvas { .. })
        );

        let prev_tid = self.current_thread;
        self.current_thread = 0;

        if is_canvas {
            // Check softkeys mapped to Commands if Canvas is not full screen or has commands
            if let InputEvent::KeyPressed(kc) = ev {
                if (kc == crate::keypad::KEY_SOFT_LEFT || kc == crate::keypad::KEY_SOFT_RIGHT)
                    && self.try_fire_softkey_command(disp_ref, kc)
                {
                    self.current_thread = prev_tid;
                    return;
                }
            }
            let call = match ev {
                InputEvent::KeyPressed(k) => Some(("keyPressed", "(I)V", vec![Value::Ref(Some(disp_ref)), Value::Int(k)])),
                InputEvent::KeyReleased(k) => Some(("keyReleased", "(I)V", vec![Value::Ref(Some(disp_ref)), Value::Int(k)])),
                InputEvent::KeyRepeated(k) => Some(("keyRepeated", "(I)V", vec![Value::Ref(Some(disp_ref)), Value::Int(k)])),
                InputEvent::PointerPressed(x, y) => Some(("pointerPressed", "(II)V", vec![Value::Ref(Some(disp_ref)), Value::Int(x), Value::Int(y)])),
                InputEvent::PointerReleased(x, y) => Some(("pointerReleased", "(II)V", vec![Value::Ref(Some(disp_ref)), Value::Int(x), Value::Int(y)])),
                InputEvent::PointerDragged(x, y) => Some(("pointerDragged", "(II)V", vec![Value::Ref(Some(disp_ref)), Value::Int(x), Value::Int(y)])),
            };
            if let Some((mname, desc, args)) = call {
                if let Err(e) = self.invoke_method_sync(&cls, mname, desc, args) {
                    eprintln!("[j2me-rust] Input callback {mname} error: {e}");
                    self.last_error = Some(e);
                }
            }
        } else if let InputEvent::KeyPressed(kc) = ev {
            self.handle_high_level_key(disp_ref, kc);
        }

        self.current_thread = prev_tid;
    }

    fn try_fire_softkey_command(&mut self, disp_ref: ObjRef, kc: i32) -> bool {
        let (commands, listener, full_screen) = match self.heap.get_obj(disp_ref) {
            Some(o) => match &o.native {
                NativeData::Displayable(d) => (d.commands.clone(), d.command_listener, d.full_screen),
                _ => return false,
            },
            None => return false,
        };
        if full_screen || commands.is_empty() {
            return false;
        }
        let Some(listener_ref) = listener else {
            return false;
        };
        let cmd_ref = if kc == crate::keypad::KEY_SOFT_LEFT {
            commands.first().copied()
        } else if commands.len() >= 2 {
            commands.get(1).copied()
        } else {
            commands.first().copied()
        };
        if let Some(cmd) = cmd_ref {
            if let Some(lcls) = self.heap.get_obj(listener_ref).map(|o| o.class_name.clone()) {
                let _ = self.invoke_method_sync(
                    &lcls,
                    "commandAction",
                    "(Ljavax/microedition/lcdui/Command;Ljavax/microedition/lcdui/Displayable;)V",
                    vec![
                        Value::Ref(Some(listener_ref)),
                        Value::Ref(Some(cmd)),
                        Value::Ref(Some(disp_ref)),
                    ],
                );
                self.repaint_requested = true;
                return true;
            }
        }
        false
    }

    fn handle_high_level_key(&mut self, disp_ref: ObjRef, kc: i32) {
        if kc == crate::keypad::KEY_SOFT_LEFT || kc == crate::keypad::KEY_SOFT_RIGHT {
            if self.try_fire_softkey_command(disp_ref, kc) {
                return;
            }
        }
        let mut fire_select: Option<(ObjRef, ObjRef)> = None;
        if let Some(obj) = self.heap.get_obj_mut(disp_ref) {
            if let NativeData::Displayable(d) = &mut obj.native {
                match &mut d.kind {
                    DisplayableKind::List {
                        items,
                        selected_index,
                        select_command,
                        ..
                    } => {
                        if !items.is_empty() {
                            match kc {
                                crate::keypad::KEY_UP | crate::keypad::KEY_NUM2 => {
                                    if *selected_index == 0 {
                                        *selected_index = items.len() - 1;
                                    } else {
                                        *selected_index -= 1;
                                    }
                                    self.repaint_requested = true;
                                }
                                crate::keypad::KEY_DOWN | crate::keypad::KEY_NUM8 => {
                                    *selected_index = (*selected_index + 1) % items.len();
                                    self.repaint_requested = true;
                                }
                                crate::keypad::KEY_FIRE | crate::keypad::KEY_NUM5 => {
                                    if let Some(listener) = d.command_listener {
                                        let cmd = select_command
                                            .or_else(|| d.commands.first().copied());
                                        if let Some(c) = cmd {
                                            fire_select = Some((listener, c));
                                        }
                                    }
                                }
                                _ => {}
                            }
                        }
                    }
                    DisplayableKind::Form { scroll_y, .. } => match kc {
                        crate::keypad::KEY_UP => {
                            *scroll_y = (*scroll_y - 16).max(0);
                            self.repaint_requested = true;
                        }
                        crate::keypad::KEY_DOWN => {
                            *scroll_y += 16;
                            self.repaint_requested = true;
                        }
                        _ => {}
                    },
                    _ => {}
                }
            }
        }
        if let Some((listener_ref, cmd_ref)) = fire_select {
            if let Some(lcls) = self.heap.get_obj(listener_ref).map(|o| o.class_name.clone()) {
                let _ = self.invoke_method_sync(
                    &lcls,
                    "commandAction",
                    "(Ljavax/microedition/lcdui/Command;Ljavax/microedition/lcdui/Displayable;)V",
                    vec![
                        Value::Ref(Some(listener_ref)),
                        Value::Ref(Some(cmd_ref)),
                        Value::Ref(Some(disp_ref)),
                    ],
                );
                self.repaint_requested = true;
            }
        }
    }

    pub fn render_current_displayable(&mut self) {
        if self.in_paint {
            return;
        }
        let Some(disp_ref) = self.current_displayable else {
            return;
        };
        let Some(obj) = self.heap.get_obj(disp_ref) else {
            return;
        };
        let cls = obj.class_name.clone();
        let is_canvas = matches!(
            &obj.native,
            NativeData::Displayable(d) if matches!(d.kind, DisplayableKind::Canvas { .. })
        );
        self.repaint_requested = false;
        self.in_paint = true;

        if is_canvas {
            let gfx_ref = self.heap.alloc_object(
                "javax/microedition/lcdui/Graphics".into(),
                NativeData::Graphics {
                    target: GraphicsTarget::Screen,
                    state: GraphicsState::new(
                        self.screen.width as i32,
                        self.screen.height as i32,
                    ),
                },
            );
            let prev = self.current_thread;
            self.current_thread = 0;
            if let Err(e) = self.invoke_method_sync(
                &cls,
                "paint",
                "(Ljavax/microedition/lcdui/Graphics;)V",
                vec![Value::Ref(Some(disp_ref)), Value::Ref(Some(gfx_ref))],
            ) {
                eprintln!("[j2me-rust] paint() error: {e}");
                self.last_error = Some(e);
            }
            self.current_thread = prev;
            // Draw softkey bar if not full screen and commands exist
            self.draw_softkey_bar_if_needed(disp_ref);
        } else {
            self.render_high_level_displayable(disp_ref);
        }

        self.paint_count += 1;
        self.in_paint = false;
    }

    fn draw_softkey_bar_if_needed(&mut self, disp_ref: ObjRef) {
        let (full_screen, cmd_labels) = match self.heap.get_obj(disp_ref) {
            Some(o) => match &o.native {
                NativeData::Displayable(d) => {
                    let labels: Vec<String> = d
                        .commands
                        .iter()
                        .filter_map(|&c| {
                            if let Some(co) = self.heap.get_obj(c) {
                                if let NativeData::Command { label, .. } = &co.native {
                                    return Some(label.clone());
                                }
                            }
                            None
                        })
                        .collect();
                    (d.full_screen, labels)
                }
                _ => return,
            },
            None => return,
        };
        if full_screen || cmd_labels.is_empty() {
            return;
        }
        let w = self.screen.width as i32;
        let h = self.screen.height as i32;
        let bar_h = 18;
        let mut g = GraphicsState::new(w, h);
        g.color = 0xFF1E293B;
        g.fill_rect(&mut self.screen, 0, h - bar_h, w, bar_h);
        g.color = 0xFF475569;
        g.draw_line(&mut self.screen, 0, h - bar_h, w, h - bar_h);
        g.color = 0xFFFFFFFF;
        if let Some(left) = cmd_labels.first() {
            g.draw_string(
                &mut self.screen,
                left,
                4,
                h - bar_h + 4,
                crate::graphics::LEFT | crate::graphics::TOP,
            );
        }
        if let Some(right) = cmd_labels.get(1) {
            g.draw_string(
                &mut self.screen,
                right,
                w - 4,
                h - bar_h + 4,
                crate::graphics::RIGHT | crate::graphics::TOP,
            );
        }
    }

    fn render_high_level_displayable(&mut self, disp_ref: ObjRef) {
        let Some(d) = self.heap.get_obj(disp_ref).and_then(|o| match &o.native {
            NativeData::Displayable(d) => Some(d.clone()),
            _ => None,
        }) else {
            return;
        };

        let w = self.screen.width as i32;
        let h = self.screen.height as i32;
        let mut g = GraphicsState::new(w, h);
        // Clean phone-UI background
        g.color = 0xFFF1F5F9;
        g.fill_rect(&mut self.screen, 0, 0, w, h);

        // Title bar
        let title_h = 22;
        g.color = 0xFF0F172A;
        g.fill_rect(&mut self.screen, 0, 0, w, title_h);
        g.color = 0xFF38BDF8;
        let title_text = d.title.as_deref().unwrap_or("J2ME Application");
        g.draw_string(
            &mut self.screen,
            title_text,
            w / 2,
            6,
            crate::graphics::HCENTER | crate::graphics::TOP,
        );

        let mut y = title_h + 6;
        match &d.kind {
            DisplayableKind::List {
                items,
                selected_index,
                ..
            } => {
                for (i, item) in items.iter().enumerate() {
                    let row_h = 20;
                    if i == *selected_index {
                        g.color = 0xFF2563EB;
                        g.fill_rect(&mut self.screen, 4, y - 2, w - 8, row_h);
                        g.color = 0xFFFFFFFF;
                    } else {
                        g.color = 0xFF1E293B;
                    }
                    g.draw_string(
                        &mut self.screen,
                        &item.text,
                        10,
                        y + 2,
                        crate::graphics::LEFT | crate::graphics::TOP,
                    );
                    y += row_h + 2;
                }
            }
            DisplayableKind::Form { items, scroll_y } => {
                y -= *scroll_y;
                for &item_ref in items {
                    if let Some(io) = self.heap.get_obj(item_ref) {
                        if let NativeData::Item(item) = &io.native {
                            if !item.label.is_empty() {
                                g.color = 0xFF0F172A;
                                g.draw_string(
                                    &mut self.screen,
                                    &item.label,
                                    8,
                                    y,
                                    crate::graphics::LEFT | crate::graphics::TOP,
                                );
                                y += 14;
                            }
                            match &item.kind {
                                heap::ItemKind::StringItem { text } => {
                                    g.color = 0xFF334155;
                                    g.draw_string(
                                        &mut self.screen,
                                        text,
                                        12,
                                        y,
                                        crate::graphics::LEFT | crate::graphics::TOP,
                                    );
                                    y += 16;
                                }
                                heap::ItemKind::TextField { text, .. } => {
                                    g.color = 0xFFFFFFFF;
                                    g.fill_rect(&mut self.screen, 8, y, w - 16, 18);
                                    g.color = 0xFF64748B;
                                    g.draw_rect(&mut self.screen, 8, y, w - 16, 18);
                                    g.color = 0xFF0F172A;
                                    g.draw_string(
                                        &mut self.screen,
                                        text,
                                        12,
                                        y + 4,
                                        crate::graphics::LEFT | crate::graphics::TOP,
                                    );
                                    y += 24;
                                }
                                heap::ItemKind::Gauge {
                                    max_value, value, ..
                                } => {
                                    let max_v = (*max_value).max(1);
                                    let fill_w = ((w - 20) * (*value).clamp(0, max_v)) / max_v;
                                    g.color = 0xFFCBD5E1;
                                    g.fill_rect(&mut self.screen, 10, y, w - 20, 12);
                                    g.color = 0xFF16A34A;
                                    g.fill_rect(&mut self.screen, 10, y, fill_w, 12);
                                    g.color = 0xFF334155;
                                    g.draw_rect(&mut self.screen, 10, y, w - 20, 12);
                                    y += 18;
                                }
                                heap::ItemKind::ImageItem { image, alt_text } => {
                                    if let Some(img_ref) = *image {
                                        if let Some(surf) =
                                            self.heap.get_obj(img_ref).and_then(|o| match &o.native
                                            {
                                                NativeData::Image(s) => Some(s.clone()),
                                                _ => None,
                                            })
                                        {
                                            let ih = surf.height as i32;
                                            g.draw_image(
                                                &mut self.screen,
                                                &surf,
                                                8,
                                                y,
                                                crate::graphics::LEFT | crate::graphics::TOP,
                                            );
                                            y += ih + 6;
                                        }
                                    } else {
                                        g.color = 0xFF475569;
                                        g.draw_string(
                                            &mut self.screen,
                                            alt_text,
                                            12,
                                            y,
                                            crate::graphics::LEFT | crate::graphics::TOP,
                                        );
                                        y += 16;
                                    }
                                }
                                heap::ItemKind::ChoiceGroup {
                                    items: citems,
                                    selected_index,
                                    ..
                                } => {
                                    for (ci, citem) in citems.iter().enumerate() {
                                        let prefix = if ci == *selected_index { "(*) " } else { "( ) " };
                                        g.color = 0xFF1E293B;
                                        g.draw_string(
                                            &mut self.screen,
                                            &format!("{prefix}{}", citem.text),
                                            12,
                                            y,
                                            crate::graphics::LEFT | crate::graphics::TOP,
                                        );
                                        y += 14;
                                    }
                                }
                            }
                        }
                    }
                }
            }
            DisplayableKind::Alert { text, .. } => {
                g.color = 0xFFFEF3C7;
                g.fill_round_rect(&mut self.screen, 10, y + 6, w - 20, 90, 8, 8);
                g.color = 0xFFD97706;
                g.draw_round_rect(&mut self.screen, 10, y + 6, w - 20, 90, 8, 8);
                g.color = 0xFF1E293B;
                for (li, line) in text.lines().enumerate() {
                    g.draw_string(
                        &mut self.screen,
                        line,
                        18,
                        y + 16 + li as i32 * 14,
                        crate::graphics::LEFT | crate::graphics::TOP,
                    );
                }
            }
            DisplayableKind::TextBox { text, .. } => {
                g.color = 0xFFFFFFFF;
                g.fill_rect(&mut self.screen, 6, y, w - 12, h - y - 24);
                g.color = 0xFF94A3B8;
                g.draw_rect(&mut self.screen, 6, y, w - 12, h - y - 24);
                g.color = 0xFF0F172A;
                g.draw_string(
                    &mut self.screen,
                    text,
                    10,
                    y + 6,
                    crate::graphics::LEFT | crate::graphics::TOP,
                );
            }
            DisplayableKind::Canvas { .. } => {}
        }

        self.draw_softkey_bar_if_needed(disp_ref);
    }

    pub fn current_time_millis(&self) -> i64 {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis() as i64)
            .unwrap_or(0)
    }

    pub fn throw_exception(
        &mut self,
        tid: usize,
        exc_class: &str,
        message: &str,
    ) -> Result<(), String> {
        let exc_ref = self.instantiate_object(exc_class)?;
        let msg_ref = self.heap.alloc_string(message);
        if let Some(o) = self.heap.get_obj_mut(exc_ref) {
            o.fields
                .insert("detailMessage".into(), Value::Ref(Some(msg_ref)));
        }
        self.throw_object(tid, exc_ref)
    }

    pub fn throw_object(&mut self, tid: usize, exc_ref: ObjRef) -> Result<(), String> {
        let exc_class = self
            .heap
            .get_obj(exc_ref)
            .map(|o| o.class_name.clone())
            .unwrap_or_else(|| "java/lang/Throwable".into());
        let exc_msg = self
            .heap
            .get_obj(exc_ref)
            .and_then(|o| o.fields.get("detailMessage").copied())
            .and_then(|v| v.as_ref().ok().flatten())
            .and_then(|r| self.heap.get_string(r))
            .unwrap_or_default();

        let mut trace = Vec::new();
        while let Some(frame) = self.threads[tid].frames.last().cloned() {
            let method = &frame.class_file.methods[frame.method_idx];
            trace.push(format!(
                "  at {}.{}{}(pc={})",
                frame.class_file.this_class, method.name, method.descriptor, frame.pc
            ));
            if let Some(code) = &method.code {
                // Note: frame.pc is the pc of the throwing instruction (saved before advancing)
                let throw_pc = frame.pc as u16;
                for h in &code.exception_table {
                    if throw_pc >= h.start_pc && throw_pc < h.end_pc {
                        let matches = match &h.catch_type {
                            None => true,
                            Some(ct) => self.is_subclass_of(&exc_class, ct),
                        };
                        if matches {
                            let f = self.threads[tid].frames.last_mut().unwrap();
                            f.stack.clear();
                            f.stack.push(Value::Ref(Some(exc_ref)));
                            f.pc = h.handler_pc as usize;
                            return Ok(());
                        }
                    }
                }
            }
            self.threads[tid].frames.pop();
        }
        Err(format!(
            "Uncaught {exc_class}: {exc_msg}\n{}",
            trace.join("\n")
        ))
    }

    pub fn spawn_thread(&mut self, thread_obj: ObjRef) -> Result<usize, String> {
        let target = match self.heap.get_obj(thread_obj) {
            Some(o) => match &o.native {
                NativeData::Thread { target, .. } => *target,
                _ => None,
            },
            None => None,
        };
        let run_target = target.unwrap_or(thread_obj);
        let run_cls = self
            .heap
            .get_obj(run_target)
            .map(|o| o.class_name.clone())
            .ok_or_else(|| "Invalid Thread target".to_string())?;
        let resolved = self.resolve_method(&run_cls, "run", "()V");
        let tid = self.threads.len();
        let mut frames = Vec::new();
        if let Some(ResolvedMethod::Java {
            class_file,
            method_idx,
        }) = resolved
        {
            frames.push(build_call_frame(
                class_file,
                method_idx,
                &[Value::Ref(Some(run_target))],
            )?);
        }
        if let Some(o) = self.heap.get_obj_mut(thread_obj) {
            if let NativeData::Thread { thread_id, .. } = &mut o.native {
                *thread_id = Some(tid);
            }
        }
        let status = if frames.is_empty() {
            ThreadStatus::Finished
        } else {
            ThreadStatus::Runnable
        };
        self.threads.push(GreenThread {
            id: tid,
            java_obj: thread_obj,
            frames,
            status,
            last_return: None,
        });
        Ok(tid)
    }

    pub fn notify_monitor(&mut self, monitor: ObjRef, all: bool) {
        for t in &mut self.threads {
            if let ThreadStatus::Waiting { monitor: m, .. } = t.status {
                if m == monitor {
                    t.status = ThreadStatus::Runnable;
                    if !all {
                        break;
                    }
                }
            }
        }
    }
}

pub fn build_call_frame(
    class_file: Rc<ClassFile>,
    method_idx: usize,
    args: &[Value],
) -> Result<CallFrame, String> {
    let (max_stack, max_locals_raw) = {
        let method = &class_file.methods[method_idx];
        let code = method.code.as_ref().ok_or_else(|| {
            format!(
                "Method {}.{}{} has no Code attribute",
                class_file.this_class, method.name, method.descriptor
            )
        })?;
        (code.max_stack as usize, code.max_locals as usize)
    };
    let max_locals = max_locals_raw.max(args.len() * 2 + 2);
    let mut locals = vec![Value::Int(0); max_locals];
    let mut slot = 0;
    for &arg in args {
        if slot >= locals.len() {
            locals.resize(slot + 2, Value::Int(0));
        }
        locals[slot] = arg;
        slot += if arg.is_cat2() { 2 } else { 1 };
    }
    Ok(CallFrame {
        class_file,
        method_idx,
        pc: 0,
        locals,
        stack: Vec::with_capacity(max_stack),
        monitor: None,
    })
}

pub fn count_args(desc: &str, is_static: bool) -> Result<(Vec<JavaType>, JavaType), String> {
    let (mut params, ret) = parse_method_descriptor(desc)?;
    if !is_static {
        params.insert(0, JavaType::Ref);
    }
    Ok((params, ret))
}
