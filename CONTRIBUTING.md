# Contributing

Contributions are welcome, whether you are fixing a bug in a game, adding a missing Java API, improving sound or 3D rendering, or polishing the desktop window.

## Setup

1. Install Rust from https://rustup.rs/.
2. Fork and clone the repository:
   ```bash
   git clone https://github.com/<your-username>/RustJ2ME.git
   cd RustJ2ME
   ```
3. Run the tests:
   ```bash
   cargo test
   ```

## Adding a Missing Java API

If a game fails or misses behavior because of a Java method:

1. Run the game with tracing enabled to see what it calls:
   ```bash
   cargo run -- path/to/game.jar --trace
   ```
2. Register any new built in class in `src/vm/natives/mod.rs` inside `register_builtins`.
3. If the class needs internal Rust state, add a variant to `NativeData` in `src/vm/heap.rs` and list any object references inside `NativeData::trace_refs` so the garbage collector keeps them alive.
4. Implement the methods in the matching file under `src/vm/natives/`:
   * `cldc.rs` for `java.*`
   * `midp.rs` for `javax.microedition.*`
   * `m3g.rs` for M3G and Mascot Capsule 3D
   * `nokia.rs` for `com.nokia.mid.*`
   * `vendors.rs` for JSR 75, JSR 82, JSR 120, and other phone vendors
5. To throw a Java exception from Rust, return `Err("EX:java/lang/SomeException:message".into())`.

## Before Opening a Pull Request

* Run `cargo fmt`
* Make sure `cargo check --all-targets` has no warnings
* Make sure `cargo test` passes
* Add a test in `tests/emulator_tests.rs` for new features or bug fixes
* Do not commit commercial `.jar` games or copyrighted files
