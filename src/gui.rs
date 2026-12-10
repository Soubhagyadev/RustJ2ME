use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant};

use eframe::egui;

use crate::graphics::Surface;
use crate::jar::JarPackage;
use crate::keypad;
use crate::vm::{EmulatorConfig, InputEvent, Vm};

enum PickerResult {
    File(Option<PathBuf>),
    Folder(Option<PathBuf>),
}

#[derive(Clone)]
struct LibraryEntry {
    path: PathBuf,
    title: String,
    vendor: String,
    midlet_class: String,
    icon_rgba: Option<(usize, usize, Vec<u8>)>,
}

pub struct GuiLaunchOptions {
    pub initial_jar: Option<PathBuf>,
    pub midlet_override: Option<String>,
    pub width: usize,
    pub height: usize,
    pub scale: f32,
    pub trace_natives: bool,
}

pub fn run_gui(opts: GuiLaunchOptions) -> Result<(), String> {
    let mut native_options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("RustJ2ME — J2ME Phone Emulator")
            .with_inner_size([1080.0, 860.0])
            .with_min_inner_size([740.0, 660.0])
            .with_drag_and_drop(true),
        ..Default::default()
    };

    // winit 0.30 implements OS drag-and-drop (DroppedFile/HoveredFile) on Windows, macOS,
    // and Linux X11/XWayland, but not yet on native Wayland. Prefer X11/XWayland on Linux
    // whenever DISPLAY is present so drag-and-drop works out of the box (unless opted out).
    #[cfg(target_os = "linux")]
    {
        let has_x11 = std::env::var("DISPLAY")
            .map(|v| !v.is_empty())
            .unwrap_or(false);
        let force_wayland = std::env::var("RUSTJ2ME_WAYLAND")
            .map(|v| v == "1" || v.eq_ignore_ascii_case("true"))
            .unwrap_or(false);
        if has_x11 && !force_wayland {
            native_options.event_loop_builder = Some(Box::new(|builder| {
                use winit::platform::x11::EventLoopBuilderExtX11;
                builder.with_x11();
            }));
        }
    }

    eframe::run_native(
        "RustJ2ME",
        native_options,
        Box::new(move |_cc| Ok(Box::new(EmulatorApp::new(opts)))),
    )
    .map_err(|e| format!("Failed to start GUI window: {e}"))
}

struct EmulatorApp {
    vm: Option<Vm>,
    loaded_jar_path: Option<PathBuf>,
    midlet_override: Option<String>,
    screen_w: usize,
    screen_h: usize,
    scale: f32,
    trace_natives: bool,
    paused: bool,
    muted: bool,
    volume: u8,
    show_inspector: bool,
    status_msg: String,

    // Library / native system file & folder picker
    scan_dir: PathBuf,
    recent_paths: Vec<PathBuf>,
    library: Vec<LibraryEntry>,
    icon_textures: HashMap<PathBuf, egui::TextureHandle>,
    picker_rx: Option<Receiver<PickerResult>>,

    // Rendering & input state
    lcd_texture: Option<egui::TextureHandle>,
    rgba_scratch: Vec<u8>,
    held_phys_keys: HashSet<egui::Key>,
    held_j2me_codes: HashSet<i32>,
    pointer_down: bool,

    // FPS tracking
    last_frame: Instant,
    fps_smooth: f32,
}

impl EmulatorApp {
    fn new(opts: GuiLaunchOptions) -> Self {
        let default_dir = if Path::new("examples").is_dir() {
            PathBuf::from("examples")
        } else {
            std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."))
        };
        let mut app = Self {
            vm: None,
            loaded_jar_path: None,
            midlet_override: opts.midlet_override,
            screen_w: opts.width,
            screen_h: opts.height,
            scale: opts.scale.clamp(1.0, 3.0),
            trace_natives: opts.trace_natives,
            paused: false,
            muted: false,
            volume: 75,
            show_inspector: true,
            status_msg: "Click 'Open JAR...' or drag & drop any .jar / .jad game onto the window."
                .into(),
            scan_dir: default_dir,
            recent_paths: Vec::new(),
            library: Vec::new(),
            icon_textures: HashMap::new(),
            picker_rx: None,
            lcd_texture: None,
            rgba_scratch: Vec::new(),
            held_phys_keys: HashSet::new(),
            held_j2me_codes: HashSet::new(),
            pointer_down: false,
            last_frame: Instant::now(),
            fps_smooth: 60.0,
        };
        app.refresh_library();
        if let Some(jar_path) = opts.initial_jar {
            app.remember_and_launch(jar_path);
        }
        app
    }

    fn build_library_entry(path: PathBuf) -> Option<LibraryEntry> {
        let pkg = JarPackage::from_file(&path).ok()?;
        let title = pkg.suite_name();
        let vendor = pkg
            .manifest
            .get("MIDlet-Vendor")
            .cloned()
            .unwrap_or_default();
        let midlet_class = pkg
            .midlets
            .first()
            .map(|m| m.class_name.replace('/', "."))
            .unwrap_or_else(|| "(No MIDlet-1)".into());
        let icon_rgba = extract_jar_icon(&pkg);
        Some(LibraryEntry {
            path,
            title,
            vendor,
            midlet_class,
            icon_rgba,
        })
    }

