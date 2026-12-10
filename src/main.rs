use std::path::PathBuf;
use std::time::Duration;

use clap::Parser;

use j2me_rust::gui::{GuiLaunchOptions, run_gui};
use j2me_rust::jar::JarPackage;
use j2me_rust::vm::{EmulatorConfig, Vm};

#[derive(Parser, Debug)]
#[command(
    name = "j2me-rust",
    version,
    about = "J2ME (CLDC 1.1 / MIDP 2.0 / M3G 3D / MMAPI / Nokia UI) Emulator in Rust"
)]
struct Cli {
    /// Optional path to a .jar or .jad J2ME app/game (omit to open the interactive App Library GUI)
    jar: Option<PathBuf>,

    /// Screen width in pixels (common phone widths: 128, 176, 240, 360)
    #[arg(long, default_value_t = 240)]
    width: usize,

    /// Screen height in pixels (common phone heights: 160, 208, 320, 640)
    #[arg(long, default_value_t = 320)]
    height: usize,

    /// Display zoom factor in GUI mode (e.g. 1.0, 1.5, 2.0)
    #[arg(long, default_value_t = 1.5)]
    scale: f32,

    /// Override MIDlet main class name (otherwise uses MIDlet-1 from MANIFEST.MF)
    #[arg(long)]
    midlet: Option<String>,

    /// Inspect JAR manifest and list MIDlets without launching
    #[arg(long)]
    list: bool,

    /// Run in headless mode (no GUI window)
    #[arg(long)]
    headless: bool,

    /// Number of frames to run in headless mode
    #[arg(long, default_value_t = 60)]
    frames: usize,

    /// Optional PNG path to save a screenshot after headless frames
    #[arg(long)]
    screenshot: Option<PathBuf>,

    /// Trace native CLDC/MIDP/M3G calls to stderr
    #[arg(long)]
    trace: bool,
}

fn main() {
    let cli = Cli::parse();
    if let Err(e) = run(cli) {
        eprintln!("Error: {e}");
        std::process::exit(1);
    }
}

fn run(cli: Cli) -> Result<(), String> {
    if cli.list {
        let jar_path = cli
            .jar
            .ok_or_else(|| "--list requires a path to a .jar or .jad file".to_string())?;
        let pkg = JarPackage::from_file(&jar_path)?;
        println!("Suite: {}", pkg.suite_name());
        println!("Entries: {} files", pkg.entries.len());
        println!("MIDlets:");
        for (i, m) in pkg.midlets.iter().enumerate() {
            println!("  {}. {} -> {}", i + 1, m.name, m.class_name.replace('/', "."));
        }
        println!("Manifest properties:");
        let mut keys: Vec<&String> = pkg.manifest.keys().collect();
        keys.sort();
        for k in keys {
            println!("  {k}: {}", pkg.manifest[k]);
        }
        return Ok(());
    }

    if cli.headless {
        let jar_path = cli
            .jar
            .ok_or_else(|| "--headless requires a path to a .jar or .jad file".to_string())?;
        let pkg = JarPackage::from_file(&jar_path)?;
        let config = EmulatorConfig {
            screen_width: cli.width,
            screen_height: cli.height,
            rms_in_memory: true,
            trace_natives: cli.trace,
            enable_audio: false,
        };
        let mut vm = Vm::new(pkg, config)?;
        vm.start_midlet(cli.midlet.as_deref())?;

        for _ in 0..cli.frames {
            if vm.midlet_destroyed {
                break;
            }
            vm.tick(25_000);
            std::thread::sleep(Duration::from_millis(10));
        }
        if let Some(path) = &cli.screenshot {
            vm.screen.save_png(path)?;
            println!("Saved screenshot to {}", path.display());
        }
        println!(
            "Headless run complete: {} instructions, {} paints, {} live objects (GC runs: {})",
            vm.total_instructions,
            vm.paint_count,
            vm.heap.object_count(),
            vm.heap.gc_runs
        );
        return Ok(());
    }

    // Launch interactive egui/eframe phone emulator window
    run_gui(GuiLaunchOptions {
        initial_jar: cli.jar,
        midlet_override: cli.midlet,
        width: cli.width,
        height: cli.height,
        scale: cli.scale,
        trace_natives: cli.trace,
    })
}
