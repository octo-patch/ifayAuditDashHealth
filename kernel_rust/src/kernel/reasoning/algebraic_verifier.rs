use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::Path;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AlgebraicLawRecord {
    pub opcode: u16,
    pub closure: Option<bool>,
    pub commutative: Option<bool>,
    pub associative: Option<bool>,
    pub identity: Option<bool>,
    pub invertible: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AlgebraicHealth {
    pub loaded: bool,
    pub opcode_count: usize,
    pub closure_ratio: f64,
    pub associative_ratio: f64,
    pub invertible_ratio: f64,
}

#[derive(Debug, Clone)]
pub struct AlgebraicVerifier {
    laws: HashMap<u16, AlgebraicLawRecord>,
}

impl AlgebraicVerifier {
    pub fn load_from_csv(path: &Path) -> Result<Self, String> {
        let raw = std::fs::read_to_string(path)
            .map_err(|e| format!("failed to read algebraic laws csv {}: {e}", path.display()))?;
        let mut lines = raw.lines();
        let header = lines.next().ok_or_else(|| "algebraic csv is empty".to_string())?;
        let headers = header.split(',').map(|v| v.trim().to_ascii_lowercase()).collect::<Vec<_>>();

        let mut laws = HashMap::new();
        for line in lines {
            if line.trim().is_empty() {
                continue;
            }
            let cols = line.split(',').map(|v| v.trim().to_string()).collect::<Vec<_>>();
            let opcode = read_u16(&headers, &cols, &["opcode", "op_code", "operation"]).unwrap_or(0);
            let rec = AlgebraicLawRecord {
                opcode,
                closure: read_bool(&headers, &cols, &["closure"]),
                commutative: read_bool(&headers, &cols, &["commutative", "commutativity"]),
                associative: read_bool(&headers, &cols, &["associative", "associativity"]),
                identity: read_bool(&headers, &cols, &["identity", "has_identity"]),
                invertible: read_bool(&headers, &cols, &["invertible", "inversibility"]),
            };
            laws.insert(opcode, rec);
        }

        Ok(Self { laws })
    }

    pub fn get(&self, opcode: u16) -> Option<AlgebraicLawRecord> {
        self.laws.get(&opcode).cloned()
    }

    pub fn health(&self) -> AlgebraicHealth {
        if self.laws.is_empty() {
            return AlgebraicHealth {
                loaded: false,
                opcode_count: 0,
                closure_ratio: 0.0,
                associative_ratio: 0.0,
                invertible_ratio: 0.0,
            };
        }

        let total = self.laws.len() as f64;
        let closure = self.laws.values().filter(|r| r.closure == Some(true)).count() as f64;
        let assoc = self.laws.values().filter(|r| r.associative == Some(true)).count() as f64;
        let inv = self.laws.values().filter(|r| r.invertible == Some(true)).count() as f64;

        AlgebraicHealth {
            loaded: true,
            opcode_count: self.laws.len(),
            closure_ratio: closure / total,
            associative_ratio: assoc / total,
            invertible_ratio: inv / total,
        }
    }
}

fn read_bool(headers: &[String], cols: &[String], names: &[&str]) -> Option<bool> {
    let idx = headers.iter().position(|h| names.iter().any(|n| h == n))?;
    let val = cols.get(idx)?.to_ascii_lowercase();
    match val.as_str() {
        "1" | "true" | "yes" | "y" => Some(true),
        "0" | "false" | "no" | "n" => Some(false),
        _ => None,
    }
}

fn read_u16(headers: &[String], cols: &[String], names: &[&str]) -> Option<u16> {
    let idx = headers.iter().position(|h| names.iter().any(|n| h == n))?;
    cols.get(idx)?.parse::<u16>().ok()
}