    fn refresh_library(&mut self) {
        self.library.clear();
        let mut seen = HashSet::new();

        // Always keep recently opened JARs at the top
        for p in &self.recent_paths {
            let canon = p.canonicalize().unwrap_or_else(|_| p.clone());
            if seen.insert(canon) {
                if let Some(entry) = Self::build_library_entry(p.clone()) {
                    self.library.push(entry);
                }
            }
        }

        // Scan active directory (and examples/ if present)
        let mut dirs = vec![self.scan_dir.clone()];
        let examples_dir = PathBuf::from("examples");
        if examples_dir.is_dir() && self.scan_dir != examples_dir {
            dirs.push(examples_dir);
        }
        let mut scanned = Vec::new();
        for dir in dirs {
            let Ok(rd) = std::fs::read_dir(&dir) else {
                continue;
            };
            for entry in rd.flatten() {
                let p = entry.path();
                let ext = p
                    .extension()
                    .and_then(|e| e.to_str())
                    .map(|e| e.to_ascii_lowercase());
                if matches!(ext.as_deref(), Some("jar" | "jad")) {
                    let canon = p.canonicalize().unwrap_or_else(|_| p.clone());
                    if seen.insert(canon) {
                        if let Some(item) = Self::build_library_entry(p) {
                            scanned.push(item);
                        }
                    }
                }
            }
        }
        scanned.sort_by(|a, b| a.title.to_lowercase().cmp(&b.title.to_lowercase()));
        self.library.extend(scanned);
    }

    fn remember_and_launch(&mut self, path: PathBuf) {
        let canon = path.canonicalize().unwrap_or_else(|_| path.clone());
        self.recent_paths
            .retain(|p| p.canonicalize().unwrap_or_else(|_| p.clone()) != canon);
        self.recent_paths.insert(0, path.clone());
        self.refresh_library();
        self.launch_jar(path);
    }

    fn launch_jar_bytes(&mut self, name: String, bytes: &[u8]) {
        match JarPackage::from_bytes(bytes) {
            Ok(pkg) => self.start_loaded_package(pkg, None),
            Err(e) => {
                self.status_msg = format!("Failed to load {name}: {e}");
            }
        }
    }

    fn launch_jar(&mut self, path: PathBuf) {
        match JarPackage::from_file(&path) {
            Ok(pkg) => self.start_loaded_package(pkg, Some(path)),
            Err(e) => {
                self.status_msg = format!("Failed to load JAR: {e}");
            }
        }
    }

    fn start_loaded_package(&mut self, pkg: JarPackage, path: Option<PathBuf>) {
        let name = pkg.suite_name();
        let cfg = EmulatorConfig {
            screen_width: self.screen_w,
            screen_height: self.screen_h,
            rms_in_memory: false,
            trace_natives: self.trace_natives,
            enable_audio: true,
        };
        match Vm::new(pkg, cfg) {
            Ok(mut vm) => {
                vm.audio.set_muted(self.muted);
                vm.audio.set_master_volume(self.volume);
                match vm.start_midlet(self.midlet_override.as_deref()) {
                    Ok(()) => {
                        self.status_msg = format!("Running {name}");
                        self.vm = Some(vm);
                        self.loaded_jar_path = path;
                        self.paused = false;
                        self.lcd_texture = None;
                        self.held_j2me_codes.clear();
                    }
                    Err(e) => {
                        self.status_msg = format!("Failed to start MIDlet: {e}");
                    }
                }
            }
            Err(e) => {
                self.status_msg = format!("VM init error: {e}");
            }
        }
    }

    fn restart_current(&mut self) {
        if let Some(p) = self.loaded_jar_path.clone() {
            self.launch_jar(p);
        }
    }

    fn open_file_picker(&mut self, ctx: &egui::Context) {
        if self.picker_rx.is_some() {
            return;
        }
        let start_dir = self.scan_dir.clone();
        let (tx, rx) = mpsc::channel();
        let ctx_clone = ctx.clone();
        self.picker_rx = Some(rx);
        self.status_msg = "Opening system file picker...".into();
        std::thread::spawn(move || {
            let chosen = run_async_dialog(async move {
                let mut dialog = rfd::AsyncFileDialog::new()
                    .set_title("Open J2ME JAR / JAD File")
                    .add_filter("J2ME Games & Apps", &["jar", "jad", "JAR", "JAD"])
                    .add_filter("All Files", &["*"]);
                if start_dir.is_dir() {
                    dialog = dialog.set_directory(&start_dir);
                }
                dialog.pick_file().await.map(|h| h.path().to_path_buf())
            });
            let _ = tx.send(PickerResult::File(chosen));
            ctx_clone.request_repaint();
        });
    }

    fn open_folder_picker(&mut self, ctx: &egui::Context) {
        if self.picker_rx.is_some() {
            return;
        }
        let start_dir = self.scan_dir.clone();
        let (tx, rx) = mpsc::channel();
        let ctx_clone = ctx.clone();
        self.picker_rx = Some(rx);
        self.status_msg = "Opening system folder browser...".into();
        std::thread::spawn(move || {
            let chosen = run_async_dialog(async move {
                let mut dialog =
                    rfd::AsyncFileDialog::new().set_title("Select Folder with J2ME Games");
                if start_dir.is_dir() {
                    dialog = dialog.set_directory(&start_dir);
                }
                dialog.pick_folder().await.map(|h| h.path().to_path_buf())
            });
            let _ = tx.send(PickerResult::Folder(chosen));
            ctx_clone.request_repaint();
        });
    }

