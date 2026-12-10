# How It Works

![RustJ2ME Architecture](architecture.svg)

RustJ2ME is split into small, focused Rust modules under `src/`.

## Module Overview

* `src/jar.rs`: Opens `.jar` and `.jad` files, reads `META-INF/MANIFEST.MF`, finds the main MIDlet class, and loads game resources (images, sounds, data files).
* `src/classfile.rs`: Parses Java `.class` files into constant pools, fields, methods, bytecode arrays, and exception tables.
* `src/vm/mod.rs` and `src/vm/interpreter.rs`: Loads classes, initializes static fields, schedules Java threads, handles exceptions, and runs Java bytecode instructions.
* `src/vm/heap.rs`: Stores Java objects and arrays and runs garbage collection to free unused objects.
* `src/vm/natives/`: Implements the Java standard library and phone APIs in Rust:
  * `cldc.rs`: `java.lang`, `java.io`, and `java.util`
  * `midp.rs`: `MIDlet`, LCDUI screens and canvas, 2D Game API, RecordStore saves, and media players
  * `m3g.rs`: JSR 184 3D graphics and Mascot Capsule 3D
  * `nokia.rs`: Nokia UI and sound APIs
  * `vendors.rs`: JSR 75 file access, Bluetooth and SMS stubs, and Siemens, Samsung, Motorola, and Sony Ericsson APIs
* `src/graphics.rs`: Software 2D renderer for drawing shapes, text, images, rotations, clipping, and menus onto the phone framebuffer.
* `src/m3g.rs`: Software 3D renderer with depth buffering, perspective projection, lighting, and texture mapping.
* `src/audio.rs`: Software sound mixer that plays tones, WAV files, and MIDI music.
* `src/rms.rs`: Reads and writes persistent RecordStore save files on disk.
* `src/keypad.rs`: Maps keyboard and virtual keypad presses to J2ME key codes and game actions.
* `src/gui.rs` and `src/main.rs`: Desktop window built with `eframe` and `egui`, plus command line argument handling.

## Execution Loop

Each frame (~60 times per second):

1. Keyboard and mouse events are converted into J2ME key and pointer events and delivered to the active screen.
2. Sleeping threads and scheduled timers whose wait time has elapsed are woken up.
3. Each runnable Java thread executes a slice of bytecode instructions.
4. If the app requested a repaint, the emulator calls `paint(Graphics)` (or draws the active menu screen) into the framebuffer.
5. Garbage collection runs periodically between frames to reclaim unreachable objects.
6. The desktop window displays the updated framebuffer.
