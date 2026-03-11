use serde::de::DeserializeOwned;
use serde::Serialize;
use std::fs::{self, OpenOptions};
use std::io::{BufRead, BufReader, BufWriter, Write};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone)]
pub struct TenantPaths {
    pub models_dir: PathBuf,
    pub registry_file: PathBuf,
    pub decisions_file: PathBuf,
    pub audit_chain_file: PathBuf,
    pub outcomes_file: PathBuf,
    pub interventions_file: PathBuf,
    pub metric_snapshots_file: PathBuf,
    pub phase3_analytics_file: PathBuf,
    pub phase4_operational_file: PathBuf,
    pub governance_retention_file: PathBuf,
    pub phase6_stress_file: PathBuf,
    pub connector_profiles_file: PathBuf,
    pub decision_artifacts_dir: PathBuf,
    pub kernel_storage_dir: PathBuf,
    pub reasoning_pipelines_file: PathBuf,
}

pub fn sanitize_tenant_id(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("tenant_id cannot be empty".to_string());
    }
    if trimmed.len() > 128 {
        return Err("tenant_id must be <= 128 characters".to_string());
    }
    if !trimmed
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    {
        return Err("tenant_id may only contain letters, numbers, '-' and '_'".to_string());
    }
    Ok(trimmed.to_string())
}

pub fn ensure_tenant_paths(base_dir: &Path, tenant_id: &str) -> Result<TenantPaths, String> {
    let tenant = sanitize_tenant_id(tenant_id)?;
    let root = base_dir.join("tenants").join(tenant);
    let models_dir = root.join("models");
    let registry_file = root.join("model_registry.jsonl");
    let decisions_file = root.join("decisions.jsonl");
    let audit_chain_file = root.join("audit_chain.jsonl");
    let outcomes_file = root.join("outcomes.jsonl");
    let interventions_file = root.join("interventions.jsonl");
    let metric_snapshots_file = root.join("metric_snapshots.jsonl");
    let phase3_analytics_file = root.join("phase3_analytics_snapshots.jsonl");
    let phase4_operational_file = root.join("phase4_operational_snapshots.jsonl");
    let governance_retention_file = root.join("governance_retention_snapshots.jsonl");
    let phase6_stress_file = root.join("phase6_stress_snapshots.jsonl");
    let connector_profiles_file = root.join("connector_profiles.jsonl");
    let decision_artifacts_dir = root.join("decision_artifacts");
    let kernel_storage_dir = root.join("kernel_runtime");
    let reasoning_pipelines_file = root.join("reasoning_pipelines.jsonl");

    fs::create_dir_all(&models_dir).map_err(|e| format!("failed to create models dir: {e}"))?;
    fs::create_dir_all(&kernel_storage_dir)
        .map_err(|e| format!("failed to create kernel storage dir: {e}"))?;
    fs::create_dir_all(&decision_artifacts_dir)
        .map_err(|e| format!("failed to create decision artifacts dir: {e}"))?;

    if !registry_file.exists() {
        OpenOptions::new()
            .create(true)
            .append(true)
            .open(&registry_file)
            .map_err(|e| format!("failed to initialize registry file: {e}"))?;
    }
    if !decisions_file.exists() {
        OpenOptions::new()
            .create(true)
            .append(true)
            .open(&decisions_file)
            .map_err(|e| format!("failed to initialize decisions file: {e}"))?;
    }
    if !audit_chain_file.exists() {
        OpenOptions::new()
            .create(true)
            .append(true)
            .open(&audit_chain_file)
            .map_err(|e| format!("failed to initialize audit chain file: {e}"))?;
    }
    if !outcomes_file.exists() {
        OpenOptions::new()
            .create(true)
            .append(true)
            .open(&outcomes_file)
            .map_err(|e| format!("failed to initialize outcomes file: {e}"))?;
    }
    if !interventions_file.exists() {
        OpenOptions::new()
            .create(true)
            .append(true)
            .open(&interventions_file)
            .map_err(|e| format!("failed to initialize interventions file: {e}"))?;
    }
    if !metric_snapshots_file.exists() {
        OpenOptions::new()
            .create(true)
            .append(true)
            .open(&metric_snapshots_file)
            .map_err(|e| format!("failed to initialize metric snapshots file: {e}"))?;
    }
    if !phase3_analytics_file.exists() {
        OpenOptions::new()
            .create(true)
            .append(true)
            .open(&phase3_analytics_file)
            .map_err(|e| format!("failed to initialize phase3 analytics file: {e}"))?;
    }
    if !phase4_operational_file.exists() {
        OpenOptions::new()
            .create(true)
            .append(true)
            .open(&phase4_operational_file)
            .map_err(|e| format!("failed to initialize phase4 operational file: {e}"))?;
    }
    if !governance_retention_file.exists() {
        OpenOptions::new()
            .create(true)
            .append(true)
            .open(&governance_retention_file)
            .map_err(|e| format!("failed to initialize governance retention file: {e}"))?;
    }
    if !phase6_stress_file.exists() {
        OpenOptions::new()
            .create(true)
            .append(true)
            .open(&phase6_stress_file)
            .map_err(|e| format!("failed to initialize phase6 stress file: {e}"))?;
    }
    if !connector_profiles_file.exists() {
        OpenOptions::new()
            .create(true)
            .append(true)
            .open(&connector_profiles_file)
            .map_err(|e| format!("failed to initialize connector profiles file: {e}"))?;
    }
    if !reasoning_pipelines_file.exists() {
        OpenOptions::new()
            .create(true)
            .append(true)
            .open(&reasoning_pipelines_file)
            .map_err(|e| format!("failed to initialize reasoning pipelines file: {e}"))?;
    }

    Ok(TenantPaths {
        models_dir,
        registry_file,
        decisions_file,
        audit_chain_file,
        outcomes_file,
        interventions_file,
        metric_snapshots_file,
        phase3_analytics_file,
        phase4_operational_file,
        governance_retention_file,
        phase6_stress_file,
        connector_profiles_file,
        decision_artifacts_dir,
        kernel_storage_dir,
        reasoning_pipelines_file,
    })
}

pub fn append_json_line<T: Serialize>(path: &Path, value: &T) -> Result<(), String> {
    let file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .map_err(|e| format!("failed to open append file {}: {e}", path.display()))?;
    let mut writer = BufWriter::new(file);
    let line = serde_json::to_string(value).map_err(|e| format!("failed to serialize line: {e}"))?;
    writer
        .write_all(line.as_bytes())
        .map_err(|e| format!("failed to write json line: {e}"))?;
    writer
        .write_all(b"\n")
        .map_err(|e| format!("failed to write newline: {e}"))?;
    writer.flush().map_err(|e| format!("failed to flush file: {e}"))?;
    Ok(())
}

pub fn read_json_lines<T: DeserializeOwned>(path: &Path) -> Result<Vec<T>, String> {
    if !path.exists() {
        return Ok(Vec::new());
    }

    let file = OpenOptions::new()
        .read(true)
        .open(path)
        .map_err(|e| format!("failed to open read file {}: {e}", path.display()))?;
    let reader = BufReader::new(file);

    let mut out = Vec::new();
    for line in reader.lines() {
        let line = line.map_err(|e| format!("failed reading line: {e}"))?;
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let item = serde_json::from_str::<T>(trimmed)
            .map_err(|e| format!("failed parsing json line from {}: {e}", path.display()))?;
        out.push(item);
    }

    Ok(out)
}