    fn poll_picker(&mut self) {
        let Some(rx) = &self.picker_rx else { return };
        match rx.try_recv() {
            Ok(PickerResult::File(Some(path))) => {
                self.picker_rx = None;
                if let Some(parent) = path.parent() {
                    self.scan_dir = parent.to_path_buf();
                }
                self.remember_and_launch(path);
            }
            Ok(PickerResult::File(None)) => {
                self.picker_rx = None;
                self.status_msg = "File selection cancelled.".into();
            }
            Ok(PickerResult::Folder(Some(dir))) => {
                self.picker_rx = None;
                self.scan_dir = dir;
                self.refresh_library();
                self.status_msg = format!(
                    "Loaded {} J2ME app(s) from {}",
                    self.library.len(),
                    self.scan_dir.display()
                );
            }
            Ok(PickerResult::Folder(None)) => {
                self.picker_rx = None;
                self.status_msg = "Folder selection cancelled.".into();
            }
            Err(mpsc::TryRecvError::Empty) => {}
            Err(mpsc::TryRecvError::Disconnected) => {
                self.picker_rx = None;
            }
        }
    }

    fn sync_keyboard(&mut self, ctx: &egui::Context) {
        if ctx.wants_keyboard_input() || self.vm.is_none() || self.paused {
            return;
        }
        let bindings: &[(egui::Key, i32)] = &[
            (egui::Key::ArrowUp, keypad::KEY_UP),
            (egui::Key::W, keypad::KEY_UP),
            (egui::Key::ArrowDown, keypad::KEY_DOWN),
            (egui::Key::S, keypad::KEY_DOWN),
            (egui::Key::ArrowLeft, keypad::KEY_LEFT),
            (egui::Key::A, keypad::KEY_LEFT),
            (egui::Key::ArrowRight, keypad::KEY_RIGHT),
            (egui::Key::D, keypad::KEY_RIGHT),
            (egui::Key::Enter, keypad::KEY_FIRE),
            (egui::Key::Space, keypad::KEY_FIRE),
            (egui::Key::Z, keypad::KEY_FIRE),
            (egui::Key::Q, keypad::KEY_SOFT_LEFT),
            (egui::Key::F1, keypad::KEY_SOFT_LEFT),
            (egui::Key::E, keypad::KEY_SOFT_RIGHT),
            (egui::Key::F2, keypad::KEY_SOFT_RIGHT),
            (egui::Key::Backspace, keypad::KEY_CLEAR),
            (egui::Key::Delete, keypad::KEY_CLEAR),
            (egui::Key::Num0, keypad::KEY_NUM0),
            (egui::Key::Num1, keypad::KEY_NUM1),
            (egui::Key::Num2, keypad::KEY_NUM2),
            (egui::Key::Num3, keypad::KEY_NUM3),
            (egui::Key::Num4, keypad::KEY_NUM4),
            (egui::Key::Num5, keypad::KEY_NUM5),
            (egui::Key::Num6, keypad::KEY_NUM6),
            (egui::Key::Num7, keypad::KEY_NUM7),
            (egui::Key::Num8, keypad::KEY_NUM8),
            (egui::Key::Num9, keypad::KEY_NUM9),
            (egui::Key::Minus, keypad::KEY_STAR),
            (egui::Key::Equals, keypad::KEY_POUND),
            (egui::Key::Slash, keypad::KEY_POUND),
        ];

        ctx.input(|input| {
            for &(ekey, jcode) in bindings {
                let is_down = input.key_down(ekey);
                let was_down = self.held_phys_keys.contains(&ekey);
                if is_down && !was_down {
                    self.held_phys_keys.insert(ekey);
                    self.held_j2me_codes.insert(jcode);
                    if let Some(vm) = &mut self.vm {
                        vm.enqueue_key_pressed(jcode);
                    }
                } else if !is_down && was_down {
                    self.held_phys_keys.remove(&ekey);
                    self.held_j2me_codes.remove(&jcode);
                    if let Some(vm) = &mut self.vm {
                        vm.enqueue_key_released(jcode);
                    }
                }
            }
        });
    }

    fn update_lcd_texture(&mut self, ctx: &egui::Context) {
        let Some(vm) = &self.vm else { return };
        let w = vm.screen.width;
        let h = vm.screen.height;
        self.rgba_scratch.resize(w * h * 4, 255);
        for (i, &argb) in vm.screen.pixels.iter().enumerate() {
            self.rgba_scratch[i * 4] = ((argb >> 16) & 0xFF) as u8;
            self.rgba_scratch[i * 4 + 1] = ((argb >> 8) & 0xFF) as u8;
            self.rgba_scratch[i * 4 + 2] = (argb & 0xFF) as u8;
            self.rgba_scratch[i * 4 + 3] = 255;
        }
        let color_img = egui::ColorImage::from_rgba_unmultiplied([w, h], &self.rgba_scratch);
        match &mut self.lcd_texture {
            Some(tex) => tex.set(color_img, egui::TextureOptions::NEAREST),
            None => {
                self.lcd_texture =
                    Some(ctx.load_texture("j2me-lcd", color_img, egui::TextureOptions::NEAREST));
            }
        }
    }

