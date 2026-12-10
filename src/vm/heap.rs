use std::collections::{HashMap, VecDeque};
use std::path::PathBuf;
use std::time::Instant;

use crate::graphics::{FontSpec, GraphicsState, Surface};
use crate::m3g::{
    M3gAppearance, M3gBackground, M3gCamera, M3gGroup, M3gIndexBuffer, M3gLight, M3gMaterial,
    M3gMesh, M3gPolygonMode, M3gVertexArray, M3gVertexBuffer, Mat4,
};
use crate::vm::value::{ObjRef, Value};

#[derive(Debug, Clone)]
pub enum GraphicsTarget {
    Screen,
    Image(ObjRef),
}

#[derive(Debug, Clone)]
pub struct ListItem {
    pub text: String,
    pub image: Option<ObjRef>,
    pub selected: bool,
}

#[derive(Debug, Clone)]
pub enum DisplayableKind {
    Canvas {
        game_buffer: Option<ObjRef>,
        suppress_key_events: bool,
    },
    List {
        list_type: i32,
        items: Vec<ListItem>,
        selected_index: usize,
        select_command: Option<ObjRef>,
    },
    Form {
        items: Vec<ObjRef>,
        scroll_y: i32,
    },
    Alert {
        text: String,
        alert_type: i32,
        timeout: i32,
        image: Option<ObjRef>,
    },
    TextBox {
        text: String,
        max_size: i32,
        constraints: i32,
    },
}

#[derive(Debug, Clone)]
pub struct DisplayableData {
    pub title: Option<String>,
    pub ticker: Option<ObjRef>,
    pub commands: Vec<ObjRef>,
    pub command_listener: Option<ObjRef>,
    pub full_screen: bool,
    pub kind: DisplayableKind,
}

#[derive(Debug, Clone)]
pub enum ItemKind {
    StringItem { text: String },
    ImageItem { image: Option<ObjRef>, alt_text: String },
    TextField { text: String, max_size: i32, constraints: i32 },
    Gauge { max_value: i32, value: i32, interactive: bool },
    ChoiceGroup { choice_type: i32, items: Vec<ListItem>, selected_index: usize },
}

#[derive(Debug, Clone)]
pub struct ItemData {
    pub label: String,
    pub kind: ItemKind,
}

#[derive(Debug, Clone)]
pub struct SpriteData {
    pub image: ObjRef,
    pub frame_w: i32,
    pub frame_h: i32,
    pub x: i32,
    pub y: i32,
    pub visible: bool,
    pub frame_seq: Vec<i32>,
    pub seq_index: usize,
    pub ref_x: i32,
    pub ref_y: i32,
    pub transform: i32,
    pub coll_x: i32,
    pub coll_y: i32,
    pub coll_w: i32,
    pub coll_h: i32,
}

#[derive(Debug, Clone)]
pub struct TiledLayerData {
    pub image: ObjRef,
    pub cols: usize,
    pub rows: usize,
    pub tile_w: i32,
    pub tile_h: i32,
    pub x: i32,
    pub y: i32,
    pub visible: bool,
    pub cells: Vec<i32>,
    pub animated_tiles: Vec<i32>,
}

