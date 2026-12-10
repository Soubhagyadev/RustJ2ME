# RustJ2ME (`j2me-rust`)

A from-scratch **J2ME (Java 2 Micro Edition)** emulator written in pure Rust — complete with a custom JVM bytecode interpreter, Mark-and-Sweep garbage collector, 2D & 3D software rasterizers, polyphonic MIDI/WAV/Tone audio synthesizer, persistent RMS & JSR-75 storage, and an interactive desktop phone GUI.

## Highlights

- **Interactive Desktop Phone Window (`egui` / `eframe`)**
  - Launch with zero CLI arguments to browse your `.jar` / `.jad` App Library or drag-and-drop any J2ME game straight onto the window.
  - Virtual phone bezel with clickable D-Pad, Softkeys (`Soft 1` / `Soft 2`), and `0–9` / `*` / `#` keypad that lights up in real time with your physical keyboard, plus mouse pointer/touch forwarding.
  - Resolution presets (`128×160`, `176×208`, `240×320`, `360×640`), zoom (`1×` / `1.5×` / `2×`), Pause/Resume, Restart, Mute/Volume slider, PNG screenshots, Force GC, and a live VM & Console Inspector.
- **Custom JVM Runtime & Mark-and-Sweep GC**
  - Full `.class` file parser (Java 1.1 through modern bytecode) and ~200-opcode bytecode interpreter (including classic J2ME `jsr`/`ret`, `tableswitch`/`lookupswitch`, `multianewarray`, `wide`, `athrow` exception unwinding, `<clinit>`, and cooperative time-sliced green threads).
  - Automatic safe-point and explicit (`System.gc()`) Mark-and-Sweep garbage collection.
- **2D & 3D Graphics Engines**
  - **MIDP 2.0 2D & Game API**: ARGB32 software renderer, PNG/JPEG/GIF/BMP image decoding, built-in bitmap font, all 8 `Sprite.TRANS_*` transforms, `GameCanvas`, `Sprite`, `TiledLayer`, `LayerManager`, LCDUI `List`/`Form`/`Alert`/`TextBox`, and Nokia UI (`FullCanvas`, `DirectUtils`, `DirectGraphics`).
  - **JSR-184 M3G 3D & Mascot Capsule Micro3D v3**: Pure-Rust software 3D rasterizer with perspective/parallel camera projection, depth Z-buffer, backface culling, directional/ambient lighting, and perspective-correct UV texture mapping.
- **Pure-Rust Audio Engine**
  - Standard MIDI File (`.mid` Format 0 & 1) polyphonic synthesizer, RIFF WAV PCM decoder, and `Manager.playTone` / Nokia / Siemens / Samsung synth output streamed via `pw-play`, `paplay`, or `aplay` (with silent fallback in headless mode).
- **Storage, JSRs & Vendor Extensions**
  - Persistent disk-backed MIDP **RecordStore (RMS)** (`~/.local/share/j2me-rust/rms/`).
  - Sandboxed **JSR-75 FileConnection**, **JSR-82 Bluetooth**, **JSR-120 WMA**, and **Nokia / Siemens / Samsung / Motorola / Vodafone / SonyEricsson** APIs.

---

## Quick Start

### Prerequisites

- **Rust toolchain** (1.85+ / Edition 2024) — install via [rustup.rs](https://rustup.rs/)
- **Linux display**: Wayland or X11 with OpenGL
- **Optional audio playback on Linux**: `pw-play` (PipeWire), `paplay` (PulseAudio), or `aplay` (ALSA)
- **Optional (only to rebuild the sample Java MIDlets)**: `javac` and `jar` (JDK 8+)

### Build & Run

```bash
# Clone the repository
git clone https://github.com/Soubhagyadev/RustJ2ME.git
cd RustJ2ME

# Launch the interactive Phone Emulator window with the built-in App Library
cargo run --release
```

### Launch a Specific Game or App

```bash
# Run any bundled sample MIDlet
cargo run --release -- examples/snake.jar
cargo run --release -- examples/cube3d.jar
cargo run --release -- examples/gamedemo.jar
cargo run --release -- examples/menuapp.jar

# Run your own J2ME phone game (.jar or .jad)
cargo run --release -- /path/to/game.jar --width 240 --height 320 --scale 1.5

# Inspect a JAR's manifest & MIDlets
cargo run -- examples/snake.jar --list

# Run headless and capture a PNG screenshot
cargo run -- examples/cube3d.jar --headless --frames 20 --screenshot cube3d.png
```

---

## Controls

| Physical Keyboard | Phone Keypad |
|---|---|
| Arrow Keys / `W A S D` | D-Pad Up / Down / Left / Right |
| `Enter` / `Space` / `Z` | Fire / Center (`OK`) |
| `Q` / `F1` | Left Softkey (`-6`) |
| `E` / `F2` / `Backspace` | Right Softkey (`-7`) |
| `0` – `9` | Phone Numpad `0` – `9` |
| `-` | `*` (`KEY_STAR`) |
| `=` / `/` | `#` (`KEY_POUND`) |
| Mouse click/drag on LCD | Touchscreen (`pointerPressed` / `Dragged` / `Released`) |

---

## Bundled Sample MIDlets

| JAR | MIDlet | Showcases |
|---|---|---|
| [`examples/snake.jar`](examples/snake/SnakeMIDlet.java) | Retro Snake | `Canvas`, `Thread`, `Graphics`, `Random`, `RecordStore` high score persistence, `Manager.playTone`, softkeys |
| [`examples/cube3d.jar`](examples/cube3d/Cube3DMIDlet.java) | M3G 3D Cube | JSR-184 M3G (`World`, `Camera`, `Light`, `Mesh`, `VertexBuffer`, `TriangleStripArray`, `Material`), `Manager.playTone` |
| [`examples/gamedemo.jar`](examples/gamedemo/GameApiMIDlet.java) | Game API Demo | MIDP 2.0 `GameCanvas`, `Sprite` transforms & collision, `TiledLayer`, `LayerManager`, `Image.createRGBImage` |
| [`examples/menuapp.jar`](examples/menuapp/MenuAppMIDlet.java) | J2ME Menu App | High-level LCDUI (`List`, `Form`, `Gauge`, `StringItem`, `Alert`), `CommandListener`, `try`/`catch` exceptions |

Rebuild all sample MIDlets and run the integration test suite:

```bash
./examples/build_examples.sh
cargo test
```

---

## Documentation

- [Architecture Guide](docs/ARCHITECTURE.md) — Internal design of the JVM, GC, 2D/3D renderers, audio engine, and GUI
- [API & JSR Compatibility Matrix](docs/API_SUPPORT.md) — Detailed list of supported CLDC, MIDP, M3G, MMAPI, JSR, and vendor APIs
- [User & Developer Usage Guide](docs/USAGE.md) — CLI flags, debugging with `--trace`, save paths, and building custom MIDlets
- [Contributing Guide](CONTRIBUTING.md) — How to set up, implement missing JSRs/opcodes, add tests, and submit pull requests

## License

This project is open source. See [LICENSE](LICENSE) for details.