    fn ensure_icon_texture(
        &mut self,
        ctx: &egui::Context,
        entry: &LibraryEntry,
    ) -> Option<egui::TextureId> {
        if let Some(tex) = self.icon_textures.get(&entry.path) {
            return Some(tex.id());
        }
        let (w, h, rgba) = entry.icon_rgba.as_ref()?;
        let img = egui::ColorImage::from_rgba_unmultiplied([*w, *h], rgba);
        let tex = ctx.load_texture(
            format!("icon_{}", entry.path.display()),
            img,
            egui::TextureOptions::LINEAR,
        );
        let id = tex.id();
        self.icon_textures.insert(entry.path.clone(), tex);
        Some(id)
    }

    fn phone_key_button(
        &mut self,
        ui: &mut egui::Ui,
        primary: &str,
        sub: &str,
        key_code: i32,
        size: egui::Vec2,
        accent: Option<egui::Color32>,
    ) {
        let active = self.held_j2me_codes.contains(&key_code);
        let (rect, resp) = ui.allocate_exact_size(size, egui::Sense::click_and_drag());
        let hovered = resp.hovered();

        let bg = if active {
            egui::Color32::from_rgb(37, 99, 235)
        } else if hovered {
            egui::Color32::from_rgb(45, 58, 79)
        } else if let Some(acc) = accent {
            acc
        } else {
            egui::Color32::from_rgb(28, 37, 54)
        };
        let border = if active {
            egui::Color32::from_rgb(96, 165, 250)
        } else if hovered {
            egui::Color32::from_rgb(100, 116, 139)
        } else {
            egui::Color32::from_rgb(56, 70, 92)
        };

        let p = ui.painter();
        p.rect(
            rect,
            8.0,
            bg,
            egui::Stroke::new(1.2_f32, border),
            egui::StrokeKind::Inside,
        );

        if sub.is_empty() {
            p.text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                primary,
                egui::FontId::proportional(14.0),
                egui::Color32::WHITE,
            );
        } else {
            p.text(
                egui::pos2(rect.center().x, rect.center().y - 6.0),
                egui::Align2::CENTER_CENTER,
                primary,
                egui::FontId::proportional(15.0),
                egui::Color32::WHITE,
            );
            p.text(
                egui::pos2(rect.center().x, rect.center().y + 9.0),
                egui::Align2::CENTER_CENTER,
                sub,
                egui::FontId::proportional(10.0),
                egui::Color32::from_rgb(148, 163, 184),
            );
        }

