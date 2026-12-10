use std::collections::HashMap;
use std::fs::File;
use std::io::{Cursor, Read};
use std::path::Path;

#[derive(Debug, Clone)]
pub struct MidletEntry {
    pub name: String,
    pub icon: String,
    pub class_name: String,
}

#[derive(Debug, Clone)]
pub struct JarPackage {
    pub entries: HashMap<String, Vec<u8>>,
    pub manifest: HashMap<String, String>,
    pub midlets: Vec<MidletEntry>,
}

impl JarPackage {
    pub fn from_file<P: AsRef<Path>>(path: P) -> Result<Self, String> {
        let path = path.as_ref();
        let mut jad_props = HashMap::new();
        let jar_path = if path
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| e.eq_ignore_ascii_case("jad"))
            .unwrap_or(false)
        {
            let jad_text =
                std::fs::read_to_string(path).map_err(|e| format!("Failed to read JAD: {e}"))?;
            jad_props = parse_manifest(&jad_text);
            let jar_url = jad_props
                .get("MIDlet-Jar-URL")
                .ok_or_else(|| "JAD file missing MIDlet-Jar-URL".to_string())?;
            let jar_file_name = Path::new(jar_url)
                .file_name()
                .ok_or_else(|| format!("Invalid MIDlet-Jar-URL: {jar_url}"))?;
            path.parent()
                .unwrap_or_else(|| Path::new("."))
                .join(jar_file_name)
        } else {
            // Also check for a sibling .jad file to merge properties
            let sibling_jad = path.with_extension("jad");
            if sibling_jad.exists() {
                if let Ok(jad_text) = std::fs::read_to_string(&sibling_jad) {
                    jad_props = parse_manifest(&jad_text);
                }
            }
            path.to_path_buf()
        };

        let mut file =
            File::open(&jar_path).map_err(|e| format!("Failed to open JAR {:?}: {e}", jar_path))?;
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes)
            .map_err(|e| format!("Failed to read JAR {:?}: {e}", jar_path))?;

        let mut pkg = Self::from_bytes(&bytes)?;
        // JAD properties override/supplement manifest properties per MIDP spec
        for (k, v) in jad_props {
            pkg.manifest.insert(k, v);
        }
        pkg.midlets = extract_midlets(&pkg.manifest);
        Ok(pkg)
    }

    pub fn from_bytes(bytes: &[u8]) -> Result<Self, String> {
        let reader = Cursor::new(bytes);
        let mut archive =
            zip::ZipArchive::new(reader).map_err(|e| format!("Invalid JAR/ZIP archive: {e}"))?;

        let mut entries = HashMap::new();
        for i in 0..archive.len() {
            let mut file = archive
                .by_index(i)
                .map_err(|e| format!("Failed to read zip entry {i}: {e}"))?;
            if file.is_dir() {
                continue;
            }
            let name = file.name().replace('\\', "/");
            let mut data = Vec::with_capacity(file.size() as usize);
            file.read_to_end(&mut data)
                .map_err(|e| format!("Failed to extract {name}: {e}"))?;
            entries.insert(name, data);
        }

        let manifest = entries
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case("META-INF/MANIFEST.MF"))
            .map(|(_, data)| parse_manifest(&String::from_utf8_lossy(data)))
            .unwrap_or_default();

        let midlets = extract_midlets(&manifest);

        Ok(Self {
            entries,
            manifest,
            midlets,
        })
    }

    pub fn get_class_bytes(&self, internal_name: &str) -> Option<&[u8]> {
        let path = format!("{}.class", internal_name.replace('.', "/"));
        self.entries.get(&path).map(|v| v.as_slice())
    }

    pub fn get_resource(&self, path: &str) -> Option<&[u8]> {
        let normalized = path.trim_start_matches('/');
        if let Some(data) = self.entries.get(normalized) {
            return Some(data.as_slice());
        }
        // Some J2ME games have inconsistent casing in resource names
        self.entries
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(normalized))
            .map(|(_, v)| v.as_slice())
    }

    pub fn get_property(&self, key: &str) -> Option<&str> {
        self.manifest.get(key).map(|s| s.as_str())
    }

    pub fn suite_name(&self) -> String {
        self.manifest
            .get("MIDlet-Name")
            .cloned()
            .or_else(|| self.midlets.first().map(|m| m.name.clone()))
            .unwrap_or_else(|| "J2ME-App".to_string())
    }
}

pub fn parse_manifest(text: &str) -> HashMap<String, String> {
    let mut map = HashMap::new();
    let mut unfolded_lines: Vec<String> = Vec::new();
    for raw_line in text.lines() {
        let line = raw_line.trim_end_matches('\r');
        if let Some(rest) = line.strip_prefix(' ') {
            if let Some(last) = unfolded_lines.last_mut() {
                last.push_str(rest);
            }
        } else if !line.is_empty() {
            unfolded_lines.push(line.to_string());
        }
    }

    for line in unfolded_lines {
        if let Some((k, v)) = line.split_once(':') {
            map.insert(k.trim().to_string(), v.trim().to_string());
        }
    }
    map
}

fn extract_midlets(manifest: &HashMap<String, String>) -> Vec<MidletEntry> {
    let mut list = Vec::new();
    for idx in 1..=32 {
        let key = format!("MIDlet-{idx}");
        if let Some(val) = manifest.get(&key) {
            let parts: Vec<&str> = val.split(',').map(|s| s.trim()).collect();
            if parts.len() >= 3 {
                list.push(MidletEntry {
                    name: parts[0].to_string(),
                    icon: parts[1].to_string(),
                    class_name: parts[2].replace('.', "/"),
                });
            } else if parts.len() == 2 {
                list.push(MidletEntry {
                    name: parts[0].to_string(),
                    icon: String::new(),
                    class_name: parts[1].replace('.', "/"),
                });
            }
        }
    }
    list
}
