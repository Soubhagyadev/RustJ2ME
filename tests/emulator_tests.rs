use std::path::PathBuf;
use std::time::Duration;

use j2me_rust::jar::JarPackage;
use j2me_rust::keypad;
use j2me_rust::rms::RmsManager;
use j2me_rust::vm::{EmulatorConfig, Vm};

fn example_jar(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("examples")
        .join(name)
}

#[test]
fn test_snake_midlet_runs_renders_and_handles_input() {
    let pkg = JarPackage::from_file(example_jar("snake.jar")).expect("load snake.jar");
    assert_eq!(pkg.suite_name(), "Retro Snake");
    assert_eq!(pkg.midlets.len(), 1);
    assert_eq!(pkg.midlets[0].class_name, "SnakeMIDlet");

    let mut vm = Vm::new(
        pkg,
        EmulatorConfig {
            screen_width: 240,
            screen_height: 320,
            rms_in_memory: true,
            trace_natives: false,
            enable_audio: false,
        },
    )
    .expect("create vm");

    vm.start_midlet(None).expect("start SnakeMIDlet");
    for _ in 0..8 {
        vm.tick(20_000);
        std::thread::sleep(Duration::from_millis(20));
    }

    assert!(vm.last_error.is_none(), "VM error: {:?}", vm.last_error);
    assert!(vm.paint_count >= 1, "Expected at least 1 paint");
    assert!(vm.total_instructions > 500, "Expected bytecode execution");

    // Verify rendered colors from SnakeCanvas.paint()
    let has_bg = vm.screen.pixels.contains(&0xFF0F172A);
    let has_snake = vm.screen.pixels.contains(&0xFF22C55E) || vm.screen.pixels.contains(&0xFF86EFAC);
    let has_food = vm.screen.pixels.contains(&0xFFEF4444);
    assert!(has_bg, "Expected slate background color 0xFF0F172A");
    assert!(has_snake, "Expected green snake pixels");
    assert!(has_food, "Expected red food pixels");

    let before = vm.screen.pixels.clone();
    // Steer snake down and advance time past 110ms sleep so snake moves
    vm.enqueue_key_pressed(keypad::KEY_DOWN);
    vm.enqueue_key_released(keypad::KEY_DOWN);
    for _ in 0..10 {
        vm.tick(20_000);
        std::thread::sleep(Duration::from_millis(25));
    }
    assert!(vm.last_error.is_none(), "VM error after input: {:?}", vm.last_error);
    assert_ne!(before, vm.screen.pixels, "Expected snake to move and update framebuffer");
}

#[test]
fn test_gamedemo_midp2_sprites_tiledlayer_and_collision() {
    let pkg = JarPackage::from_file(example_jar("gamedemo.jar")).expect("load gamedemo.jar");
    let mut vm = Vm::new(
        pkg,
        EmulatorConfig {
            screen_width: 240,
            screen_height: 320,
            rms_in_memory: true,
            trace_natives: false,
            enable_audio: false,
        },
    )
    .expect("create vm");

    vm.start_midlet(None).expect("start GameApiMIDlet");

    // Hold RIGHT so player sprite moves from x=20 toward target at x=60
    vm.enqueue_key_pressed(keypad::KEY_RIGHT);
    for _ in 0..25 {
        vm.tick(20_000);
        std::thread::sleep(Duration::from_millis(20));
    }
    vm.enqueue_key_released(keypad::KEY_RIGHT);

    assert!(vm.last_error.is_none(), "VM error: {:?}", vm.last_error);
    assert!(vm.paint_count >= 1, "Expected flushGraphics paints");
    assert!(
        vm.stdout_log.iter().any(|l| l.starts_with("COLLISION:")),
        "Expected Sprite collision event, got stdout: {:?}",
        vm.stdout_log
    );

    // Check rendered sprite/tile colors
    let has_tile = vm.screen.pixels.contains(&0xFF1E293B);
    let has_hero =
        vm.screen.pixels.contains(&0xFF38BDF8) || vm.screen.pixels.contains(&0xFFFACC15);
    let has_target = vm.screen.pixels.contains(&0xFFEF4444);
    assert!(has_tile, "Expected TiledLayer pixels");
    assert!(has_hero, "Expected player Sprite pixels");
    assert!(has_target, "Expected target Sprite pixels");
}

