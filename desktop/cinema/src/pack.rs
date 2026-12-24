//! cinema.pack: every shape, picture, shader and typeface the cinema needs, in one file.
use serde_json::Value;
use std::collections::HashMap;
use std::path::Path;

pub struct Pack {
    data: Vec<u8>,
    base: usize,
    index: HashMap<String, (usize, usize, usize)>,
}

impl Pack {
    pub fn open(path: &Path) -> Result<Self, String> {
        let data = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
        if data.len() < 8 || &data[..4] != b"MDNT" {
            return Err("not a cinema pack".into());
        }
        let n = u32::from_le_bytes(data[4..8].try_into().unwrap()) as usize;
        let j: Value = serde_json::from_slice(data.get(8..8 + n).ok_or("cut short")?).map_err(|e| e.to_string())?;
        let mut index = HashMap::new();
        for (k, v) in j.as_object().ok_or("no index")? {
            let g = |i: usize| v[i].as_u64().unwrap_or(0) as usize;
            index.insert(k.clone(), (g(0), g(1), g(2)));
        }
        let end = index.values().map(|v| v.0 + v.1).max().unwrap_or(0);
        if data.len() < 8 + n + end {
            return Err("cut short".into());
        }
        Ok(Self { data, base: 8 + n, index })
    }

    pub fn has(&self, name: &str) -> bool {
        self.index.contains_key(name)
    }

    pub fn get(&self, name: &str) -> Result<Vec<u8>, String> {
        let &(o, n, raw) = self.index.get(name).ok_or_else(|| format!("no {name} in the pack"))?;
        let d = &self.data[self.base + o..self.base + o + n];
        if raw == 0 {
            return Ok(d.to_vec());
        }
        miniz_oxide::inflate::decompress_to_vec_zlib_with_limit(d, raw + 64).map_err(|e| format!("{name}: {e:?}"))
    }
}