        if resp.is_pointer_button_down_on() {
            if self.held_j2me_codes.insert(key_code) {
                if let Some(vm) = &mut self.vm {
                    vm.enqueue_key_pressed(key_code);
                }
            }
        } else if resp.clicked() {
            if let Some(vm) = &mut self.vm {
                if self.held_j2me_codes.remove(&key_code) {
                    vm.enqueue_key_released(key_code);
                } else {
                    vm.enqueue_key_pressed(key_code);
                    vm.enqueue_key_released(key_code);
                }
            }
        } else if !resp.is_pointer_button_down_on() && resp.drag_stopped() {
            if self.held_j2me_codes.remove(&key_code) {
                if let Some(vm) = &mut self.vm {
                    vm.enqueue_key_released(key_code);
                }
            }
        }
    }

    fn render_phone_keypad(&mut self, ui: &mut egui::Ui, keypad_w: f32) {
        let gap = 6.0;

        // Softkeys + 4-way D-Pad + T9 numeric keypad in a full-width 3-column phone grid
        egui::Frame::NONE
            .fill(egui::Color32::from_rgb(20, 28, 44))
            .stroke(egui::Stroke::new(1.0_f32, egui::Color32::from_rgb(45, 58, 80)))
            .corner_radius(12.0)
            .inner_margin(8.0)
            .show(ui, |ui| {
                let inner_w = (keypad_w - 16.0).max(200.0);
                let cell_w = (inner_w - gap * 2.0) / 3.0;
                let soft_sz = egui::vec2(cell_w, 32.0);
                let dpad_sz = egui::vec2(cell_w, 32.0);

                egui::Grid::new("dpad_grid")
                    .spacing(egui::vec2(gap, gap))
                    .show(ui, |ui| {
                        // Row 1: Left Softkey | UP | Right Softkey
                        self.phone_key_button(
                            ui,
                            "SOFT 1",
                            "",
                            keypad::KEY_SOFT_LEFT,
                            soft_sz,
                            Some(egui::Color32::from_rgb(22, 62, 52)),
                        );
                        self.phone_key_button(
                            ui,
                            "UP",
                            "",
                            keypad::KEY_UP,
                            dpad_sz,
                            Some(egui::Color32::from_rgb(38, 49, 70)),
                        );
                        self.phone_key_button(
                            ui,
                            "SOFT 2",
                            "",
                            keypad::KEY_SOFT_RIGHT,
                            soft_sz,
                            Some(egui::Color32::from_rgb(76, 32, 42)),
                        );
                        ui.end_row();

                        // Row 2: LEFT | OK | RIGHT
                        self.phone_key_button(
                            ui,
                            "<",
                            "",
                            keypad::KEY_LEFT,
                            dpad_sz,
                            Some(egui::Color32::from_rgb(38, 49, 70)),
                        );
                        self.phone_key_button(
                            ui,
                            "OK",
                            "",
                            keypad::KEY_FIRE,
                            dpad_sz,
                            Some(egui::Color32::from_rgb(29, 78, 216)),
                        );
                        self.phone_key_button(
                            ui,
                            ">",
                            "",
                            keypad::KEY_RIGHT,
                            dpad_sz,
                            Some(egui::Color32::from_rgb(38, 49, 70)),
                        );
                        ui.end_row();

                        // Row 3: CALL/MENU | DOWN | CLEAR
                        self.phone_key_button(
                            ui,
                            "MENU",
                            "",
                            keypad::KEY_SOFT_LEFT,
                            soft_sz,
                            Some(egui::Color32::from_rgb(24, 34, 50)),
                        );
                        self.phone_key_button(
                            ui,
                            "DN",
                            "",
                            keypad::KEY_DOWN,
                            dpad_sz,
                            Some(egui::Color32::from_rgb(38, 49, 70)),
                        );
                        self.phone_key_button(
                            ui,
                            "CLR",
                            "",
                            keypad::KEY_CLEAR,
                            soft_sz,
                            Some(egui::Color32::from_rgb(24, 34, 50)),
                        );
                        ui.end_row();
                    });

                ui.add_space(8.0);
                ui.separator();
                ui.add_space(6.0);

                // Classic 3x4 T9 Numeric Phone Keypad Grid
                let num_sz = egui::vec2(cell_w, 36.0);
                let rows = [
                    [
                        ("1", ".,!", keypad::KEY_NUM1),
                        ("2", "ABC", keypad::KEY_NUM2),
                        ("3", "DEF", keypad::KEY_NUM3),
                    ],
                    [
                        ("4", "GHI", keypad::KEY_NUM4),
                        ("5", "JKL", keypad::KEY_NUM5),
                        ("6", "MNO", keypad::KEY_NUM6),
                    ],
                    [
                        ("7", "PQRS", keypad::KEY_NUM7),
                        ("8", "TUV", keypad::KEY_NUM8),
                        ("9", "WXYZ", keypad::KEY_NUM9),
                    ],
                    [
                        ("*", "+", keypad::KEY_STAR),
                        ("0", "SPACE", keypad::KEY_NUM0),
                        ("#", "SHIFT", keypad::KEY_POUND),
                    ],
                ];

                egui::Grid::new("t9_keypad_grid")
                    .spacing(egui::vec2(gap, gap))
                    .show(ui, |ui| {
                        for row in rows {
                            for (digit, letters, code) in row {
                                self.phone_key_button(ui, digit, letters, code, num_sz, None);
                            }
                            ui.end_row();
                        }
                    });
            });
    }
}

