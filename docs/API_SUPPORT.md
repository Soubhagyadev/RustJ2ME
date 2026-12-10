# Supported Java APIs

Summary of what is currently implemented in RustJ2ME.

## Core Java (CLDC 1.1)

* `java.lang`: `Object`, `String`, `StringBuffer`, `StringBuilder`, `System`, `Runtime`, `Math`, `Thread`, `Runnable`, `Class` (including `getResourceAsStream`), primitive wrappers, and standard exceptions.
* `java.io`: `InputStream`, `OutputStream`, `ByteArrayInputStream`, `ByteArrayOutputStream`, `DataInputStream` (with `skip`, `mark`, `reset`, and `readUTF`), `DataOutputStream`, `InputStreamReader`, and `PrintStream`.
* `java.util`: `Vector`, `Stack`, `Hashtable`, `Enumeration`, `Random`, `Date`, `Calendar`, `TimeZone`, `Timer`, and `TimerTask`.

## Phone UI and Games (MIDP 2.0)

* `javax.microedition.midlet`: `MIDlet` lifecycle (`startApp`, `pauseApp`, `destroyApp`, `getAppProperty`, `notifyDestroyed`).
* `javax.microedition.lcdui`: `Display`, `Canvas`, `Graphics`, `Image` (PNG, JPEG, GIF, BMP, RGB arrays, mutable images, and all 8 transforms), `Font`, `Command`, `List`, `Form`, `Alert`, `TextBox`, `StringItem`, `ImageItem`, `TextField`, `Gauge`, and `ChoiceGroup`.
* `javax.microedition.lcdui.game`: `GameCanvas`, `Layer`, `LayerManager`, `Sprite` (frames, transforms, collisions), and `TiledLayer` (including animated tiles).
* `javax.microedition.rms`: `RecordStore` and `RecordEnumeration` saved to disk.

## Sound, 3D, and Extra APIs

* **Audio (JSR 135)**: `Manager.playTone`, WAV playback, and MIDI playback (Format 0 and 1). MP3, AMR, and video are not decoded yet.
* **3D Graphics (JSR 184 M3G)**: `Graphics3D`, `World`, `Group`, `Camera`, `Light`, `Mesh`, `VertexBuffer`, `VertexArray`, `TriangleStripArray`, `Appearance`, `Material`, `PolygonMode`, `Texture2D`, `Image2D`, `Background`, `Transform`, and `Loader` (image loading). Full binary `.m3g` scene file parsing is still basic.
* **Files (JSR 75)**: `Connector.open("file://...")`, `FileConnection`, and `FileSystemRegistry` inside a sandboxed folder.
* **Nokia UI**: `FullCanvas`, `DirectUtils`, `DirectGraphics`, `DeviceControl`, and `Sound`.
* **Mascot Capsule 3D**: `Graphics3D`, `AffineTrans`, `Vector3D`, `FigureLayout`, and `Util3D`.
* **Other Vendors and APIs**: Basic support or safe stubs for Samsung `AudioClip`, Siemens `Sound` and `Melody`, Motorola, Vodafone, Sony Ericsson, Bluetooth (JSR 82), and SMS (JSR 120).
