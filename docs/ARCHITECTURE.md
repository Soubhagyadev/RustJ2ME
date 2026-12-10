# Architecture Guide

This document describes the internal design of **RustJ2ME (`j2me-rust`)** and how a J2ME `.jar` / `.jad` package flows from disk to live 2D/3D video, audio, input, and storage.

## High-Level Data Flow

```text
  .jar / .jad
      │
      ▼
  [jar.rs]  ──► Parses MANIFEST.MF, discovers MIDlet-1..N, loads .class & resources
      │
      ▼
  [classfile.rs] ──► Decodes constant pool, Modified UTF-8, fields, methods, Code & ExceptionTable
      │
      ▼
  [vm/mod.rs + vm/interpreter.rs]
      ├── Cooperative Green-Thread Scheduler (Thread.sleep, wait/notify, Timer)
      ├── Full JVM Bytecode Interpreter (~200 opcodes + exception unwinding)
      ├── [vm/heap.rs] Object/Array Arena + Mark-and-Sweep GC
      └── [vm/natives/*] Native Method Bridges:
            ├── cldc.rs    (java.lang, java.io, java.util)
            ├── midp.rs    (MIDlet, LCDUI, Game API, RMS, MMAPI)
            ├── m3g.rs     (JSR-184 M3G 3D + Mascot Capsule Micro3D v3)
            ├── nokia.rs   (com.nokia.mid.ui / sound)
            └── vendors.rs (JSR-75 FileConnection, JSR-82, JSR-120, Siemens/Samsung/...)
                    │
      ┌─────────────┼─────────────┬──────────────┐
      ▼             ▼             ▼              ▼
  [graphics.rs]  [m3g.rs]    [audio.rs]      [rms.rs]
  2D ARGB32     Software 3D  MIDI/WAV/Tone  Persistent
  Renderer      Rasterizer   PCM Synth      RecordStore
      │             │
      └──────┬──────┘
             ▼
         [gui.rs]
  eframe/egui Interactive Phone Window + Virtual Keypad + VM Inspector
```

---

## Module Breakdown

### 1. Package & Class Loading (`src/jar.rs`, `src/classfile.rs`)
- **`JarPackage`** unpacks ZIP/JAR entries into memory using `zip` (DEFLATE), parses `META-INF/MANIFEST.MF` including RFC-822 continuation lines, merges sibling or primary `.jad` properties, and extracts `MIDlet-1..32` entries.
- **`ClassFile::parse`** reads JVM `.class` binaries (magic `0xCAFEBABE`, Java 1.1 through modern versions), decoding JVM Modified UTF-8 (including `0xC0 0x80` embedded NULs), `ConstantValue`, `Code`, `ExceptionTable`, and `LineNumberTable`.

### 2. Virtual Machine & Scheduler (`src/vm/mod.rs`, `src/vm/interpreter.rs`, `src/vm/value.rs`)
- **Type Representation (`Value`)**: Strongly typed enum (`Int(i32)`, `Long(i64)`, `Float(f32)`, `Double(f64)`, `Ref(Option<ObjRef>)`, `ReturnAddress(usize)`). Category-2 types (`long`, `double`) occupy two local variable slots while remaining compact on the operand stack, with JVM-spec-accurate `pop2`, `dup_x2`, `dup2`, `dup2_x1`, `dup2_x2`.
- **Class Hierarchy & Method Resolution**: Both JAR bytecode classes (`LoadedClass::Java`) and builtin CLDC/MIDP/M3G/vendor classes (`LoadedClass::Builtin`) share a unified inheritance and interface lookup table. User subclasses (e.g., `class MyGame extends GameCanvas implements Runnable`) inherit fields, superclass chains, and native backing state seamlessly.
- **Class Initialization (`<clinit>`)**: Triggered lazily on `new`, `getstatic`, `putstatic`, or `invokestatic`, initializing superclasses first, populating `ConstantValue` static fields, and executing `<clinit>()V`.
- **Exception Unwinding**: `athrow` and runtime/native exceptions (`EX:<Class>:<message>`) unwind call frames, matching `start_pc <= throw_pc < end_pc` and subtype checks against `catch_type`, or printing a stack trace if uncaught.
- **Green Threads**: `Vm::tick(instructions_per_thread)` dispatches queued input events, wakes sleeping or timed-waiting threads, triggers due `java.util.Timer` tasks, executes bounded instruction slices round-robin across runnable threads, repaints dirty `Displayable`s, and triggers GC at safe points.