impl eframe::App for EmulatorApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let now = Instant::now();
        let dt = now.duration_since(self.last_frame).as_secs_f32().max(0.0001);
        self.last_frame = now;
        self.fps_smooth = self.fps_smooth * 0.9 + (1.0 / dt) * 0.1;

        // Poll native file/folder picker results
        self.poll_picker();

        // Handle drag-and-drop .jar / .jad files (both path-based and bytes-based)
        let dropped: Vec<egui::DroppedFile> = ctx.input(|i| i.raw.dropped_files.clone());
        if let Some(file) = dropped.into_iter().next() {
            if let Some(path) = file.path {
                if let Some(parent) = path.parent() {
                    self.scan_dir = parent.to_path_buf();
                }
                self.remember_and_launch(path);
            } else if let Some(bytes) = file.bytes {
                self.launch_jar_bytes(file.name, &bytes);
            }
        }

        // Also support Ctrl+V / Cmd+V pasting a file path or file:// URI when not typing
        if !ctx.wants_keyboard_input() {
            let pasted: Option<String> = ctx.input(|i| {
                i.events.iter().find_map(|ev| match ev {
                    egui::Event::Paste(text) => Some(text.clone()),
                    _ => None,
                })
            });
            if let Some(raw) = pasted {
                let cleaned = raw
                    .lines()
                    .next()
                    .unwrap_or("")
                    .trim()
                    .trim_matches('"')
                    .trim_matches('\'');
                let decoded = cleaned.strip_prefix("file://").unwrap_or(cleaned);
                let p = PathBuf::from(decoded);
                if p.is_file() {
                    self.remember_and_launch(p);
                }
            }
        }

        // Physical keyboard -> J2ME keypad
        self.sync_keyboard(ctx);

        // Step VM
        if let Some(vm) = &mut self.vm {
            if !self.paused && !vm.midlet_destroyed {
                vm.tick(30_000);
            }
            if vm.midlet_destroyed {
                self.status_msg =
                    "MIDlet exited (notifyDestroyed). Click Restart or pick another app.".into();
            }
        }
        self.update_lcd_texture(ctx);

        // Top toolbar
        egui::TopBottomPanel::top("toolbar").show(ctx, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.heading("RustJ2ME");
                ui.separator();

                if ui.button("Open JAR...").clicked() {
                    self.open_file_picker(ctx);
                }
                if ui.button("File Browser...").clicked() {
                    self.open_folder_picker(ctx);
                }

                let running = self.vm.is_some();
                if ui
                    .add_enabled(
                        running,
                        egui::Button::new(if self.paused { "Resume" } else { "Pause" }),
                    )
                    .clicked()
                {
                    self.paused = !self.paused;
                }
                if ui
                    .add_enabled(running, egui::Button::new("Restart"))
                    .clicked()
                {
                    self.restart_current();
                }
                if ui
                    .add_enabled(running, egui::Button::new("Screenshot"))
                    .clicked()
                {
                    if let Some(vm) = &self.vm {
                        let fname = format!("screenshot_{}.png", vm.current_time_millis());
                        match vm.screen.save_png(&fname) {
                            Ok(()) => self.status_msg = format!("Saved {fname}"),
                            Err(e) => self.status_msg = format!("Screenshot failed: {e}"),
                        }
                    }
                }
                if ui.add_enabled(running, egui::Button::new("GC")).clicked() {
                    if let Some(vm) = &mut self.vm {
                        let n = vm.collect_garbage();
                        self.status_msg = format!("GC reclaimed {n} objects");
                    }
                }

                ui.separator();
                ui.label("Screen:");
                let presets = [(128, 160), (176, 208), (240, 320), (360, 640)];
                egui::ComboBox::from_id_salt("res_preset")
                    .selected_text(format!("{}x{}", self.screen_w, self.screen_h))
                    .show_ui(ui, |ui| {
                        for (w, h) in presets {
                            if ui
                                .selectable_label(
                                    self.screen_w == w && self.screen_h == h,
                                    format!("{w}x{h}"),
                                )
                                .clicked()
                            {
                                self.screen_w = w;
                                self.screen_h = h;
                                self.restart_current();
                            }
                        }
                    });

                ui.label("Zoom:");
                for s in [1.0f32, 1.5, 2.0] {
                    if ui
                        .selectable_label((self.scale - s).abs() < 0.05, format!("{s}x"))
                        .clicked()
                    {
                        self.scale = s;
                    }
                }

                ui.separator();
                if ui
                    .button(if self.muted { "Unmute" } else { "Mute" })
                    .clicked()
                {
                    self.muted = !self.muted;
                    if let Some(vm) = &self.vm {
                        vm.audio.set_muted(self.muted);
                    }
                }
                let mut vol = self.volume as i32;
                if ui
                    .add(egui::Slider::new(&mut vol, 0..=100).text("Vol"))
                    .changed()
                {
                    self.volume = vol as u8;
                    if let Some(vm) = &self.vm {
                        vm.audio.set_master_volume(self.volume);
                    }
                }

                ui.separator();
                ui.checkbox(&mut self.show_inspector, "Inspector");
            });
        });

        // Left sidebar: Clean Game & App Cards with real JAR Icons
        egui::SidePanel::left("library_panel")
            .default_width(250.0)
            .resizable(true)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.heading("Library");
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.small_button("Refresh").clicked() {
                            self.refresh_library();
                        }
                    });
                });
                ui.separator();

                let entries = self.library.clone();
                let mut to_launch: Option<PathBuf> = None;
                egui::ScrollArea::vertical().show(ui, |ui| {
                    if entries.is_empty() {
                        ui.weak("No .jar/.jad apps found.\nUse 'Open JAR...' or 'File Browser...' above.");
                    }
                    for entry in &entries {
                        let selected = self.loaded_jar_path.as_ref() == Some(&entry.path);
                        let tex_id = self.ensure_icon_texture(ctx, entry);

                        let frame = egui::Frame::group(ui.style())
                            .fill(if selected {
                                egui::Color32::from_rgb(30, 58, 138)
                            } else {
                                egui::Color32::from_rgb(24, 30, 44)
                            })
                            .stroke(egui::Stroke::new(
                                1.0_f32,
                                if selected {
                                    egui::Color32::from_rgb(96, 165, 250)
                                } else {
                                    egui::Color32::from_rgb(45, 55, 72)
                                },
                            ))
                            .corner_radius(8.0)
                            .inner_margin(8.0);

                        let resp = frame
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.horizontal(|ui| {
                                    // App icon (38x38) or monogram badge
                                    let icon_sz = egui::vec2(38.0, 38.0);
                                    if let Some(tid) = tex_id {
                                        ui.add(
                                            egui::Image::new((tid, icon_sz))
                                                .corner_radius(6.0),
                                        );
                                    } else {
                                        let (rect, _) =
                                            ui.allocate_exact_size(icon_sz, egui::Sense::hover());
                                        let bg = badge_color(&entry.title);
                                        ui.painter().rect_filled(rect, 6.0, bg);
                                        let initials = app_initials(&entry.title);
                                        ui.painter().text(
                                            rect.center(),
                                            egui::Align2::CENTER_CENTER,
                                            initials,
                                            egui::FontId::proportional(14.0),
                                            egui::Color32::WHITE,
                                        );
                                    }

                                    ui.add_space(4.0);
                                    ui.vertical(|ui| {
                                        ui.strong(&entry.title);
                                        let subtitle = if !entry.vendor.is_empty() {
                                            entry.vendor.as_str()
                                        } else {
                                            entry.midlet_class.as_str()
                                        };
                                        ui.small(
                                            egui::RichText::new(subtitle)
                                                .color(egui::Color32::from_rgb(148, 163, 184)),
                                        );
                                    });
                                });
                            })
                            .response
                            .interact(egui::Sense::click());

                        if resp.clicked() {
                            to_launch = Some(entry.path.clone());
                        }
                        ui.add_space(5.0);
                    }
                });
                if let Some(p) = to_launch {
                    self.launch_jar(p);
                }
            });

        // Right sidebar: Live VM Inspector & Console
        if self.show_inspector {
            egui::SidePanel::right("inspector_panel")
                .default_width(250.0)
                .resizable(true)
                .show(ctx, |ui| {
                    ui.heading("VM Inspector");
                    ui.label(format!("FPS: {:.1}", self.fps_smooth));
                    if let Some(vm) = &self.vm {
                        ui.label(format!("Instructions: {}", vm.total_instructions));
                        ui.label(format!("Paints: {}", vm.paint_count));
                        ui.label(format!("Threads: {}", vm.threads.len()));
                        ui.label(format!("Live Objects: {}", vm.heap.object_count()));
                        ui.label(format!(
                            "GC: {} runs ({} freed)",
                            vm.heap.gc_runs, vm.heap.gc_reclaimed
                        ));
                        ui.label(format!(
                            "Audio: {} ({} sounds)",
                            vm.audio.backend_name, vm.audio.tones_played
                        ));
                        if let Some(err) = &vm.last_error {
                            ui.colored_label(egui::Color32::LIGHT_RED, format!("Error: {err}"));
                        }
                        ui.separator();
                        ui.strong("Console Output");
                        egui::ScrollArea::vertical()
                            .stick_to_bottom(true)
                            .max_height(260.0)
                            .show(ui, |ui| {
                                for line in vm.stdout_log.iter().rev().take(80).rev() {
                                    ui.monospace(line);
                                }
                            });
                    } else {
                        ui.weak("No MIDlet running.");
                    }

                    ui.separator();
                    ui.strong("Keyboard Mapping");
                    ui.small("Arrows / WASD : D-Pad");
                    ui.small("Enter / Space / Z : Fire (OK)");
                    ui.small("Q / F1 : Left Softkey");
                    ui.small("E / F2 : Right Softkey");
                    ui.small("Backspace / Del : Clear");
                    ui.small("0-9 : Phone Numpad");
                    ui.small("- : *   |   = or / : #");
                });
        }

        // Bottom status bar
        egui::TopBottomPanel::bottom("status_bar").show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label(&self.status_msg);
            });
        });

        // Center: Phone Bezel (LCD Screen + Authentic Grid Phone Keypad)
        egui::CentralPanel::default().show(ctx, |ui| {
            egui::ScrollArea::both().show(ui, |ui| {
                ui.vertical_centered(|ui| {
                    let lcd_w = self.screen_w as f32 * self.scale;
                    let lcd_h = self.screen_h as f32 * self.scale;
                    let phone_inner_w = lcd_w.max(280.0);

                    // Phone casing frame
                    egui::Frame::NONE
                        .fill(egui::Color32::from_rgb(15, 23, 42))
                        .stroke(egui::Stroke::new(
                            2.0_f32,
                            egui::Color32::from_rgb(71, 85, 105),
                        ))
                        .corner_radius(20.0)
                        .inner_margin(14.0)
                        .show(ui, |ui| {
                            ui.set_width(phone_inner_w);
                            ui.vertical_centered(|ui| {
                                // Clean painted earpiece grille + brand label
                                let (slot_rect, _) = ui.allocate_exact_size(
                                    egui::vec2(56.0, 5.0),
                                    egui::Sense::hover(),
                                );
                                ui.painter().rect_filled(
                                    slot_rect,
                                    2.5,
                                    egui::Color32::from_rgb(51, 65, 85),
                                );
                                ui.add_space(3.0);
                                ui.small(
                                    egui::RichText::new("RUSTJ2ME")
                                        .strong()
                                        .color(egui::Color32::from_rgb(148, 163, 184)),
                                );
                                ui.add_space(6.0);

                                // LCD Screen
                                if let Some(tex) = &self.lcd_texture {
                                    let img = egui::Image::new(tex)
                                        .fit_to_exact_size(egui::vec2(lcd_w, lcd_h))
                                        .sense(egui::Sense::click_and_drag());
                                    let resp = ui.add(img);
                                    if let Some(pos) = resp.interact_pointer_pos() {
                                        let lx = ((pos.x - resp.rect.min.x) / self.scale) as i32;
                                        let ly = ((pos.y - resp.rect.min.y) / self.scale) as i32;
                                        if resp.is_pointer_button_down_on() {
                                            if !self.pointer_down {
                                                self.pointer_down = true;
                                                if let Some(vm) = &mut self.vm {
                                                    vm.event_queue.push_back(
                                                        InputEvent::PointerPressed(lx, ly),
                                                    );
                                                }
                                            } else if resp.dragged() {
                                                if let Some(vm) = &mut self.vm {
                                                    vm.event_queue.push_back(
                                                        InputEvent::PointerDragged(lx, ly),
                                                    );
                                                }
                                            }
                                        }
                                    }
                                    if self.pointer_down && !resp.is_pointer_button_down_on() {
                                        self.pointer_down = false;
                                        if let Some(vm) = &mut self.vm {
                                            vm.event_queue
                                                .push_back(InputEvent::PointerReleased(0, 0));
                                        }
                                    }
                                } else {
                                    let (rect, _) = ui.allocate_exact_size(
                                        egui::vec2(lcd_w, lcd_h),
                                        egui::Sense::hover(),
                                    );
                                    ui.painter().rect_filled(
                                        rect,
                                        4.0,
                                        egui::Color32::from_rgb(10, 15, 28),
                                    );
                                    ui.painter().text(
                                        rect.center(),
                                        egui::Align2::CENTER_CENTER,
                                        "Pick a game from the Library,\nclick 'Open JAR...', or drop a .jar here",
                                        egui::FontId::proportional(14.0),
                                        egui::Color32::from_rgb(148, 163, 184),
                                    );
                                }

                                ui.add_space(10.0);

                                // Authentic Phone Keypad Grid matching LCD width
                                self.render_phone_keypad(ui, phone_inner_w);
                            });
                        });
                });
            });
        });

        // Visual drag-and-drop hover overlay
        let hovered_files = ctx.input(|i| i.raw.hovered_files.clone());
        if !hovered_files.is_empty() {
            let painter = ctx.layer_painter(egui::LayerId::new(
                egui::Order::Foreground,
                egui::Id::new("dnd_overlay"),
            ));
            let rect = ctx.screen_rect();
            painter.rect_filled(
                rect,
                0.0,
                egui::Color32::from_rgba_unmultiplied(15, 23, 42, 200),
            );
            let label = hovered_files
                .first()
                .and_then(|f| f.path.as_ref())
                .and_then(|p| p.file_name())
                .map(|n| format!("Drop to launch: {}", n.to_string_lossy()))
                .unwrap_or_else(|| "Drop .jar / .jad file to launch".to_string());
            painter.text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                label,
                egui::FontId::proportional(24.0),
                egui::Color32::from_rgb(56, 189, 248),
            );
        }

        // Request continuous repaint at ~60fps when running, or poll while native picker is open
        if self.vm.is_some() && !self.paused {
            ctx.request_repaint_after(Duration::from_millis(16));
        } else if self.picker_rx.is_some() {
            ctx.request_repaint_after(Duration::from_millis(100));
        }
    }
}

