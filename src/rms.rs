use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

/// Persistent MIDP Record Management System (RMS) store.
#[derive(Debug, Clone)]
pub struct RecordStoreData {
    pub name: String,
    pub next_id: i32,
    pub version: i32,
    pub last_modified: i64,
    pub records: BTreeMap<i32, Vec<u8>>,
}

impl RecordStoreData {
    pub fn new(name: String) -> Self {
        Self {
            name,
            next_id: 1,
            version: 0,
            last_modified: current_millis(),
            records: BTreeMap::new(),
        }
    }

    pub fn serialize(&self) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend_from_slice(b"RMS1");
        out.extend_from_slice(&self.next_id.to_be_bytes());
        out.extend_from_slice(&self.version.to_be_bytes());
        out.extend_from_slice(&self.last_modified.to_be_bytes());
        out.extend_from_slice(&(self.records.len() as u32).to_be_bytes());
        for (&id, data) in &self.records {
            out.extend_from_slice(&id.to_be_bytes());
            out.extend_from_slice(&(data.len() as u32).to_be_bytes());
            out.extend_from_slice(data);
        }
        out
    }

    pub fn deserialize(name: String, bytes: &[u8]) -> Option<Self> {
        if bytes.len() < 24 || &bytes[0..4] != b"RMS1" {
            return None;
        }
        let next_id = i32::from_be_bytes(bytes[4..8].try_into().ok()?);
        let version = i32::from_be_bytes(bytes[8..12].try_into().ok()?);
        let last_modified = i64::from_be_bytes(bytes[12..20].try_into().ok()?);
        let count = u32::from_be_bytes(bytes[20..24].try_into().ok()?) as usize;
        let mut pos = 24;
        let mut records = BTreeMap::new();
        for _ in 0..count {
            if pos + 8 > bytes.len() {
                return None;
            }
            let id = i32::from_be_bytes(bytes[pos..pos + 4].try_into().ok()?);
            let len = u32::from_be_bytes(bytes[pos + 4..pos + 8].try_into().ok()?) as usize;
            pos += 8;
            if pos + len > bytes.len() {
                return None;
            }
            records.insert(id, bytes[pos..pos + len].to_vec());
            pos += len;
        }
        Some(Self {
            name,
            next_id,
            version,
            last_modified,
            records,
        })
    }
}

#[derive(Debug, Clone)]
pub struct RmsManager {
    pub base_dir: Option<PathBuf>,
    pub stores: BTreeMap<String, RecordStoreData>,
}

impl RmsManager {
    pub fn new(base_dir: Option<PathBuf>) -> Self {
        let mut mgr = Self {
            base_dir,
            stores: BTreeMap::new(),
        };
        mgr.load_existing();
        mgr
    }

