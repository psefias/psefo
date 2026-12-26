//! Layer 2 (Inference): Closed-loop neuro-symbolic autoformalizer in pure Rust.
//! Connects any `GenerationBackend` (local Candle/Burn model, Ollama/llama.cpp HTTP client,
//! or custom generator) to the in-process `PsefoOracle` repair loop.
use crate::Verdict;
use crate::neural::reward::{FrozenData, PsefoOracle, RewardBreakdown, extract_psefo_block};
use serde::Serialize;

pub const SYSTEM_PROMPT: &str = "You translate a natural-language factual sentence into a valid Psefo/1 claim block.
Rules:
- Use only the periods, universes, measures, and terms declared in the provided vocabulary.
- Always state the closed universe (`of N <universe>`) for counts, ranks, and superlatives.
- Always state `without_ties` or `tied_with` on ranks.
- For `more_than`, put the larger side first so the difference is strictly positive.
- Dates must be written in ISO YYYY-MM-DD form.
- Output ONLY the `.psefo` claim block.";

#[derive(Clone, Debug, Serialize)]
pub struct Message {
    pub role: String,
    pub content: String,
}

/// Pluggable neural text-generation backend (Candle/Burn local weights, llama.cpp, API, or mock).
pub trait GenerationBackend {
    fn generate(&mut self, system: &str, messages: &[Message]) -> Result<String, String>;
}

#[derive(Clone, Debug, Serialize)]
pub struct FormalizationAttempt {
    pub round: usize,
    pub candidate: String,
    pub reward: RewardBreakdown,
}

#[derive(Clone, Debug, Serialize)]
pub struct FormalizationResult {
    pub success: bool,
    pub psefo: String,
    pub reward: RewardBreakdown,
    pub attempts: Vec<FormalizationAttempt>,
}

pub struct Autoformalizer<B: GenerationBackend> {
    pub backend: B,
    pub oracle: PsefoOracle,
    pub max_rounds: usize,
}

impl<B: GenerationBackend> Autoformalizer<B> {
    pub fn new(backend: B, max_rounds: usize) -> Self {
        Self { backend, oracle: PsefoOracle, max_rounds: max_rounds.max(1) }
    }

    pub fn formalize(
        &mut self,
        sentence: &str,
        vocabulary_psefo: &str,
        claim_id: &str,
        data: Option<&FrozenData>,
        expected: Verdict,
    ) -> Result<FormalizationResult, String> {
        let mut messages = vec![Message {
            role: "user".into(),
            content: format!(
                "Vocabulary:\n```psefo\n{}\n```\n\nWrite claim `{claim_id}` expressing this sentence:\n\"{}\"",
                vocabulary_psefo.trim(),
                sentence.trim()
            ),
        }];

        let mut attempts = Vec::new();
        let mut best_candidate = String::new();
        let mut best_reward: Option<RewardBreakdown> = None;

        for round in 1..=self.max_rounds {
            let raw = self.backend.generate(SYSTEM_PROMPT, &messages)?;
            let candidate = extract_psefo_block(&raw);
            let reward = self.oracle.score(&candidate, vocabulary_psefo, data, expected);
            attempts.push(FormalizationAttempt { round, candidate: candidate.clone(), reward: reward.clone() });

            if best_reward.as_ref().is_none_or(|b| reward.total > b.total) {
                best_candidate = candidate.clone();
                best_reward = Some(reward.clone());
            }

            let verified = reward.parsed && reward.typed && (data.is_none() || reward.eval_reward > 0.0);
            if verified {
                let final_text = self.oracle.format_candidate(&candidate, vocabulary_psefo, data).unwrap_or(candidate);
                let final_reward = self.oracle.score(&final_text, vocabulary_psefo, data, expected);
                return Ok(FormalizationResult { success: true, psefo: final_text, reward: final_reward, attempts });
            }

            let feedback = if reward.diagnostics.is_empty() {
                "Candidate did not pass verification.".to_owned()
            } else {
                reward.diagnostics.join("\n")
            };
            messages.push(Message { role: "assistant".into(), content: format!("```psefo\n{candidate}\n```") });
            messages.push(Message {
                role: "user".into(),
                content: format!(
                    "Psefo verification failed (reward={:.2}):\n{feedback}\n\nFix the claim and return ONLY the corrected `.psefo` block.",
                    reward.total
                ),
            });
        }

        let reward = best_reward.ok_or_else(|| "no formalization attempts ran".to_owned())?;
        Ok(FormalizationResult { success: false, psefo: best_candidate, reward, attempts })
    }
}
