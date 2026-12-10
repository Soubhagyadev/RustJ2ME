use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant};

use eframe::egui;

use crate::jar::JarPackage;
use crate::keypad;
use crate::vm::{EmulatorConfig, InputEvent, Vm};

enum PickerResult {
    File(Option<PathBuf>),
    Folder(Option<PathBuf>),
}

#[derive(Debug, Clone)]
struct LibraryEntry {
    path: PathBuf,
    title: String,
    midlet_class: String,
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
            .with_inner_size([1060.0, 820.0])
            .with_min_inner_size([720.0, 620.0])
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

    // Library / file loading
    scan_dir: String,
    custom_jar_input: String,
    library: Vec<LibraryEntry>,
    picker_rx: Option<Receiver<PickerResult>>,
    // Built-in visual file browser modal
    browser_open: bool,
    browser_dir: PathBuf,
    browser_jar_only: bool,
    browser_selected: Option<PathBuf>,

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
            "examples".to_string()
        } else {
            ".".to_string()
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
            status_msg: "Drop a .jar / .jad file or pick a game from the Library.".into(),
            scan_dir: default_dir.clone(),
            custom_jar_input: String::new(),
            library: Vec::new(),
            picker_rx: None,
            browser_open: false,
            browser_dir: std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")),
            browser_jar_only: false,
            browser_selected: None,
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
            app.launch_jar(jar_path);
        }
        app
    }

    fn refresh_library(&mut self) {
        self.library.clear();
        let mut dirs = vec![PathBuf::from(&self.scan_dir)];
        if self.scan_dir != "examples" && Path::new("examples").is_dir() {
            dirs.push(PathBuf::from("examples"));
        }
        let mut seen = HashSet::new();
        for dir in dirs {
            let Ok(rd) = std::fs::read_dir(&dir) else { continue };
            for entry in rd.flatten() {
                let p = entry.path();
                let ext = p
                    .extension()
                    .and_then(|e| e.to_str())
                    .map(|e| e.to_ascii_lowercase());
                if matches!(ext.as_deref(), Some("jar" | "jad")) && seen.insert(p.clone()) {
                    if let Ok(pkg) = JarPackage::from_file(&p) {
                        let title = pkg.suite_name();
                        let midlet_class = pkg
                            .midlets
                            .first()
                            .map(|m| m.class_name.replace('/', "."))
                            .unwrap_or_else(|| "(No MIDlet-1)".into());
                        self.library.push(LibraryEntry {
                            path: p,
                            title,
                            midlet_class,
                        });
                    }
                }
            }
        }
        self.library.sort_by(|a, b| a.title.cmp(&b.title));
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
        let start_dir = PathBuf::from(&self.scan_dir);
        let (tx, rx) = mpsc::channel();
        let ctx_clone = ctx.clone();
        self.picker_rx = Some(rx);
        self.status_msg = "Opening file picker...".into();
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
        let start_dir = PathBuf::from(&self.scan_dir);
        let (tx, rx) = mpsc::channel();
        let ctx_clone = ctx.clone();
        self.picker_rx = Some(rx);
        self.status_msg = "Opening folder picker...".into();
        std::thread::spawn(move || {
            let chosen = run_async_dialog(async move {
                let mut dialog =
                    rfd::AsyncFileDialog::new().set_title("Select Folder with J2ME JARs");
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
                self.custom_jar_input = path.display().to_string();
                if let Some(parent) = path.parent() {
                    self.scan_dir = parent.display().to_string();
                    self.refresh_library();
                }
                self.launch_jar(path);
            }
            Ok(PickerResult::File(None)) => {
                self.picker_rx = None;
                self.status_msg = "File selection cancelled.".into();
            }
            Ok(PickerResult::Folder(Some(dir))) => {
                self.picker_rx = None;
                self.scan_dir = dir.display().to_string();
                self.refresh_library();
                self.status_msg = format!(
                    "Found {} J2ME app(s) in {}",
                    self.library.len(),
                    self.scan_dir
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
            (egui::Key::Backspace, keypad::KEY_SOFT_RIGHT),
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

    fn keypad_button(&mut self, ui: &mut egui::Ui, label: &str, key_code: i32, size: egui::Vec2) {
        let active = self.held_j2me_codes.contains(&key_code);
        let fill = if active {
            egui::Color32::from_rgb(37, 99, 235)
        } else {
            egui::Color32::from_rgb(30, 41, 59)
        };
        let btn = egui::Button::new(
            egui::RichText::new(label)
                .color(egui::Color32::WHITE)
                .strong(),
        )
        .fill(fill)
        .min_size(size);
        let resp = ui.add(btn);
        if resp.is_pointer_button_down_on() {
            if self.held_j2me_codes.insert(key_code) {
                if let Some(vm) = &mut self.vm {
                    vm.enqueue_key_pressed(key_code);
                }
            }
        } else if resp.clicked() {
            // Ensure quick clicks deliver both press & release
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
                self.custom_jar_input = path.display().to_string();
                if let Some(parent) = path.parent() {
                    self.scan_dir = parent.display().to_string();
                    self.refresh_library();
                }
                self.launch_jar(path);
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
                    self.custom_jar_input = p.display().to_string();
                    self.launch_jar(p);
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
                self.status_msg = "MIDlet exited (notifyDestroyed). Click Restart or load another app.".into();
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
                if ui.button("File Browser").clicked() {
                    self.browser_open = !self.browser_open;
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

        // Left sidebar: App Library & JAR Loader
        egui::SidePanel::left("library_panel")
            .default_width(240.0)
            .resizable(true)
            .show(ctx, |ui| {
                ui.heading("Apps & Games");
                ui.label("Pick a .jar/.jad file or drag & drop it here:");
                ui.add_space(4.0);

                ui.horizontal(|ui| {
                    if ui
                        .add(
                            egui::Button::new(
                                egui::RichText::new("Open File...")
                                    .color(egui::Color32::WHITE)
                                    .strong(),
                            )
                            .fill(egui::Color32::from_rgb(37, 99, 235)),
                        )
                        .clicked()
                    {
                        self.open_file_picker(ctx);
                    }
                    if ui.button("Folder...").clicked() {
                        self.open_folder_picker(ctx);
                    }
                    if ui.button("Browse").clicked() {
                        self.browser_open = true;
                    }
                });
                ui.add_space(4.0);

                ui.horizontal(|ui| {
                    let resp = ui.add(
                        egui::TextEdit::singleline(&mut self.custom_jar_input)
                            .hint_text("Or paste path to .jar / .jad"),
                    );
                    if resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                        let p = PathBuf::from(self.custom_jar_input.trim());
                        if !self.custom_jar_input.trim().is_empty() {
                            self.launch_jar(p);
                        }
                    }
                });
                ui.horizontal(|ui| {
                    if ui.button("Load Path").clicked() && !self.custom_jar_input.trim().is_empty()
                    {
                        let p = PathBuf::from(self.custom_jar_input.trim());
                        self.launch_jar(p);
                    }
                    if ui.button("Rescan").clicked() {
                        self.refresh_library();
                    }
                });
                ui.horizontal(|ui| {
                    ui.label("Dir:");
                    if ui.text_edit_singleline(&mut self.scan_dir).lost_focus() {
                        self.refresh_library();
                    }
                });
                ui.separator();

                let entries = self.library.clone();
                egui::ScrollArea::vertical().show(ui, |ui| {
                    if entries.is_empty() {
                        ui.weak("No .jar/.jad files found in folder.");
                    }
                    for entry in entries {
                        let selected = self.loaded_jar_path.as_ref() == Some(&entry.path);
                        egui::Frame::group(ui.style())
                            .fill(if selected {
                                egui::Color32::from_rgb(30, 58, 138)
                            } else {
                                egui::Color32::from_rgb(24, 30, 44)
                            })
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.strong(&entry.title);
                                ui.small(
                                    egui::RichText::new(&entry.midlet_class)
                                        .color(egui::Color32::LIGHT_GRAY),
                                );
                                if ui.button("Launch").clicked() {
                                    self.launch_jar(entry.path.clone());
                                }
                            });
                        ui.add_space(4.0);
                    }
                });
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
                    ui.small("E / F2 / Backspace : Right Softkey");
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

        // Center: Phone Bezel (LCD Screen + Virtual Phone Keypad)
        egui::CentralPanel::default().show(ctx, |ui| {
            egui::ScrollArea::both().show(ui, |ui| {
                ui.vertical_centered(|ui| {
                    let lcd_w = self.screen_w as f32 * self.scale;
                    let lcd_h = self.screen_h as f32 * self.scale;

                    // Phone casing frame
                    egui::Frame::NONE
                        .fill(egui::Color32::from_rgb(15, 23, 42))
                        .stroke(egui::Stroke::new(2.0_f32, egui::Color32::from_rgb(71, 85, 105)))
                        .corner_radius(18.0)
                        .inner_margin(14.0)
                        .show(ui, |ui| {
                            ui.set_max_width(lcd_w.max(260.0) + 12.0);
                            ui.vertical_centered(|ui| {
                                // Clean painted earpiece grille + brand label (no missing-glyph symbols)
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
                                                    vm.event_queue
                                                        .push_back(InputEvent::PointerPressed(lx, ly));
                                                }
                                            } else if resp.dragged() {
                                                if let Some(vm) = &mut self.vm {
                                                    vm.event_queue
                                                        .push_back(InputEvent::PointerDragged(lx, ly));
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
                                        "Select a game from the left\nor drop a .jar file here",
                                        egui::FontId::proportional(15.0),
                                        egui::Color32::from_rgb(148, 163, 184),
                                    );
                                }

                                ui.add_space(10.0);

                                // Softkeys + D-Pad cluster
                                let soft_sz = egui::vec2(64.0, 28.0);
                                let dpad_sz = egui::vec2(48.0, 28.0);
                                ui.horizontal(|ui| {
                                    let pad = ((lcd_w - 220.0) * 0.5).max(0.0);
                                    ui.add_space(pad);
                                    self.keypad_button(ui, "SOFT 1", keypad::KEY_SOFT_LEFT, soft_sz);
                                    ui.add_space(16.0);
                                    self.keypad_button(ui, "UP", keypad::KEY_UP, dpad_sz);
                                    ui.add_space(16.0);
                                    self.keypad_button(ui, "SOFT 2", keypad::KEY_SOFT_RIGHT, soft_sz);
                                });
                                ui.horizontal(|ui| {
                                    let pad = ((lcd_w - 160.0) * 0.5).max(0.0);
                                    ui.add_space(pad);
                                    self.keypad_button(ui, "<", keypad::KEY_LEFT, dpad_sz);
                                    self.keypad_button(ui, "OK", keypad::KEY_FIRE, dpad_sz);
                                    self.keypad_button(ui, ">", keypad::KEY_RIGHT, dpad_sz);
                                });
                                ui.horizontal(|ui| {
                                    let pad = ((lcd_w - 50.0) * 0.5).max(0.0);
                                    ui.add_space(pad);
                                    self.keypad_button(ui, "DN", keypad::KEY_DOWN, dpad_sz);
                                });

                                ui.add_space(6.0);

                                // 3x4 Numeric Keypad
                                let num_sz = egui::vec2(64.0, 28.0);
                                let rows = [
                                    [("1", keypad::KEY_NUM1), ("2 abc", keypad::KEY_NUM2), ("3 def", keypad::KEY_NUM3)],
                                    [("4 ghi", keypad::KEY_NUM4), ("5 jkl", keypad::KEY_NUM5), ("6 mno", keypad::KEY_NUM6)],
                                    [("7 pqrs", keypad::KEY_NUM7), ("8 tuv", keypad::KEY_NUM8), ("9 wxyz", keypad::KEY_NUM9)],
                                    [("*", keypad::KEY_STAR), ("0 _", keypad::KEY_NUM0), ("#", keypad::KEY_POUND)],
                                ];
                                for row in rows {
                                    ui.horizontal(|ui| {
                                        let pad = ((lcd_w - 208.0) * 0.5).max(0.0);
                                        ui.add_space(pad);
                                        for (lbl, code) in row {
                                            self.keypad_button(ui, lbl, code, num_sz);
                                        }
                                    });
                                }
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

        // Optional built-in visual file browser modal (works on any OS/WM, picks JAR/JAD or any file)
        self.render_file_browser_modal(ctx);

        // Request continuous repaint at ~60fps when running, or poll while native picker is open
        if self.vm.is_some() && !self.paused {
            ctx.request_repaint_after(Duration::from_millis(16));
        } else if self.picker_rx.is_some() {
            ctx.request_repaint_after(Duration::from_millis(100));
        }
    }
}

impl EmulatorApp {
    fn render_file_browser_modal(&mut self, ctx: &egui::Context) {
        if !self.browser_open {
            return;
        }
        let mut open = self.browser_open;
        let mut launch_target: Option<PathBuf> = None;

        egui::Window::new("File Browser — Select JAR / JAD or File")
            .open(&mut open)
            .default_width(540.0)
            .default_height(420.0)
            .resizable(true)
            .show(ctx, |ui| {
                // Navigation shortcuts
                ui.horizontal_wrapped(|ui| {
                    if ui.button("Up (..)").clicked() {
                        if let Some(parent) = self.browser_dir.parent() {
                            self.browser_dir = parent.to_path_buf();
                            self.browser_selected = None;
                        }
                    }
                    if ui.button("Examples").clicked() {
                        let ex = PathBuf::from("examples");
                        if ex.is_dir() {
                            self.browser_dir = ex.canonicalize().unwrap_or(ex);
                            self.browser_selected = None;
                        }
                    }
                    if let Some(home) = std::env::var_os("HOME")
                        .or_else(|| std::env::var_os("USERPROFILE"))
                        .map(PathBuf::from)
                    {
                        if ui.button("Home").clicked() {
                            self.browser_dir = home.clone();
                            self.browser_selected = None;
                        }
                        let dl = home.join("Downloads");
                        if dl.is_dir() && ui.button("Downloads").clicked() {
                            self.browser_dir = dl;
                            self.browser_selected = None;
                        }
                    }
                    ui.separator();
                    ui.checkbox(&mut self.browser_jar_only, "Only .jar / .jad");
                });

                ui.monospace(self.browser_dir.display().to_string());
                ui.separator();

                let mut dirs = Vec::new();
                let mut files = Vec::new();
                if let Ok(rd) = std::fs::read_dir(&self.browser_dir) {
                    for entry in rd.flatten() {
                        let p = entry.path();
                        let name = entry.file_name().to_string_lossy().to_string();
                        if name.starts_with('.') {
                            continue;
                        }
                        if p.is_dir() {
                            dirs.push((name, p));
                        } else {
                            let is_j2me = p
                                .extension()
                                .and_then(|e| e.to_str())
                                .map(|e| e.eq_ignore_ascii_case("jar") || e.eq_ignore_ascii_case("jad"))
                                .unwrap_or(false);
                            if !self.browser_jar_only || is_j2me {
                                let size = entry.metadata().map(|m| m.len()).unwrap_or(0);
                                files.push((name, p, is_j2me, size));
                            }
                        }
                    }
                }
                dirs.sort_by(|a, b| a.0.to_lowercase().cmp(&b.0.to_lowercase()));
                files.sort_by(|a, b| a.0.to_lowercase().cmp(&b.0.to_lowercase()));

                let mut next_dir: Option<PathBuf> = None;
                egui::ScrollArea::vertical()
                    .max_height(280.0)
                    .show(ui, |ui| {
                        for (name, p) in dirs {
                            let resp = ui.selectable_label(false, format!("[DIR]  {name}/"));
                            if resp.clicked() || resp.double_clicked() {
                                next_dir = Some(p);
                            }
                        }
                        for (name, p, is_j2me, size) in files {
                            let selected = self.browser_selected.as_ref() == Some(&p);
                            let tag = if is_j2me { "[JAR]" } else { "[FILE]" };
                            let kb = (size + 1023) / 1024;
                            let label = format!("{tag}  {name}  ({kb} KB)");
                            let resp = ui.selectable_label(selected, label);
                            if resp.clicked() {
                                self.browser_selected = Some(p.clone());
                            }
                            if resp.double_clicked() {
                                launch_target = Some(p);
                            }
                        }
                    });
                if let Some(nd) = next_dir {
                    self.browser_dir = nd;
                    self.browser_selected = None;
                }

                ui.separator();
                ui.horizontal(|ui| {
                    let can_open = self.browser_selected.is_some();
                    if ui
                        .add_enabled(can_open, egui::Button::new("Open Selected File"))
                        .clicked()
                    {
                        launch_target = self.browser_selected.clone();
                    }
                    if ui.button("Use Current Folder in Library").clicked() {
                        self.scan_dir = self.browser_dir.display().to_string();
                        self.refresh_library();
                    }
                });
            });

        self.browser_open = open;
        if let Some(target) = launch_target {
            self.browser_open = false;
            self.custom_jar_input = target.display().to_string();
            if let Some(parent) = target.parent() {
                self.scan_dir = parent.display().to_string();
                self.refresh_library();
            }
            self.launch_jar(target);
        }
    }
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