    fn load_existing(&mut self) {
        let Some(dir) = &self.base_dir else { return };
        let Ok(entries) = fs::read_dir(dir) else { return };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) == Some("rms") {
                if let Some(stem) = path.file_stem().and_then(|s| s.to_str()) {
                    if let Ok(bytes) = fs::read(&path) {
                        if let Some(store) = RecordStoreData::deserialize(stem.to_string(), &bytes) {
                            self.stores.insert(stem.to_string(), store);
                        }
                    }
                }
            }
        }
    }

    fn store_path(&self, name: &str) -> Option<PathBuf> {
        let dir = self.base_dir.as_ref()?;
        let safe: String = name
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() || c == '_' || c == '-' {
                    c
                } else {
                    '_'
                }
            })
            .collect();
        Some(dir.join(format!("{safe}.rms")))
    }

    fn persist(&self, name: &str) {
        let Some(path) = self.store_path(name) else { return };
        if let Some(parent) = path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        if let Some(store) = self.stores.get(name) {
            let _ = fs::write(path, store.serialize());
        }
    }

    pub fn open_store(&mut self, name: &str, create_if_necessary: bool) -> Result<(), String> {
        if self.stores.contains_key(name) {
            return Ok(());
        }
        if !create_if_necessary {
            return Err(format!("RecordStoreNotFoundException: {name}"));
        }
        self.stores
            .insert(name.to_string(), RecordStoreData::new(name.to_string()));
        self.persist(name);
        Ok(())
    }

    pub fn delete_store(&mut self, name: &str) -> Result<(), String> {
        if self.stores.remove(name).is_none() {
            return Err(format!("RecordStoreNotFoundException: {name}"));
        }
        if let Some(path) = self.store_path(name) {
            let _ = fs::remove_file(path);
        }
        Ok(())
    }

    pub fn list_stores(&self) -> Vec<String> {
        self.stores.keys().cloned().collect()
    }

    pub fn add_record(&mut self, name: &str, data: Vec<u8>) -> Result<i32, String> {
        let store = self
            .stores
            .get_mut(name)
            .ok_or_else(|| format!("RecordStoreNotFoundException: {name}"))?;
        let id = store.next_id;
        store.next_id += 1;
        store.version += 1;
        store.last_modified = current_millis();
        store.records.insert(id, data);
        self.persist(name);
        Ok(id)
    }

    pub fn get_record(&self, name: &str, id: i32) -> Result<Vec<u8>, String> {
        let store = self
            .stores
            .get(name)
            .ok_or_else(|| format!("RecordStoreNotFoundException: {name}"))?;
        store
            .records
            .get(&id)
            .cloned()
            .ok_or_else(|| format!("InvalidRecordIDException: {id}"))
    }

    pub fn set_record(&mut self, name: &str, id: i32, data: Vec<u8>) -> Result<(), String> {
        let store = self
            .stores
            .get_mut(name)
            .ok_or_else(|| format!("RecordStoreNotFoundException: {name}"))?;
        if !store.records.contains_key(&id) {
            return Err(format!("InvalidRecordIDException: {id}"));
        }
        store.records.insert(id, data);
        store.version += 1;
        store.last_modified = current_millis();
        self.persist(name);
        Ok(())
    }

    pub fn delete_record(&mut self, name: &str, id: i32) -> Result<(), String> {
        let store = self
            .stores
            .get_mut(name)
            .ok_or_else(|| format!("RecordStoreNotFoundException: {name}"))?;
        if store.records.remove(&id).is_none() {
            return Err(format!("InvalidRecordIDException: {id}"));
        }
        store.version += 1;
        store.last_modified = current_millis();
        self.persist(name);
        Ok(())
    }

    pub fn get_record_ids(&self, name: &str) -> Result<Vec<i32>, String> {
        let store = self
            .stores
            .get(name)
            .ok_or_else(|| format!("RecordStoreNotFoundException: {name}"))?;
        Ok(store.records.keys().copied().collect())
    }

    pub fn get_num_records(&self, name: &str) -> Result<i32, String> {
        let store = self
            .stores
            .get(name)
            .ok_or_else(|| format!("RecordStoreNotFoundException: {name}"))?;
        Ok(store.records.len() as i32)
    }

    pub fn get_size(&self, name: &str) -> Result<i32, String> {
        let store = self
            .stores
            .get(name)
            .ok_or_else(|| format!("RecordStoreNotFoundException: {name}"))?;
        let total: usize = store.records.values().map(|v| v.len()).sum();
        Ok(total as i32)
    }

    pub fn get_next_record_id(&self, name: &str) -> Result<i32, String> {
        let store = self
            .stores
            .get(name)
            .ok_or_else(|| format!("RecordStoreNotFoundException: {name}"))?;
        Ok(store.next_id)
    }

    pub fn get_version(&self, name: &str) -> Result<i32, String> {
        let store = self
            .stores
            .get(name)
            .ok_or_else(|| format!("RecordStoreNotFoundException: {name}"))?;
        Ok(store.version)
    }

    pub fn get_last_modified(&self, name: &str) -> Result<i64, String> {
        let store = self
            .stores
            .get(name)
            .ok_or_else(|| format!("RecordStoreNotFoundException: {name}"))?;
        Ok(store.last_modified)
    }

    pub fn default_suite_dir(suite_name: &str) -> PathBuf {
        let base = std::env::var_os("XDG_DATA_HOME")
            .or_else(|| std::env::var_os("APPDATA"))
            .map(PathBuf::from)
            .or_else(|| {
                std::env::var_os("HOME")
                    .or_else(|| std::env::var_os("USERPROFILE"))
                    .map(|h| Path::new(&h).join(".local").join("share"))
            })
            .unwrap_or_else(|| PathBuf::from("."));
        let safe: String = suite_name
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() || c == '_' || c == '-' {
                    c
                } else {
                    '_'
                }
            })
            .collect();
        base.join("j2me-rust").join("rms").join(safe)
    }
}

fn current_millis() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}