#[test]
fn test_menuapp_lcdui_list_form_and_exceptions() {
    let pkg = JarPackage::from_file(example_jar("menuapp.jar")).expect("load menuapp.jar");
    let mut vm = Vm::new(
        pkg,
        EmulatorConfig {
            screen_width: 240,
            screen_height: 320,
            rms_in_memory: true,
            trace_natives: false,
            enable_audio: false,
        },
    )
    .expect("create vm");

    vm.start_midlet(None).expect("start MenuAppMIDlet");
    vm.tick(20_000);
    assert!(vm.stdout_log.iter().any(|l| l == "MENU_READY:MIDP-2.0"));

    // Select item 0 ("System Info") -> opens Form
    vm.enqueue_key_pressed(keypad::KEY_FIRE);
    vm.tick(20_000);
    assert!(vm.stdout_log.iter().any(|l| l == "OPENED_INFO"));

    // Press left softkey ("Back") -> back to List
    vm.enqueue_key_pressed(keypad::KEY_SOFT_LEFT);
    vm.tick(20_000);

    // Navigate down to item 1 ("Run Self Test") and press FIRE
    vm.enqueue_key_pressed(keypad::KEY_DOWN);
    vm.enqueue_key_pressed(keypad::KEY_FIRE);
    vm.tick(20_000);

    assert!(vm.last_error.is_none(), "VM error: {:?}", vm.last_error);
    assert!(
        vm.stdout_log.iter().any(|l| l == "SELFTEST:OK:42"),
        "Expected caught ArithmeticException self-test output, got: {:?}",
        vm.stdout_log
    );
}

