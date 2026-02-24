use serde_json::Value;
use sha2::{Digest, Sha256};

pub fn sha256_hex(bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    let digest = hasher.finalize();
    digest.iter().map(|b| format!("{:02x}", b)).collect()
}

pub fn score_from_digest(digest: &[u8; 32]) -> f64 {
    let mut first = [0u8; 8];
    first.copy_from_slice(&digest[0..8]);
    let value = u64::from_be_bytes(first);
    value as f64 / u64::MAX as f64
}

pub fn canonical_json_string(value: &Value) -> String {
    let normalized = normalize_json(value);
    serde_json::to_string(&normalized).unwrap_or_else(|_| "null".to_string())
}

fn normalize_json(value: &Value) -> Value {
    match value {
        Value::Object(map) => {
            let mut keys = map.keys().cloned().collect::<Vec<_>>();
            keys.sort();
            let mut ordered = serde_json::Map::with_capacity(keys.len());
            for key in keys {
                if let Some(v) = map.get(&key) {
                    ordered.insert(key, normalize_json(v));
                }
            }
            Value::Object(ordered)
        }
        Value::Array(items) => Value::Array(items.iter().map(normalize_json).collect()),
        _ => value.clone(),
    }
}

pub fn hash_scoring_material(model_hash: &str, canonical_inputs: &str) -> [u8; 32] {
    let mut hasher = Sha256::new();
    hasher.update(model_hash.as_bytes());
    hasher.update(b"|");
    hasher.update(canonical_inputs.as_bytes());
    let digest = hasher.finalize();
    let mut out = [0u8; 32];
    out.copy_from_slice(&digest);
    out
}