#[derive(Debug, Clone)]
pub enum NativeData {
    None,
    String(Vec<u16>),
    StringBuffer(Vec<u16>),
    ClassObject(String),
    Vector(Vec<Option<ObjRef>>),
    Hashtable(Vec<(ObjRef, ObjRef)>),
    Enumeration {
        items: Vec<Option<ObjRef>>,
        pos: usize,
    },
    Random {
        seed: u64,
    },
    Date(i64),
    Calendar(i64),
    ByteArrayInputStream {
        data: Vec<u8>,
        pos: usize,
        mark: usize,
    },
    ByteArrayOutputStream {
        data: Vec<u8>,
    },
    DataInputStream {
        inner: ObjRef,
    },
    DataOutputStream {
        inner: ObjRef,
    },
    InputStreamReader {
        inner: ObjRef,
    },
    PrintStream {
        is_err: bool,
    },
    Thread {
        thread_id: Option<usize>,
        target: Option<ObjRef>,
        name: String,
        priority: i32,
    },
    Image(Surface),
    Graphics {
        target: GraphicsTarget,
        state: GraphicsState,
    },
    Font(FontSpec),
    Command {
        label: String,
        long_label: Option<String>,
        command_type: i32,
        priority: i32,
    },
    Ticker(String),
    Displayable(DisplayableData),
    Item(ItemData),
    RecordStore {
        name: String,
        closed: bool,
    },
    RecordEnumeration {
        store_name: String,
        ids: Vec<i32>,
        pos: usize,
    },
    Sprite(SpriteData),
    TiledLayer(TiledLayerData),
    LayerManager {
        layers: Vec<ObjRef>,
        view_x: i32,
        view_y: i32,
        view_w: i32,
        view_h: i32,
    },
    Player {
        content_type: String,
        data: Option<Vec<u8>>,
        state: i32,
        loop_count: i32,
        media_time: i64,
        volume: i32,
    },
    DirectGraphics {
        graphics_ref: ObjRef,
    },
    Timer {
        tasks: Vec<(ObjRef, Instant, Option<u64>)>,
        cancelled: bool,
    },
    // JSR-184 M3G 3D Objects
    M3gTransform(Mat4),
    M3gVertexArray(M3gVertexArray),
    M3gVertexBuffer(M3gVertexBuffer),
    M3gIndexBuffer(M3gIndexBuffer),
    M3gMaterial(M3gMaterial),
    M3gPolygonMode(M3gPolygonMode),
    M3gTexture2D {
        image: ObjRef,
        blending: i32,
    },
    M3gImage2D {
        format: i32,
        surface: Surface,
    },
    M3gAppearance(M3gAppearance),
    M3gMesh(M3gMesh),
    M3gCamera(M3gCamera),
    M3gLight(M3gLight),
    M3gBackground(M3gBackground),
    M3gGroup(M3gGroup),
    // Mascot Capsule Micro3D v3
    MascotAffineTrans(Mat4),
    MascotVector3D([i32; 3]),
    MascotTexture(Surface),
    MascotFigureLayout {
        trans: Mat4,
        center_x: i32,
        center_y: i32,
        scale_x: i32,
        scale_y: i32,
        near: f32,
        far: f32,
        fov_deg: f32,
    },
    // JSR-75 FileConnection
    FileConnection {
        url: String,
        host_path: PathBuf,
        closed: bool,
    },
    // Vendor audio / sound (Nokia Sound, Samsung AudioClip, Siemens Melody)
    VendorSound {
        data: Vec<u8>,
        content_type: String,
        tone_freq: Option<f32>,
        tone_dur_ms: i32,
        gain: i32,
    },
}

impl NativeData {
    fn trace_refs(&self, out: &mut Vec<ObjRef>) {
        match self {
            NativeData::Vector(v) => {
                for r in v.iter().flatten() {
                    out.push(*r);
                }
            }
            NativeData::Hashtable(v) => {
                for &(k, val) in v {
                    out.push(k);
                    out.push(val);
                }
            }
            NativeData::Enumeration { items, .. } => {
                for r in items.iter().flatten() {
                    out.push(*r);
                }
            }
            NativeData::DataInputStream { inner }
            | NativeData::DataOutputStream { inner }
            | NativeData::InputStreamReader { inner } => out.push(*inner),
            NativeData::Thread { target: Some(t), .. } => out.push(*t),
            NativeData::Graphics {
                target: GraphicsTarget::Image(r),
                ..
            } => out.push(*r),
            NativeData::Displayable(d) => {
                if let Some(t) = d.ticker {
                    out.push(t);
                }
                out.extend_from_slice(&d.commands);
                if let Some(l) = d.command_listener {
                    out.push(l);
                }
                match &d.kind {
                    DisplayableKind::Canvas { game_buffer: Some(g), .. } => out.push(*g),
                    DisplayableKind::List {
                        items,
                        select_command,
                        ..
                    } => {
                        for it in items {
                            if let Some(img) = it.image {
                                out.push(img);
                            }
                        }
                        if let Some(c) = select_command {
                            out.push(*c);
                        }
                    }
                    DisplayableKind::Form { items, .. } => out.extend_from_slice(items),
                    DisplayableKind::Alert { image: Some(img), .. } => out.push(*img),
                    _ => {}
                }
            }
            NativeData::Item(it) => match &it.kind {
                ItemKind::ImageItem { image: Some(img), .. } => out.push(*img),
                ItemKind::ChoiceGroup { items, .. } => {
                    for li in items {
                        if let Some(img) = li.image {
                            out.push(img);
                        }
                    }
                }
                _ => {}
            },
            NativeData::Sprite(s) => out.push(s.image),
            NativeData::TiledLayer(t) => out.push(t.image),
            NativeData::LayerManager { layers, .. } => out.extend_from_slice(layers),
            NativeData::DirectGraphics { graphics_ref } => out.push(*graphics_ref),
            NativeData::Timer { tasks, .. } => {
                for (t, _, _) in tasks {
                    out.push(*t);
                }
            }
            NativeData::M3gVertexBuffer(vb) => {
                if let Some(r) = vb.positions {
                    out.push(r);
                }
                if let Some(r) = vb.normals {
                    out.push(r);
                }
                if let Some(r) = vb.colors {
                    out.push(r);
                }
                if let Some((r, _, _)) = vb.texcoords {
                    out.push(r);
                }
            }
            NativeData::M3gTexture2D { image, .. } => out.push(*image),
            NativeData::M3gAppearance(a) => {
                if let Some(r) = a.material {
                    out.push(r);
                }
                if let Some(r) = a.polygon_mode {
                    out.push(r);
                }
                if let Some(r) = a.texture {
                    out.push(r);
                }
            }
            NativeData::M3gMesh(m) => {
                out.push(m.vertex_buffer);
                for &(ib, app) in &m.submeshes {
                    out.push(ib);
                    if let Some(a) = app {
                        out.push(a);
                    }
                }
            }
            NativeData::M3gBackground(bg) => {
                if let Some(img) = bg.image {
                    out.push(img);
                }
            }
            NativeData::M3gGroup(g) => {
                out.extend_from_slice(&g.children);
                if let Some(bg) = g.background {
                    out.push(bg);
                }
                if let Some(cam) = g.active_camera {
                    out.push(cam);
                }
            }
            _ => {}
        }
    }
}

