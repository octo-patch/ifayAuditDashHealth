pub mod algebraic_verifier;
pub mod grounding;
pub mod pipeline;
pub mod provenance;
pub mod replay;
pub mod stage;
pub mod synthesis;

use crate::kernel::core::KernelCore;
use crate::kernel::reasoning::algebraic_verifier::{AlgebraicHealth, AlgebraicLawRecord, AlgebraicVerifier};
use crate::kernel::reasoning::pipeline::{run_reasoning_pipeline, ReasoningPipeline, RunReasoningRequest};
use crate::kernel::reasoning::replay::{replay_reasoning_pipeline, ReasoningReplayResponse};
use std::path::Path;

#[derive(Debug, Clone)]
pub struct ReasoningOrchestrator {
    algebraic: AlgebraicVerifier,
}

impl ReasoningOrchestrator {
    pub fn new(csv_path: &Path) -> Result<Self, String> {
        let algebraic = AlgebraicVerifier::load_from_csv(csv_path)?;
        Ok(Self { algebraic })
    }

    pub fn run_pipeline(
        &self,
        kernel: &KernelCore,
        request: RunReasoningRequest,
    ) -> Result<ReasoningPipeline, String> {
        run_reasoning_pipeline(kernel, request)
    }

    pub fn replay_pipeline(&self, pipeline: &ReasoningPipeline) -> ReasoningReplayResponse {
        replay_reasoning_pipeline(pipeline)
    }

    pub fn algebraic_health(&self) -> AlgebraicHealth {
        self.algebraic.health()
    }

    pub fn algebraic_law(&self, opcode: u16) -> Option<AlgebraicLawRecord> {
        self.algebraic.get(opcode)
    }
}
