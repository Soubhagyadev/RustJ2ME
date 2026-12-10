# User & Developer Usage Guide

## Running the Desktop Phone Emulator

Launch the interactive GUI window directly:

```bash
cargo run --release
```

From the GUI you can:
1. Click **Launch** on any game listed in the left **Apps & Games** library (automatically scans `examples/`).
2. **Drag and drop** any `.jar` or `.jad` file from your file manager onto the emulator window.
3. Paste a path into **Load JAR Path**, or change the **Dir** field and click **Rescan** to browse a folder of games.
4. Play using your **keyboard** or by clicking the **virtual phone keypad** below the LCD screen.
5. Change phone resolution (`128×160`, `176×208`, `240×320`, `360×640`), zoom level (`1×`, `1.5×`, `2×`), audio mute/volume, take PNG screenshots, pause/restart, or inspect live VM/GC/console output.

---

## CLI Reference

```text
j2me-rust [OPTIONS] [JAR]

Arguments:
  [JAR]  Optional path to a .jar or .jad J2ME app/game (omit to open the App Library GUI)

Options:
      --width <WIDTH>            Screen width in pixels [default: 240]
      --height <HEIGHT>          Screen height in pixels [default: 320]
      --scale <SCALE>            Display zoom factor in GUI mode [default: 1.5]
      --midlet <MIDLET>          Override MIDlet main class name (otherwise uses MIDlet-1)
      --list                     Inspect JAR manifest and list MIDlets without launching
      --headless                 Run in headless mode (no GUI window)
      --frames <FRAMES>          Number of frames to run in headless mode [default: 60]
      --screenshot <SCREENSHOT>  Optional PNG path to save a screenshot after headless frames
      --trace                    Trace native CLDC/MIDP/M3G calls to stderr
  -h, --help                     Print help
  -V, --version                  Print version
```

### Common Examples

```bash
# Launch a 176x208 Nokia S60 game at 2x scale
cargo run --release -- my_nokia_game.jar --width 176 --height 208 --scale 2

# Launch a specific MIDlet inside a multi-MIDlet JAR
cargo run --release -- suite.jar --list
cargo run --release -- suite.jar --midlet com.example.SecondMIDlet

# Debug a game that misbehaves by tracing native API calls
cargo run -- my_game.jar --trace

# Automated headless smoke test + PNG screenshot capture
cargo run -- examples/snake.jar --headless --frames 30 --screenshot out.png
```

---

## Save Data & Sandboxed Storage

- **MIDP RecordStore (RMS)** saves are persisted per suite under:
  ```text
  $XDG_DATA_HOME/j2me-rust/rms/<SuiteName>/<StoreName>.rms
  # (defaults to ~/.local/share/j2me-rust/rms/<SuiteName>/)
  ```
- **JSR-75 FileConnection** files (`file:///root1/...`) are sandboxed under:
  ```text
  $XDG_DATA_HOME/j2me-rust/fs/
  # (defaults to ~/.local/share/j2me-rust/fs/)
  ```
- In `--headless` mode and `cargo test`, RMS uses in-memory storage and FileConnection uses a temporary directory so tests never touch user save data.

---

## Building Your Own J2ME MIDlets

You can compile standard Java MIDlets using JDK 8+ against the lightweight compile-time stubs in `examples/sdk_stubs/`:

```bash
# Compile stubs once
javac --release 8 -d build/stubs $(find examples/sdk_stubs -name '*.java')

# Compile your MIDlet
javac --release 8 -cp build/stubs -d build/myapp MyMIDlet.java

# Package with a MANIFEST.MF containing MIDlet-1
jar cfm myapp.jar META-INF/MANIFEST.MF -C build/myapp .

# Run in RustJ2ME
cargo run --release -- myapp.jar
```

A minimal `META-INF/MANIFEST.MF`:

```text
Manifest-Version: 1.0
MIDlet-Name: My App
MIDlet-Vendor: Me
MIDlet-Version: 1.0.0
MIDlet-1: My App, , MyMIDlet
MicroEdition-Configuration: CLDC-1.1
MicroEdition-Profile: MIDP-2.0
```
