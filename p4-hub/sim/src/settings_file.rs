//! The simulator's settings store: one text file on the Mac, one line per key
//! (`namespace.key=type:value`, a blob in hex). Each change writes a
//! temporary file and renames it. The file models no wear, no stall and no
//! power loss. Secrets are plain text in the file: test values only.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::rc::Rc;

use p4_hub_base::settings::{
    Kind, KvError, KvStore, Secret, SecretError, SecretId, SecretStore, read_secret,
};

#[derive(Clone, Debug, PartialEq, Eq)]
enum Value {
    U32(u32),
    Str(String),
    Blob(Vec<u8>),
}

/// The whole file, shared by its namespaces.
pub struct SettingsFile {
    path: PathBuf,
    entries: RefCell<BTreeMap<(String, String), Value>>,
}

impl SettingsFile {
    /// Read the file. A missing file is an empty store; a bad line is skipped
    /// with a warning.
    pub fn open(path: PathBuf) -> Rc<Self> {
        let mut entries = BTreeMap::new();
        if let Ok(text) = std::fs::read_to_string(&path) {
            for line in text.lines().filter(|line| !line.trim().is_empty()) {
                match parse(line) {
                    Some((namespace, key, value)) => {
                        entries.insert((namespace, key), value);
                    }
                    None => log::warn!(target: "settings", "settings file: line skipped: {line}"),
                }
            }
        }
        Rc::new(SettingsFile {
            path,
            entries: RefCell::new(entries),
        })
    }

    fn save(&self) -> Result<(), KvError> {
        let mut text = String::new();
        for ((namespace, key), value) in self.entries.borrow().iter() {
            let value = match value {
                Value::U32(n) => format!("u32:{n}"),
                Value::Str(s) => format!("str:{s}"),
                Value::Blob(b) => format!(
                    "blob:{}",
                    b.iter().map(|x| format!("{x:02x}")).collect::<String>()
                ),
            };
            text.push_str(&format!("{namespace}.{key}={value}\n"));
        }
        let temp = self.path.with_extension("tmp");
        if let Some(dir) = self.path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        std::fs::write(&temp, text)
            .and_then(|()| std::fs::rename(&temp, &self.path))
            .map_err(|why| {
                log::warn!(target: "settings", "settings file not written: {why}");
                KvError::Other(-1)
            })
    }
}

fn parse(line: &str) -> Option<(String, String, Value)> {
    let (name, value) = line.split_once('=')?;
    let (namespace, key) = name.split_once('.')?;
    let (kind, value) = value.split_once(':')?;
    let value = match kind {
        "u32" => Value::U32(value.parse().ok()?),
        "str" => Value::Str(value.to_string()),
        "blob" => Value::Blob(
            (0..value.len())
                .step_by(2)
                .map(|i| u8::from_str_radix(value.get(i..i + 2)?, 16).ok())
                .collect::<Option<_>>()?,
        ),
        _ => return None,
    };
    Some((namespace.to_string(), key.to_string(), value))
}

/// One namespace of the file.
#[derive(Clone)]
pub struct FileStore {
    file: Rc<SettingsFile>,
    namespace: &'static str,
}

impl FileStore {
    pub fn new(file: Rc<SettingsFile>, namespace: &'static str) -> Self {
        FileStore { file, namespace }
    }

    fn get(&self, key: &str) -> Option<Value> {
        self.file
            .entries
            .borrow()
            .get(&(self.namespace.to_string(), key.to_string()))
            .cloned()
    }

    fn put(&mut self, key: &str, value: Option<Value>) -> Result<(), KvError> {
        {
            let mut entries = self.file.entries.borrow_mut();
            let at = (self.namespace.to_string(), key.to_string());
            match value {
                Some(value) => entries.insert(at, value),
                None => entries.remove(&at),
            };
        }
        self.file.save()
    }
}

impl KvStore for FileStore {
    fn kind(&self, key: &str) -> Result<Option<Kind>, KvError> {
        Ok(self.get(key).map(|value| match value {
            Value::U32(_) => Kind::U32,
            Value::Str(_) => Kind::Str,
            Value::Blob(_) => Kind::Blob,
        }))
    }

    fn raw_u32(&self, key: &str) -> Result<Option<u32>, KvError> {
        Ok(match self.get(key) {
            Some(Value::U32(n)) => Some(n),
            _ => None,
        })
    }

    fn raw_str(&self, key: &str) -> Result<Option<String>, KvError> {
        Ok(match self.get(key) {
            Some(Value::Str(s)) => Some(s),
            _ => None,
        })
    }

    fn raw_blob(&self, key: &str) -> Result<Option<Vec<u8>>, KvError> {
        Ok(match self.get(key) {
            Some(Value::Blob(b)) => Some(b),
            _ => None,
        })
    }

    fn set_u32(&mut self, key: &str, value: u32) -> Result<(), KvError> {
        self.put(key, Some(Value::U32(value)))
    }

    fn set_str(&mut self, key: &str, value: &str) -> Result<(), KvError> {
        if value.contains('\n') {
            return Err(KvError::Other(-1));
        }
        self.put(key, Some(Value::Str(value.to_string())))
    }

    fn set_blob(&mut self, key: &str, value: &[u8]) -> Result<(), KvError> {
        self.put(key, Some(Value::Blob(value.to_vec())))
    }

    fn remove(&mut self, key: &str) -> Result<bool, KvError> {
        let found = self.get(key).is_some();
        if found {
            self.put(key, None)?;
        }
        Ok(found)
    }

    fn erase_all(&mut self) -> Result<(), KvError> {
        self.file
            .entries
            .borrow_mut()
            .retain(|(namespace, _), _| namespace != self.namespace);
        self.file.save()
    }
}

/// The simulator's secrets: read from and written to the file at once.
pub struct FileSecrets {
    store: RefCell<FileStore>,
    readable: bool,
}

impl FileSecrets {
    pub fn new(store: FileStore, readable: bool) -> Self {
        FileSecrets {
            store: RefCell::new(store),
            readable,
        }
    }
}

impl SecretStore for FileSecrets {
    fn get(&self, id: SecretId) -> Result<Option<Secret>, SecretError> {
        if !self.readable {
            return Err(SecretError::Unavailable);
        }
        read_secret(&*self.store.borrow(), id)
    }

    fn set(&self, id: SecretId, value: &Secret) -> Result<(), SecretError> {
        if !self.readable {
            return Err(SecretError::Unavailable);
        }
        self.store
            .borrow_mut()
            .set_str(id.key(), value.expose())
            .map_err(|_| SecretError::NotSaved)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_survive_a_second_open() {
        let path =
            std::env::temp_dir().join(format!("p4-hub-sim-settings-{}.txt", std::process::id()));
        let _ = std::fs::remove_file(&path);
        let file = SettingsFile::open(path.clone());
        let mut hub = FileStore::new(file.clone(), "hub");
        hub.set_u32("bright", 40).unwrap();
        hub.set_str("ap_name", "test-net").unwrap();
        hub.set_blob("b", &[1, 0xab]).unwrap();
        let again = FileStore::new(SettingsFile::open(path.clone()), "hub");
        assert_eq!(again.raw_u32("bright"), Ok(Some(40)));
        assert_eq!(again.raw_str("ap_name"), Ok(Some("test-net".into())));
        assert_eq!(again.raw_blob("b"), Ok(Some(vec![1, 0xab])));
        assert_eq!(again.kind("missing"), Ok(None));
        let _ = std::fs::remove_file(&path);
    }
}