#[test]
fn test_rms_persistence_roundtrip() {
    let tmp = std::env::temp_dir().join(format!("j2me_rust_rms_test_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);

    {
        let mut rms = RmsManager::new(Some(tmp.clone()));
        rms.open_store("HighScores", true).unwrap();
        let id1 = rms.add_record("HighScores", vec![1, 2, 3, 4]).unwrap();
        assert_eq!(id1, 1);
        rms.set_record("HighScores", 1, vec![9, 8, 7]).unwrap();
    }

    {
        let rms = RmsManager::new(Some(tmp.clone()));
        assert_eq!(rms.get_num_records("HighScores").unwrap(), 1);
        assert_eq!(rms.get_record("HighScores", 1).unwrap(), vec![9, 8, 7]);
    }

    let _ = std::fs::remove_dir_all(&tmp);
}

#[test]
fn test_cube3d_m3g_renders_3d_scene_and_plays_audio() {
    let pkg = JarPackage::from_file(example_jar("cube3d.jar")).expect("load cube3d.jar");
    let mut vm = Vm::new(
        pkg,
        EmulatorConfig {
            screen_width: 240,
            screen_height: 320,
            rms_in_memory: true,
            trace_natives: false,
            enable_audio: false,
        },
    )
    .expect("create vm");

    vm.start_midlet(None).expect("start Cube3DMIDlet");
    for _ in 0..5 {
        vm.tick(30_000);
        std::thread::sleep(Duration::from_millis(20));
    }
    assert!(vm.last_error.is_none(), "M3G error: {:?}", vm.last_error);
    assert!(vm.stdout_log.iter().any(|l| l == "M3G_READY"));
    assert!(vm.paint_count >= 1);

    // Verify 3D cube pixels were rasterized (pixels other than background 0xFF0B1120 and text)
    let non_bg_center = (80..240)
        .flat_map(|y| (40..200).map(move |x| (x, y)))
        .filter(|&(x, y)| vm.screen.get_pixel(x, y) != 0xFF0B1120)
        .count();
    assert!(
        non_bg_center > 2000,
        "Expected substantial 3D cube rasterized area in viewport center, got {non_bg_center} pixels"
    );

    let frame1 = vm.screen.pixels.clone();
    // Trigger tone via FIRE key and let cube rotate
    vm.enqueue_key_pressed(keypad::KEY_FIRE);
    vm.enqueue_key_released(keypad::KEY_FIRE);
    for _ in 0..8 {
        vm.tick(30_000);
        std::thread::sleep(Duration::from_millis(20));
    }
    assert!(vm.stdout_log.iter().any(|l| l == "TONE:1"));
    assert!(vm.audio.tones_played >= 1);
    assert_ne!(frame1, vm.screen.pixels, "Expected 3D cube to rotate across frames");
}

#[test]
fn test_audio_synth_midi_and_wav_decoding() {
    use j2me_rust::audio::{AudioEngine, decode_wav, parse_midi_smf};

    let mut engine = AudioEngine::new(false);
    engine.play_tone(69, 100, 80); // A4 440Hz
    let samples = engine.render_samples(512);
    assert!(
        samples.iter().any(|&s| s.abs() > 1000),
        "Expected audible tone waveform"
    );

    // Minimal valid SMF Format 0 MIDI with a single Note On + Note Off
    let midi: Vec<u8> = vec![
        b'M', b'T', b'h', b'd', 0, 0, 0, 6, 0, 0, 0, 1, 0, 96,
        b'M', b'T', b'r', b'k', 0, 0, 0, 12,
        0x00, 0x90, 60, 100, // delta 0, note on C4
        0x30, 0x80, 60, 0,   // delta 48, note off C4
        0x00, 0xFF, 0x2F, 0x00, // end of track
    ];
    let parsed = parse_midi_smf(&midi, 1.0, 1).expect("parse MIDI SMF");
    assert_eq!(parsed.events.len(), 2);
    assert!(engine.play_encoded(&midi, "audio/midi", 90, 1));
    let midi_samples = engine.render_samples(1024);
    assert!(midi_samples.iter().any(|&s| s.abs() > 100));

    // Minimal valid 16-bit mono 44.1kHz WAV header + 4 samples
    let mut wav = Vec::new();
    wav.extend_from_slice(b"RIFF");
    wav.extend_from_slice(&44u32.to_le_bytes());
    wav.extend_from_slice(b"WAVEfmt ");
    wav.extend_from_slice(&16u32.to_le_bytes());
    wav.extend_from_slice(&1u16.to_le_bytes()); // PCM
    wav.extend_from_slice(&1u16.to_le_bytes()); // mono
    wav.extend_from_slice(&44100u32.to_le_bytes());
    wav.extend_from_slice(&88200u32.to_le_bytes());
    wav.extend_from_slice(&2u16.to_le_bytes());
    wav.extend_from_slice(&16u16.to_le_bytes());
    wav.extend_from_slice(b"data");
    wav.extend_from_slice(&8u32.to_le_bytes());
    for s in [10000i16, -10000, 20000, -20000] {
        wav.extend_from_slice(&s.to_le_bytes());
    }
    let decoded = decode_wav(&wav).expect("decode WAV");
    assert_eq!(decoded.len(), 4);
    assert!(decoded[0] > 0.2 && decoded[1] < -0.2);
}

#[test]
fn test_mark_and_sweep_gc_reclaims_unreachable_objects() {
    let pkg = JarPackage::from_file(example_jar("menuapp.jar")).expect("load menuapp.jar");
    let mut vm = Vm::new(
        pkg,
        EmulatorConfig {
            screen_width: 240,
            screen_height: 320,
            rms_in_memory: true,
            trace_natives: false,
            enable_audio: false,
        },
    )
    .expect("create vm");
    vm.start_midlet(None).expect("start midlet");
    vm.collect_garbage();
    let baseline = vm.heap.object_count();

    // Allocate 500 unreachable garbage Strings
    for i in 0..500 {
        let _ = vm.heap.alloc_string(&format!("garbage-{i}"));
    }
    assert_eq!(vm.heap.object_count(), baseline + 500);

    let reclaimed = vm.collect_garbage();
    assert_eq!(reclaimed, 500);
    assert_eq!(vm.heap.object_count(), baseline);
    assert!(vm.heap.gc_runs >= 2);
}

#[test]
fn test_jsr75_file_connection_and_vendor_apis() {
    use j2me_rust::vm::value::Value;

    let pkg = JarPackage::from_file(example_jar("menuapp.jar")).expect("load menuapp.jar");
    let mut vm = Vm::new(
        pkg,
        EmulatorConfig {
            screen_width: 240,
            screen_height: 320,
            rms_in_memory: true,
            trace_natives: false,
            enable_audio: false,
        },
    )
    .expect("create vm");

    let url = vm.heap.alloc_string("file:///root1/save.dat");
    let conn = vm
        .invoke_method_sync(
            "javax/microedition/io/Connector",
            "open",
            "(Ljava/lang/String;)Ljavax/microedition/io/Connection;",
            vec![Value::Ref(Some(url))],
        )
        .expect("Connector.open")
        .unwrap()
        .as_ref()
        .unwrap()
        .unwrap();

    // Create & write via DataOutputStream
    vm.invoke_method_sync(
        "javax/microedition/io/file/FileConnection",
        "create",
        "()V",
        vec![Value::Ref(Some(conn))],
    )
    .unwrap();
    let dos = vm
        .invoke_method_sync(
            "javax/microedition/io/file/FileConnection",
            "openDataOutputStream",
            "()Ljava/io/DataOutputStream;",
            vec![Value::Ref(Some(conn))],
        )
        .unwrap()
        .unwrap();
    vm.invoke_method_sync(
        "java/io/DataOutputStream",
        "writeInt",
        "(I)V",
        vec![dos, Value::Int(0x1337CAFE)],
    )
    .unwrap();
    vm.invoke_method_sync(
        "javax/microedition/io/file/FileConnection",
        "close",
        "()V",
        vec![Value::Ref(Some(conn))],
    )
    .unwrap();

    // Reopen & read back via DataInputStream
    let conn2 = vm
        .invoke_method_sync(
            "javax/microedition/io/Connector",
            "open",
            "(Ljava/lang/String;)Ljavax/microedition/io/Connection;",
            vec![Value::Ref(Some(url))],
        )
        .unwrap()
        .unwrap()
        .as_ref()
        .unwrap()
        .unwrap();
    let exists = vm
        .invoke_method_sync(
            "javax/microedition/io/file/FileConnection",
            "exists",
            "()Z",
            vec![Value::Ref(Some(conn2))],
        )
        .unwrap()
        .unwrap()
        .as_int()
        .unwrap();
    assert_eq!(exists, 1);
    let dis = vm
        .invoke_method_sync(
            "javax/microedition/io/file/FileConnection",
            "openDataInputStream",
            "()Ljava/io/DataInputStream;",
            vec![Value::Ref(Some(conn2))],
        )
        .unwrap()
        .unwrap();
    let read_val = vm
        .invoke_method_sync(
            "java/io/DataInputStream",
            "readInt",
            "()I",
            vec![dis],
        )
        .unwrap()
        .unwrap()
        .as_int()
        .unwrap();
    assert_eq!(read_val, 0x1337CAFE);

    // Mascot Capsule Util3D + Siemens Sound
    let sin90 = vm
        .invoke_method_sync(
            "com/mascotcapsule/micro3d/v3/Util3D",
            "sin",
            "(I)I",
            vec![Value::Int(1024)],
        )
        .unwrap()
        .unwrap()
        .as_int()
        .unwrap();
    assert_eq!(sin90, 4096);

    vm.invoke_method_sync(
        "com/siemens/mp/game/Sound",
        "playTone",
        "(II)V",
        vec![Value::Int(880), Value::Int(100)],
    )
    .unwrap();
    assert!(vm.audio.tones_played >= 1);

    let _ = std::fs::remove_dir_all(&vm.fs_root);
}

#[test]
fn test_datainputstream_skip_and_string_get_class() {
    use j2me_rust::vm::heap::{ArrayData, NativeData};
    use j2me_rust::vm::value::Value;

    let pkg = JarPackage::from_file(example_jar("menuapp.jar")).expect("load menuapp.jar");
    let mut vm = Vm::new(
        pkg,
        EmulatorConfig {
            screen_width: 240,
            screen_height: 320,
            rms_in_memory: true,
            trace_natives: false,
            enable_audio: false,
        },
    )
    .expect("create vm");

    // 1. Verify String.getClass() returns java/lang/Class for java/lang/String
    let sref = vm.heap.alloc_string("hello");
    let cls_obj = vm
        .invoke_method_sync(
            "java/lang/String",
            "getClass",
            "()Ljava/lang/Class;",
            vec![Value::Ref(Some(sref))],
        )
        .expect("String.getClass")
        .unwrap()
        .as_ref()
        .unwrap()
        .expect("non-null Class object");
    match &vm.heap.get_obj(cls_obj).unwrap().native {
        NativeData::ClassObject(name) => assert_eq!(name, "java/lang/String"),
        other => panic!("Expected ClassObject, got {other:?}"),
    }

    // 2. Verify DataInputStream.skip(long) advances the underlying stream
    let arr = vm.heap.alloc_array(
        "[B".into(),
        ArrayData::Byte(vec![10, 20, 30, 40, 50, 60]),
    );
    let bais = vm
        .instantiate_object("java/io/ByteArrayInputStream")
        .unwrap();
    vm.invoke_method_sync(
        "java/io/ByteArrayInputStream",
        "<init>",
        "([B)V",
        vec![Value::Ref(Some(bais)), Value::Ref(Some(arr))],
    )
    .unwrap();
    let dis = vm.instantiate_object("java/io/DataInputStream").unwrap();
    vm.invoke_method_sync(
        "java/io/DataInputStream",
        "<init>",
        "(Ljava/io/InputStream;)V",
        vec![Value::Ref(Some(dis)), Value::Ref(Some(bais))],
    )
    .unwrap();

    let skipped = vm
        .invoke_method_sync(
            "java/io/DataInputStream",
            "skip",
            "(J)J",
            vec![Value::Ref(Some(dis)), Value::Long(3)],
        )
        .unwrap()
        .unwrap()
        .as_long()
        .unwrap();
    assert_eq!(skipped, 3);

    let next_byte = vm
        .invoke_method_sync(
            "java/io/DataInputStream",
            "readByte",
            "()B",
            vec![Value::Ref(Some(dis))],
        )
        .unwrap()
        .unwrap()
        .as_int()
        .unwrap();
    assert_eq!(next_byte, 40);
}
