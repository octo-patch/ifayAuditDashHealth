use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "snake_case")]
pub enum ReasoningStage {
    PromptInterpretation,
    ChainOfThoughtDecomposition,
    ExternalGrounding,
    SpecSynthesis,
    CodeSynthesis,
    SelfVerification,
    Validation,
}

impl ReasoningStage {
    pub fn ordered() -> Vec<Self> {
        vec![
            Self::PromptInterpretation,
            Self::ChainOfThoughtDecomposition,
            Self::ExternalGrounding,
            Self::SpecSynthesis,
            Self::CodeSynthesis,
            Self::SelfVerification,
            Self::Validation,
        ]
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::PromptInterpretation => "prompt_interpretation",
            Self::ChainOfThoughtDecomposition => "chain_of_thought_decomposition",
            Self::ExternalGrounding => "external_grounding",
            Self::SpecSynthesis => "spec_synthesis",
            Self::CodeSynthesis => "code_synthesis",
            Self::SelfVerification => "self_verification",
            Self::Validation => "validation",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReasoningOperation {
    pub op_code: u16,
    pub param: u8,
}