### 3. Heap & Mark-and-Sweep Garbage Collector (`src/vm/heap.rs`)
- All Java objects and typed arrays live in an indexed arena (`Vec<Option<HeapEntry>>`) with a slot `free_list`.
- Builtin Java classes store rich Rust state inside `NativeData` alongside ordinary Java instance `fields`, allowing user subclasses to freely attach custom fields.
- **`Vm::collect_garbage()`** runs a BFS mark phase starting from all VM roots:
  - Every thread's `java_obj`, call frames (`locals`, `stack`, `monitor`, `last_return`)
  - All `static_fields`, `class_objects`, and interned strings
  - Active runtime handles (`midlet_obj`, `display_obj`, `current_displayable`, `g3d_obj`, `g3d.bound_graphics`, `mascot_g3d_obj`, `timers`)
- Unreachable heap entries are swept to `None` and returned to `free_list`. Automatic GC runs at safe points in `Vm::tick` every 8,192 allocations and explicitly on `System.gc()` / `Runtime.gc()`.

### 4. 2D Software Graphics Engine (`src/graphics.rs`)
- Operates on ARGB32 `Surface` buffers (`Vec<u32>`).
- `GraphicsState` tracks translation offsets, clipping rectangles (`setClip` / `clipRect`), color, stroke style (`SOLID` / `DOTTED`), and active `FontSpec`.
- Implements all MIDP drawing primitives (`fillRect`, `drawRect`, `drawRoundRect`, `fillRoundRect`, `drawLine`, `drawArc`, `fillArc`, `fillTriangle`, `fillPolygon`, `copyArea`, `drawRGB`), anchor calculations (`TOP`/`BOTTOM`/`VCENTER`/`BASELINE` + `LEFT`/`RIGHT`/`HCENTER`), all 8 `Sprite.TRANS_*` rotations/mirrors, image decoding (PNG/JPEG/GIF/BMP via `image`), and a crisp built-in 8×8 pixel font.
- High-level LCDUI screens (`List`, `Form`, `Alert`, `TextBox`) and the softkey command bar are rendered directly onto the framebuffer in `Vm::render_high_level_displayable`.

### 5. 3D Software Rasterizer (`src/m3g.rs`, `src/vm/natives/m3g.rs`)
- Pure-Rust 4×4 row-major matrix math (`Mat4`), perspective & parallel projection matrices, and hierarchical scene graph traversal (`World` → `Group` → `Mesh` / `Camera` / `Light`).
- Per-pixel depth Z-buffer (`Vec<f32>`), screen-space backface culling (`CULL_BACK` / `CULL_FRONT` / `CULL_NONE`), ambient + directional vertex lighting, Gouraud RGB color interpolation, and perspective-correct UV texture sampling.
- Also backs Mascot Capsule Micro3D v3 (`com.mascotcapsule.micro3d.v3.*`).

### 6. Pure-Rust Audio Engine (`src/audio.rs`)
- Runs a background mixer thread producing 44.1 kHz signed 16-bit PCM with zero C/ALSA header dependencies.
- Supports:
  - **Tone synthesis** (`Sine`, `Square`, `Triangle`, `Sawtooth`, `Noise`) with smooth attack/release envelopes for `Manager.playTone`, Nokia `Sound`, and Siemens `Sound`.
  - **Standard MIDI File (SMF Format 0 & 1)** parser with VLQ delta times, tempo map (`FF 51`), program changes, and 16-channel polyphony (including channel-9 percussion).
  - **RIFF WAVE PCM** decoder (8-bit unsigned and 16-bit signed, mono/stereo, resampled to 44.1 kHz).
- Auto-detects `pw-play` (PipeWire), `paplay` (PulseAudio), or `aplay` (ALSA) at runtime and falls back cleanly to silent mode in headless/CI environments.

### 7. Desktop Frontend (`src/gui.rs`, `src/main.rs`)
- Built on `eframe` / `egui` (`glow` OpenGL backend with Wayland + X11 support).
- Uploads `vm.screen.pixels` to an `egui::TextureHandle` with `TextureOptions::NEAREST` each frame for razor-sharp pixel art.
- Maps both physical keyboard events and clickable virtual phone buttons into `Vm::enqueue_key_pressed` / `enqueue_key_released`, updating `KeyState` for `GameCanvas.getKeyStates()` and dispatching `Canvas.keyPressed` / `keyReleased` callbacks.
