# API & JSR Compatibility Matrix

This document summarizes the Java ME packages, JSRs, and vendor extensions supported by **RustJ2ME**.

| Legend | Meaning |
|---|---|
| **Full / Core** | Core functionality implemented and tested |
| **Partial** | Commonly used subset implemented; advanced edge cases may be stubbed |
| **Stub** | Safe no-op / minimal stub so apps checking for the API do not crash |

---

## Core Profiles

### CLDC 1.1 (JSR-139)

| Package | Classes | Status | Notes |
|---|---|---|---|
| `java.lang` | `Object`, `String`, `StringBuffer`, `StringBuilder`, `System`, `Runtime`, `Math`, `Thread`, `Runnable`, `Class`, `Throwable`, `Exception`, `RuntimeException`, `Error`, all standard exception subclasses, primitive wrappers (`Integer`, `Long`, `Short`, `Byte`, `Float`, `Double`, `Boolean`, `Character`) | **Full / Core** | UTF-16 exact `String` indexing, `Class.getResourceAsStream`, `System.arraycopy`, `System.gc()`, green threads (`sleep`, `yield`, `wait`/`notify`) |
| `java.io` | `InputStream`, `OutputStream`, `ByteArrayInputStream`, `ByteArrayOutputStream`, `DataInputStream`, `DataOutputStream`, `Reader`, `InputStreamReader`, `PrintStream`, `IOException`, `EOFException` | **Full / Core** | Includes Modified UTF-8 `readUTF` / `writeUTF` |
| `java.util` | `Vector`, `Stack`, `Hashtable`, `Enumeration`, `Random`, `Date`, `Calendar`, `TimeZone`, `Timer`, `TimerTask` | **Full / Core** | Exact Java 48-bit LCG in `Random` |

### MIDP 2.0 (JSR-118)

| Package | Classes | Status | Notes |
|---|---|---|---|
| `javax.microedition.midlet` | `MIDlet`, `MIDletStateChangeException` | **Full / Core** | `startApp`, `pauseApp`, `destroyApp`, `getAppProperty`, `notifyDestroyed` |
| `javax.microedition.lcdui` | `Display`, `Displayable`, `Canvas`, `Graphics`, `Image`, `Font`, `Command`, `CommandListener`, `Screen`, `Form`, `List`, `Alert`, `AlertType`, `TextBox`, `Ticker`, `Item`, `StringItem`, `ImageItem`, `TextField`, `Gauge`, `ChoiceGroup` | **Full / Core** | Full 2D primitives, anchors, transforms, alpha blending (`drawRGB`), PNG/JPEG/GIF/BMP decoding, high-level UI & softkey rendering |
| `javax.microedition.lcdui.game` | `GameCanvas`, `Layer`, `LayerManager`, `Sprite`, `TiledLayer` | **Full / Core** | Offscreen buffer, `getKeyStates`, frame sequences, transforms, bounding-box collisions, animated tiles |
| `javax.microedition.rms` | `RecordStore`, `RecordEnumeration`, RMS exceptions | **Full / Core** | Persisted to `~/.local/share/j2me-rust/rms/<suite>/` |
| `javax.microedition.io` | `Connector`, `Connection`, `StreamConnection`, `HttpConnection` | **Partial** | `file://` URLs supported via sandboxed JSR-75; network URLs disabled offline |

---

## Optional JSRs

| JSR | Package | Status | Notes |
|---|---|---|---|
| **JSR-135 (MMAPI)** | `javax.microedition.media.*` (`Manager`, `Player`, `VolumeControl`) | **Partial** | Real audio synthesis for `playTone`, MIDI SMF (`.mid` Format 0 & 1), and RIFF WAV PCM; MP3/AMR/video not yet decoded |
| **JSR-184 (M3G 3D)** | `javax.microedition.m3g.*` (`Graphics3D`, `World`, `Group`, `Camera`, `Light`, `Mesh`, `VertexBuffer`, `VertexArray`, `TriangleStripArray`, `Appearance`, `Material`, `PolygonMode`, `Texture2D`, `Image2D`, `Background`, `Transform`, `Loader`) | **Partial** | Software 3D rasterizer with Z-buffer, perspective/parallel projection, directional/ambient lighting, backface culling, UV texture mapping; binary `.m3g` scene deserialization is minimal |
| **JSR-75 (FileConnection)** | `javax.microedition.io.file.*` (`FileConnection`, `FileSystemRegistry`) | **Full / Core** | Sandboxed to `~/.local/share/j2me-rust/fs/`; supports `create`, `mkdir`, `delete`, `exists`, `list`, `openInputStream`, `openOutputStream`, `openDataInputStream`, `openDataOutputStream` |
| **JSR-82 (Bluetooth)** | `javax.bluetooth.*` (`LocalDevice`, `DiscoveryAgent`) | **Stub** | Safe offline stub |
| **JSR-120 (WMA/SMS)** | `javax.wireless.messaging.*` | **Stub** | Safe offline stub |

---

## Vendor Extensions

| Vendor | Package | Status | Notes |
|---|---|---|---|
| **Nokia** | `com.nokia.mid.ui.*` (`FullCanvas`, `DirectUtils`, `DirectGraphics`, `DeviceControl`), `com.nokia.mid.sound.Sound` | **Full / Core** | ARGB drawing, polygons, triangles, Nokia image flips/rotations, tone & WAV playback |
| **Mascot Capsule** | `com.mascotcapsule.micro3d.v3.*` (`Graphics3D`, `AffineTrans`, `Vector3D`, `FigureLayout`, `Util3D`, etc.) | **Partial** | Fixed-point math (`Util3D`), transforms, and `Graphics3D` target binding; `.mbac`/`.mtra` binary figure loading planned |
| **Samsung** | `com.samsung.util.*` (`AudioClip`, `Vibration`, `LCDLight`) | **Partial** | MIDI/WAV playback via `AudioClip` |
| **Siemens** | `com.siemens.mp.game.*` (`Sound`, `Melody`, `Light`, `Vibrator`, `ExtendedImage`) | **Partial** | Tone playback via `Sound.playTone` and `Melody.play` |
| **Motorola / Vodafone / SonyEricsson** | `com.motorola.*`, `com.vodafone.*`, `com.sonyericsson.*` | **Stub** | Graceful fallback stubs |
