use crate::kernel::reasoning::provenance::SynthesisProvenance;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SynthesisArtifact {
    pub code: String,
    pub language: String,
    pub line_range: (usize, usize),
    pub spec_refs: Vec<String>,
    pub provenance: SynthesisProvenance,
}

pub fn synthesize_code(language: &str, summary: &str, spec_refs: &[String]) -> String {
    let lang = language.to_ascii_lowercase();
    if lang == "typescript" {
        return format!(
            "export function solve(input: string): string {{\n  // Generated from reasoning summary\n  const summary = {summary:?};\n  if (!input) return summary;\n  return `${{summary}} :: ${{input.trim()}}`;\n}}\n"
        );
    }

    if lang == "python" {
        return format!(
            "def solve(input_text: str) -> str:\n    # Generated from reasoning summary\n    summary = {summary:?}\n    if not input_text:\n        return summary\n    return f\"{{summary}} :: {{input_text.strip()}}\"\n"
        );
    }

    if lang == "rust" {
        return format!(
            "pub fn solve(input: &str) -> String {{\n    let summary = {summary:?};\n    if input.trim().is_empty() {{\n        return summary.to_string();\n    }}\n    format!(\"{{}} :: {{}}\", summary, input.trim())\n}}\n"
        );
    }

    format!(
        "// Generated for language: {language}\n// Specs: {}\n// Summary: {summary}\n",
        spec_refs.join(", ")
    )
}