/// Extracts and decodes the app icon PNG/JPEG/GIF from a JAR package's manifest (`MIDlet-1` or `MIDlet-Icon`).
fn extract_jar_icon(pkg: &JarPackage) -> Option<(usize, usize, Vec<u8>)> {
    let mut candidates: Vec<&str> = Vec::new();
    if let Some(first) = pkg.midlets.first() {
        if !first.icon.is_empty() {
            candidates.push(first.icon.as_str());
        }
    }
    if let Some(icon) = pkg.manifest.get("MIDlet-Icon") {
        if !icon.is_empty() {
            candidates.push(icon.as_str());
        }
    }
    candidates.extend_from_slice(&["icon.png", "i.png", "Icon.png", "icons/icon.png"]);

    for path in candidates {
        if let Some(bytes) = pkg.get_resource(path) {
            if let Ok(surf) = Surface::from_encoded_bytes(bytes) {
                let mut rgba = Vec::with_capacity(surf.width * surf.height * 4);
                for &argb in &surf.pixels {
                    rgba.push(((argb >> 16) & 0xFF) as u8);
                    rgba.push(((argb >> 8) & 0xFF) as u8);
                    rgba.push((argb & 0xFF) as u8);
                    rgba.push(((argb >> 24) & 0xFF) as u8);
                }
                return Some((surf.width, surf.height, rgba));
            }
        }
    }
    None
}

