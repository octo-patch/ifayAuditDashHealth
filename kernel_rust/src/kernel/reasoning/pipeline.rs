use crate::kernel::reasoning::grounding::{GroundingManager, GroundingRef};
use crate::kernel::reasoning::provenance::SynthesisProvenance;
use crate::kernel::reasoning::stage::{ReasoningOperation, ReasoningStage};
use crate::kernel::reasoning::synthesis::{synthesize_code, SynthesisArtifact};
use crate::kernel::core::KernelCore;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StageTransition {
    pub stage_from: ReasoningStage,
    pub stage_to: ReasoningStage,
    pub state_before: u8,
    pub state_after: u8,
    pub operations: Vec<ReasoningOperation>,
    pub timestamp_ms: u64,
    pub sha256_hash: String,
    pub grounding_refs: Vec<GroundingRef>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PipelineConfig {
    pub language: String,
    pub model_id: String,
    pub model_version: String,
    pub prompt_template: String,
    pub strategy: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReasoningPipeline {
    pub tenant_id: String,
    pub decision_id: String,
    pub prompt: String,
    pub config: PipelineConfig,
    pub initial_state: u8,
    pub final_state: u8,
    pub transitions: Vec<StageTransition>,
    pub synthesis_artifact: Option<SynthesisArtifact>,
    pub created_at_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RunReasoningRequest {
    pub tenant_id: String,
    pub decision_id: String,
    pub prompt: String,
    pub spec_refs: Vec<String>,
    pub config: PipelineConfig,
    pub model_pick_audit_sequence: Option<u64>,
}

pub fn run_reasoning_pipeline(
    kernel: &KernelCore,
    request: RunReasoningRequest,
) -> Result<ReasoningPipeline, String> {
    let mut grounding = GroundingManager::new();
    let created_at_ms = now_ms();
    let mut state = seed_state(&request.prompt);
    let initial_state = state;

    let ordered = ReasoningStage::ordered();
    let mut transitions = Vec::new();

    for (index, stage_to) in ordered.iter().enumerate() {
        let stage_from = if index == 0 {
            ReasoningStage::PromptInterpretation
        } else {
            ordered[index - 1]
        };

        let state_before = state;
        let op_code = ((state_before as u16) + (index as u16 * 17)) % 256;
        let op_param = ((index as u8) ^ state_before).wrapping_add(3);
        state = transition_with_kernel(kernel, state_before, op_param)?;

        let grounding_refs = grounding.collect(*stage_to, &request.prompt, &request.config.language, now_ms());
        let transition_hash = hash_transition(
            stage_from,
            *stage_to,
            state_before,
            state,
            op_code,
            op_param,
            &grounding_refs,
        );

        transitions.push(StageTransition {
            stage_from,
            stage_to: *stage_to,
            state_before,
            state_after: state,
            operations: vec![ReasoningOperation {
                op_code,
                param: op_param,
            }],
            timestamp_ms: now_ms(),
            sha256_hash: transition_hash,
            grounding_refs,
        });
    }

    let summary = build_summary(&request.prompt);
    let prompt_template_hash = sha256_hex(request.config.prompt_template.as_bytes());
    let last_transition = transitions.last().ok_or_else(|| "missing transitions".to_string())?;
    let provenance = SynthesisProvenance {
        model_id: request.config.model_id.clone(),
        model_version: request.config.model_version.clone(),
        prompt_template_hash,
        grounding_refs: last_transition.grounding_refs.clone(),
        pipeline_stage: ReasoningStage::CodeSynthesis,
        container_state_before: last_transition.state_before,
        container_state_after: last_transition.state_after,
        decision_record_id: request.decision_id.clone(),
        model_pick_audit_sequence: request.model_pick_audit_sequence,
    };

    let code = synthesize_code(&request.config.language, &summary, &request.spec_refs);
    let line_count = code.lines().count().max(1);
    let synthesis_artifact = Some(SynthesisArtifact {
        code,
        language: request.config.language.clone(),
        line_range: (1, line_count),
        spec_refs: request.spec_refs,
        provenance,
    });

    Ok(ReasoningPipeline {
        tenant_id: request.tenant_id,
        decision_id: request.decision_id,
        prompt: request.prompt,
        config: request.config,
        initial_state,
        final_state: state,
        transitions,
        synthesis_artifact,
        created_at_ms,
    })
}

fn transition_with_kernel(kernel: &KernelCore, state: u8, salt: u8) -> Result<u8, String> {
    let mut bits = kernel
        .unpack_u8_to_bits4x2(state)
        .map_err(|e| format!("failed to unpack state for reasoning transition: {e}"))?;
    let idx = (salt as usize) % bits.len();
    bits[idx] ^= 1;
    kernel
        .pack_bits4x2_to_u8(bits)
        .map_err(|e| format!("failed to pack state for reasoning transition: {e}"))
}

fn hash_transition(
    from: ReasoningStage,
    to: ReasoningStage,
    before: u8,
    after: u8,
    op_code: u16,
    op_param: u8,
    refs: &[GroundingRef],
) -> String {
    let payload = serde_json::json!({
        "from": from.as_str(),
        "to": to.as_str(),
        "before": before,
        "after": after,
        "op_code": op_code,
        "op_param": op_param,
        "grounding": refs,
    });
    sha256_hex(payload.to_string().as_bytes())
}

fn seed_state(prompt: &str) -> u8 {
    let digest = Sha256::digest(prompt.as_bytes());
    digest[0]
}

fn build_summary(prompt: &str) -> String {
    let clean = prompt.split_whitespace().take(32).collect::<Vec<_>>().join(" ");
    if clean.is_empty() {
        "empty prompt".to_string()
    } else {
        clean
    }
}

fn sha256_hex(bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    let digest = hasher.finalize();
    digest.iter().map(|b| format!("{b:02x}")).collect()
}

fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}
