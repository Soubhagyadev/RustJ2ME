# Contributing to RustJ2ME

Thank you for your interest in contributing to **RustJ2ME**! Whether you are fixing a JVM opcode edge case, implementing a missing JSR or vendor API, improving the 3D rasterizer or MIDI synthesizer, or enhancing the desktop GUI, contributions are very welcome.

---

## Development Setup

1. **Install Rust** (1.85+ / Edition 2024): https://rustup.rs/
2. **Fork and clone** the repository:
   ```bash
   git clone https://github.com/<your-username>/RustJ2ME.git
   cd RustJ2ME
   ```
3. **Build and run the test suite**:
   ```bash
   cargo test
   ```
4. *(Optional)* If you modify or add sample MIDlets under `examples/`, ensure `javac` and `jar` (JDK 8+) are installed and rebuild them with:
   ```bash
   ./examples/build_examples.sh
   ```

---

## How to Contribute

### Implementing a Missing CLDC / MIDP / JSR / Vendor Method

1. **Reproduce & trace** the missing method by running the target JAR with `--trace`:
   ```bash
   cargo run -- path/to/game.jar --trace
   ```
2. **Register the class hierarchy** (if new) in `src/vm/natives/mod.rs` inside `register_builtins(vm)` using `reg(vm, class_name, super_class, interfaces, is_interface)`.
3. **Add backing state** (if the class holds native data) as a variant on `NativeData` in `src/vm/heap.rs`, and **remember to trace any inner `ObjRef`s** inside `NativeData::trace_refs` so the Mark-and-Sweep garbage collector does not prematurely collect referenced objects!
4. **Implement the native dispatch** in the appropriate module:
   - `src/vm/natives/cldc.rs` — `java.lang.*`, `java.io.*`, `java.util.*`
   - `src/vm/natives/midp.rs` — `javax.microedition.{midlet,lcdui,lcdui.game,rms,media}.*`
   - `src/vm/natives/m3g.rs` — `javax.microedition.m3g.*` & `com.mascotcapsule.micro3d.v3.*`
   - `src/vm/natives/nokia.rs` — `com.nokia.mid.*`
   - `src/vm/natives/vendors.rs` — JSR-75/82/120 & Siemens/Samsung/Motorola/Vodafone/SonyEricsson APIs
5. **Throw Java exceptions cleanly** from native functions by returning:
   ```rust
   Err("EX:java/lang/IllegalArgumentException:reason".into())
   ```
   The bytecode interpreter catches the `EX:` prefix and unwinds the Java call stack through matching `try`/`catch` handlers.

### Adding Tests

- Add unit tests in the relevant module or end-to-end MIDlet tests in `tests/emulator_tests.rs`.
- Always use `EmulatorConfig { rms_in_memory: true, enable_audio: false, .. }` in automated tests so tests remain deterministic, isolated, and headless-safe.

---

## Code Style & Quality Guidelines

- Run `cargo fmt` before committing.
- Ensure `cargo check --all-targets` produces **zero warnings**.
- Ensure `cargo test` passes completely.
- Keep commits focused and descriptive (e.g., `m3g: add binary .m3g scene section loader`, `audio: add SoundFont envelope support`).
- Do **not** commit copyrighted commercial `.jar` game files or proprietary assets into the repository.

---

## Submitting a Pull Request

1. Create a feature branch from `main`:
   ```bash
   git checkout -b feat/your-feature-name
   ```
2. Commit your changes with clear messages.
3. Push to your fork and open a Pull Request against `Soubhagyadev/RustJ2ME` describing:
   - What problem or JSR/API the PR addresses
   - How you tested it (including any new unit/integration tests)
   - Any screenshots if your change affects 2D/3D rendering or the GUI

---

## High-Impact Areas to Help With

- Full binary `.m3g` scene file parser (`javax.microedition.m3g.Loader`)
- Mascot Capsule `.mbac` / `.mtra` 3D mesh & animation loading
- Additional audio decoders (MP3, AMR-NB, Nokia OTA ringtones)
- Extra MIDP/Nokia/SonyEricsson/Siemens vendor APIs discovered while testing real-world `.jar` games
- Cross-platform audio sinks (CoreAudio on macOS, WASAPI on Windows)
