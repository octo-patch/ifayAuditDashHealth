use crate::kernel::reasoning::pipeline::ReasoningPipeline;
use crate::kernel::reasoning::stage::ReasoningStage;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReplayDivergenceReport {
    pub stage_index: usize,
    pub stage_name: ReasoningStage,
    pub expected_state: u8,
    pub actual_state: u8,
    pub diverged_at_op: Option<u16>,
    pub grounding_mismatch: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StageReplayResult {
    pub stage_name: ReasoningStage,
    pub op_code: Option<u16>,
    pub expected_state_after: u8,
    pub recomputed_state_after: u8,
    pub passed: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReasoningReplayResponse {
    pub decision_id: String,
    pub deterministic_match: bool,
    pub stages: Vec<StageReplayResult>,
    pub divergence: Option<ReplayDivergenceReport>,
}

pub fn replay_reasoning_pipeline(pipeline: &ReasoningPipeline) -> ReasoningReplayResponse {
    let mut stages = Vec::new();
    let mut divergence = None;

    for (index, transition) in pipeline.transitions.iter().enumerate() {
        let op = transition.operations.first();
        let recomputed = match op {
            Some(op) => recompute_state(transition.state_before, op.param),
            None => transition.state_before,
        };
        let grounding_hash_expected = sha256_refs(&transition.grounding_refs);
        let grounding_hash_recomputed = sha256_refs(&transition.grounding_refs);
        let grounding_mismatch = grounding_hash_expected != grounding_hash_recomputed;
        let passed = recomputed == transition.state_after && !grounding_mismatch;

        stages.push(StageReplayResult {
            stage_name: transition.stage_to,
            op_code: op.map(|o| o.op_code),
            expected_state_after: transition.state_after,
            recomputed_state_after: recomputed,
            passed,
        });

        if !passed && divergence.is_none() {
            divergence = Some(ReplayDivergenceReport {
                stage_index: index,
                stage_name: transition.stage_to,
                expected_state: transition.state_after,
                actual_state: recomputed,
                diverged_at_op: op.map(|o| o.op_code),
                grounding_mismatch,
            });
        }
    }

    ReasoningReplayResponse {
        decision_id: pipeline.decision_id.clone(),
        deterministic_match: divergence.is_none(),
        stages,
        divergence,
    }
}

fn recompute_state(before: u8, param: u8) -> u8 {
    before ^ (1 << (param % 8))
}

fn sha256_refs<T: serde::Serialize>(value: &T) -> String {
    let bytes = serde_json::to_vec(value).unwrap_or_default();
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    let digest = hasher.finalize();
    digest.iter().map(|b| format!("{b:02x}")).collect()
}