fn app_initials(title: &str) -> String {
    let words: Vec<&str> = title.split_whitespace().collect();
    if words.len() >= 2 {
        let a = words[0].chars().next().unwrap_or('J');
        let b = words[1].chars().next().unwrap_or('2');
        format!("{}{}", a.to_ascii_uppercase(), b.to_ascii_uppercase())
    } else {
        title
            .chars()
            .filter(|c| c.is_ascii_alphanumeric())
            .take(2)
            .collect::<String>()
            .to_ascii_uppercase()
    }
}

fn badge_color(title: &str) -> egui::Color32 {
    let hash = title
        .bytes()
        .fold(0u32, |acc, b| acc.wrapping_mul(31).wrapping_add(b as u32));
    let palette = [
        egui::Color32::from_rgb(37, 99, 235),
        egui::Color32::from_rgb(22, 163, 74),
        egui::Color32::from_rgb(147, 51, 234),
        egui::Color32::from_rgb(217, 119, 6),
        egui::Color32::from_rgb(225, 29, 72),
        egui::Color32::from_rgb(13, 148, 136),
    ];
    palette[(hash as usize) % palette.len()]
}

/// Runs an `rfd::AsyncFileDialog` future inside a local Tokio runtime so XDG Desktop Portal
/// (`zbus` / `ashpd`) on Linux, Win32 `IFileDialog` on Windows, and Cocoa `NSOpenPanel` on macOS
/// all execute cleanly without panicking from a missing Tokio reactor.
fn run_async_dialog<F, T>(fut: F) -> Option<T>
where
    F: std::future::Future<Output = Option<T>>,
{
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .ok()?;
        rt.block_on(fut)
    }))
    .ok()
    .flatten()
}
