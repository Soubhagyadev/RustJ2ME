#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
STUBS_BUILD="$ROOT_DIR/.build/stubs"
mkdir -p "$STUBS_BUILD"

echo "Compiling MIDP 2.0 compile-time stubs..."
javac --release 8 -d "$STUBS_BUILD" $(find "$ROOT_DIR/sdk_stubs" -name '*.java')

build_midlet() {
    local name="$1"
    local src_dir="$2"
    local main_class="$3"
    local title="$4"
    local out_jar="$ROOT_DIR/${name}.jar"
    local cls_dir="$ROOT_DIR/.build/${name}"

    rm -rf "$cls_dir"
    mkdir -p "$cls_dir/META-INF"

    echo "Compiling $name..."
    javac --release 8 -cp "$STUBS_BUILD" -d "$cls_dir" $(find "$src_dir" -name '*.java')

    cat > "$cls_dir/META-INF/MANIFEST.MF" <<EOF
Manifest-Version: 1.0
MIDlet-Name: ${title}
MIDlet-Vendor: j2me-rust
MIDlet-Version: 1.0.0
MIDlet-1: ${title}, , ${main_class}
MicroEdition-Configuration: CLDC-1.1
MicroEdition-Profile: MIDP-2.0
EOF

    (cd "$cls_dir" && jar cfm "$out_jar" META-INF/MANIFEST.MF *.class)
    echo "Built $out_jar"
}

build_midlet "snake" "$ROOT_DIR/snake" "SnakeMIDlet" "Retro Snake"
build_midlet "gamedemo" "$ROOT_DIR/gamedemo" "GameApiMIDlet" "Game API Demo"
build_midlet "menuapp" "$ROOT_DIR/menuapp" "MenuAppMIDlet" "J2ME Menu App"
build_midlet "cube3d" "$ROOT_DIR/cube3d" "Cube3DMIDlet" "M3G 3D Cube"
