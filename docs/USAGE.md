# Usage Guide

## Desktop Window

Start the emulator with:

```bash
cargo run --release
```

From the window you can:

1. Click **Open JAR...** to pick any `.jar` or `.jad` file using your system file dialog.
2. Click **File Browser...** to pick a folder of games and load them into the left library panel.
3. Drag and drop any `.jar` file directly onto the window.
4. Click any game in the left library panel to launch it.
5. Change the phone screen size (`128x160`, `176x208`, `240x320`, `360x640`), zoom level, audio volume, pause, restart, or save a PNG screenshot from the top bar.

## Command Line Options

```text
j2me-rust [OPTIONS] [JAR]

Arguments:
  [JAR]  Optional path to a .jar or .jad file

Options:
      --width <WIDTH>            Screen width in pixels (default: 240)
      --height <HEIGHT>          Screen height in pixels (default: 320)
      --scale <SCALE>            Window zoom factor (default: 1.5)
      --midlet <MIDLET>          Run a specific MIDlet class instead of MIDlet 1
      --list                     Print the JAR manifest and MIDlet list
      --headless                 Run without opening a window
      --frames <FRAMES>          Number of frames to run in headless mode (default: 60)
      --screenshot <SCREENSHOT>  Save a PNG screenshot at the end of a headless run
      --trace                    Print native API calls to stderr for debugging
```

## Examples

Run a 176x208 game at 2x zoom:

```bash
cargo run --release -- game.jar --width 176 --height 208 --scale 2
```

Inspect what is inside a JAR:

```bash
cargo run -- game.jar --list
```

Debug a game that fails to start by logging Java API calls:

```bash
cargo run -- game.jar --trace
```

Run headless and capture a screenshot:

```bash
cargo run -- examples/snake.jar --headless --frames 20 --screenshot snake.png
```

## Save Data Locations

Game saves are stored per app in your user data folder:

* Linux: `~/.local/share/j2me-rust/rms/`
* Windows: `%APPDATA%\j2me-rust\rms\`

Local files created through JSR 75 FileConnection are kept inside `j2me-rust/fs/` in the same directory so games cannot access arbitrary files on your computer.

## Building Sample MIDlets

If you have JDK 8 or newer installed (`javac` and `jar`), you can rebuild the four bundled sample games with:

```bash
./examples/build_examples.sh
```
