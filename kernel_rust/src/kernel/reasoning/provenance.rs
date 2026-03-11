use crate::kernel::reasoning::grounding::GroundingRef;
use crate::kernel::reasoning::stage::ReasoningStage;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SynthesisProvenance {
    pub model_id: String,
    pub model_version: String,
    pub prompt_template_hash: String,
    pub grounding_refs: Vec<GroundingRef>,
    pub pipeline_stage: ReasoningStage,
    pub container_state_before: u8,
    pub container_state_after: u8,
    pub decision_record_id: String,
    pub model_pick_audit_sequence: Option<u64>,
}