#[derive(Debug, Clone)]
pub enum ArrayData {
    Bool(Vec<bool>),
    Byte(Vec<i8>),
    Char(Vec<u16>),
    Short(Vec<i16>),
    Int(Vec<i32>),
    Long(Vec<i64>),
    Float(Vec<f32>),
    Double(Vec<f64>),
    Ref(Vec<Option<ObjRef>>),
}

impl ArrayData {
    pub fn len(&self) -> usize {
        match self {
            ArrayData::Bool(v) => v.len(),
            ArrayData::Byte(v) => v.len(),
            ArrayData::Char(v) => v.len(),
            ArrayData::Short(v) => v.len(),
            ArrayData::Int(v) => v.len(),
            ArrayData::Long(v) => v.len(),
            ArrayData::Float(v) => v.len(),
            ArrayData::Double(v) => v.len(),
            ArrayData::Ref(v) => v.len(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct ObjectInstance {
    pub class_name: String,
    pub fields: HashMap<String, Value>,
    pub native: NativeData,
}

#[derive(Debug, Clone)]
pub struct ArrayInstance {
    pub class_name: String,
    pub data: ArrayData,
}

#[derive(Debug, Clone)]
pub enum HeapEntry {
    Object(ObjectInstance),
    Array(ArrayInstance),
}

impl HeapEntry {
    pub fn class_name(&self) -> &str {
        match self {
            HeapEntry::Object(o) => &o.class_name,
            HeapEntry::Array(a) => &a.class_name,
        }
    }

    fn trace_refs(&self, out: &mut Vec<ObjRef>) {
        match self {
            HeapEntry::Object(o) => {
                for val in o.fields.values() {
                    if let Value::Ref(Some(r)) = *val {
                        out.push(r);
                    }
                }
                o.native.trace_refs(out);
            }
            HeapEntry::Array(a) => {
                if let ArrayData::Ref(v) = &a.data {
                    for r in v.iter().flatten() {
                        out.push(*r);
                    }
                }
            }
        }
    }
}

pub struct Heap {
    entries: Vec<Option<HeapEntry>>,
    free_list: Vec<ObjRef>,
    string_intern: HashMap<String, ObjRef>,
    pub live_count: usize,
    pub alloc_since_gc: usize,
    pub gc_runs: u64,
    pub gc_reclaimed: u64,
}

impl Heap {
    pub fn new() -> Self {
        Self {
            // Slot 0 is permanently reserved (never handed out)
            entries: vec![None],
            free_list: Vec::new(),
            string_intern: HashMap::new(),
            live_count: 0,
            alloc_since_gc: 0,
            gc_runs: 0,
            gc_reclaimed: 0,
        }
    }

    fn alloc_entry(&mut self, entry: HeapEntry) -> ObjRef {
        self.live_count += 1;
        self.alloc_since_gc += 1;
        if let Some(slot) = self.free_list.pop() {
            self.entries[slot] = Some(entry);
            slot
        } else {
            let id = self.entries.len();
            self.entries.push(Some(entry));
            id
        }
    }

    pub fn alloc_object(&mut self, class_name: String, native: NativeData) -> ObjRef {
        self.alloc_entry(HeapEntry::Object(ObjectInstance {
            class_name,
            fields: HashMap::new(),
            native,
        }))
    }

    pub fn alloc_array(&mut self, class_name: String, data: ArrayData) -> ObjRef {
        self.alloc_entry(HeapEntry::Array(ArrayInstance { class_name, data }))
    }

    pub fn alloc_string(&mut self, s: &str) -> ObjRef {
        let units: Vec<u16> = s.encode_utf16().collect();
        self.alloc_object("java/lang/String".to_string(), NativeData::String(units))
    }

    pub fn alloc_string_utf16(&mut self, units: Vec<u16>) -> ObjRef {
        self.alloc_object("java/lang/String".to_string(), NativeData::String(units))
    }

    pub fn intern_string(&mut self, s: &str) -> ObjRef {
        if let Some(&r) = self.string_intern.get(s) {
            if self.entries.get(r).and_then(|e| e.as_ref()).is_some() {
                return r;
            }
        }
        let r = self.alloc_string(s);
        self.string_intern.insert(s.to_string(), r);
        r
    }

    pub fn interned_roots(&self, out: &mut Vec<ObjRef>) {
        out.extend(self.string_intern.values().copied());
    }

    pub fn get(&self, id: ObjRef) -> Option<&HeapEntry> {
        self.entries.get(id)?.as_ref()
    }

    pub fn get_mut(&mut self, id: ObjRef) -> Option<&mut HeapEntry> {
        self.entries.get_mut(id)?.as_mut()
    }

    pub fn get_obj(&self, id: ObjRef) -> Option<&ObjectInstance> {
        match self.get(id)? {
            HeapEntry::Object(o) => Some(o),
            _ => None,
        }
    }

    pub fn get_obj_mut(&mut self, id: ObjRef) -> Option<&mut ObjectInstance> {
        match self.get_mut(id)? {
            HeapEntry::Object(o) => Some(o),
            _ => None,
        }
    }

    pub fn get_array(&self, id: ObjRef) -> Option<&ArrayInstance> {
        match self.get(id)? {
            HeapEntry::Array(a) => Some(a),
            _ => None,
        }
    }

    pub fn get_array_mut(&mut self, id: ObjRef) -> Option<&mut ArrayInstance> {
        match self.get_mut(id)? {
            HeapEntry::Array(a) => Some(a),
            _ => None,
        }
    }

    pub fn get_string(&self, id: ObjRef) -> Option<String> {
        match &self.get_obj(id)?.native {
            NativeData::String(units) => Some(String::from_utf16_lossy(units)),
            NativeData::StringBuffer(units) => Some(String::from_utf16_lossy(units)),
            _ => None,
        }
    }

    pub fn get_string_utf16(&self, id: ObjRef) -> Option<&[u16]> {
        match &self.get_obj(id)?.native {
            NativeData::String(units) => Some(units.as_slice()),
            NativeData::StringBuffer(units) => Some(units.as_slice()),
            _ => None,
        }
    }

    pub fn clone_entry(&mut self, id: ObjRef) -> Option<ObjRef> {
        let cloned = self.get(id)?.clone();
        Some(self.alloc_entry(cloned))
    }

    pub fn object_count(&self) -> usize {
        self.live_count
    }

    /// Mark-and-sweep garbage collector. Returns the number of reclaimed objects.
    pub fn collect_garbage(&mut self, roots: &[ObjRef]) -> usize {
        let cap = self.entries.len();
        let mut marked = vec![false; cap];
        let mut queue = VecDeque::with_capacity(roots.len() + 64);

        for &r in roots {
            if r > 0 && r < cap && !marked[r] && self.entries[r].is_some() {
                marked[r] = true;
                queue.push_back(r);
            }
        }
        // Keep interned strings alive
        for &r in self.string_intern.values() {
            if r > 0 && r < cap && !marked[r] && self.entries[r].is_some() {
                marked[r] = true;
                queue.push_back(r);
            }
        }

        let mut children = Vec::with_capacity(32);
        while let Some(id) = queue.pop_front() {
            if let Some(entry) = &self.entries[id] {
                children.clear();
                entry.trace_refs(&mut children);
                for &child in &children {
                    if child > 0 && child < cap && !marked[child] && self.entries[child].is_some() {
                        marked[child] = true;
                        queue.push_back(child);
                    }
                }
            }
        }

        let mut reclaimed = 0usize;
        for id in 1..cap {
            if !marked[id] && self.entries[id].is_some() {
                self.entries[id] = None;
                self.free_list.push(id);
                reclaimed += 1;
            }
        }

        self.live_count = self.live_count.saturating_sub(reclaimed);
        self.alloc_since_gc = 0;
        self.gc_runs += 1;
        self.gc_reclaimed += reclaimed as u64;
        reclaimed
    }
}
