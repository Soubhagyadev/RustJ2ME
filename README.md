# RustJ2ME

A Java phone (J2ME) emulator written in Rust. Run classic `.jar` and `.jad` mobile games and apps on Windows, Linux, and macOS.

## Features

* Desktop window with a phone screen, clickable keypad, and full keyboard controls
* App library with real icons loaded from your `.jar` files
* Native system file and folder picker, plus drag and drop support
* Custom Java bytecode interpreter with threads, exceptions, and garbage collection
* 2D and 3D (M3G) software graphics rendering
* MIDI, WAV, and tone sound playback
* Persistent game saves (RecordStore) and sandboxed local file storage
* Tested with commercial games like Call of Duty 4 alongside bundled sample apps

## Download

Prebuilt binaries for Windows, Fedora Linux (`.rpm` and `.tar.gz`), and macOS are available on the [Releases page](https://github.com/Soubhagyadev/RustJ2ME/releases).

## Build From Source

You need [Rust](https://rustup.rs/) installed.

```bash
git clone https://github.com/Soubhagyadev/RustJ2ME.git
cd RustJ2ME
cargo run --release
```

To launch a specific game right away:

```bash
cargo run --release -- path/to/game.jar
```

To try one of the bundled examples:

```bash
cargo run --release -- examples/snake.jar
cargo run --release -- examples/cube3d.jar
cargo run --release -- examples/gamedemo.jar
cargo run --release -- examples/menuapp.jar
```

## Controls

| Keyboard | Phone Button |
|---|---|
| Arrow keys or W A S D | Up, Down, Left, Right |
| Enter, Space, or Z | OK / Fire |
| Q or F1 | Left Softkey |
| E or F2 | Right Softkey |
| Backspace or Delete | Clear |
| 0 to 9 | Number pad |
| Minus (`-`) | Star (`*`) |
| Equals (`=`) or Slash (`/`) | Pound (`#`) |
| Mouse click on screen | Touch input |

## Tests

```bash
cargo test
```

## Documentation

* [Usage Guide](docs/USAGE.md)
* [How It Works](docs/ARCHITECTURE.md)
* [Supported Java APIs](docs/API_SUPPORT.md)
* [Contributing](CONTRIBUTING.md)

## License

MIT. See [LICENSE](LICENSE).
