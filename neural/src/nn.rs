//! Pure-Rust, zero-dependency trainable neural network engine (sparse hashed n-gram embeddings -> ReLU MLP -> sigmoid).
//! Uses analytic backpropagation and the Adam optimizer with deterministic initialization and JSON weight persistence.
use serde::{Deserialize, Serialize};
use std::{fs, path::Path};

#[derive(Clone, Debug)]
pub struct TrainConfig {
    pub buckets: usize,
    pub hidden_dim: usize,
    pub epochs: usize,
    pub lr: f64,
    pub weight_decay: f64,
    pub seed: u64,
}
impl Default for TrainConfig {
    fn default() -> Self {
        Self { buckets: 1024, hidden_dim: 32, epochs: 35, lr: 0.02, weight_decay: 1e-4, seed: 42 }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct BinaryMlp {
    pub buckets: usize,
    pub hidden_dim: usize,
    /// Row-major `[buckets * hidden_dim]` input embedding/projection weights.
    pub w1: Vec<f64>,
    pub b1: Vec<f64>,
    /// Output head weights `[hidden_dim]`.
    pub w2: Vec<f64>,
    pub b2: f64,
}

#[derive(Clone, Debug, Serialize)]
pub struct TrainMetrics {
    pub epochs: usize,
    pub samples: usize,
    pub final_loss: f64,
    pub train_accuracy: f64,
}

/// Deterministic xorshift64* PRNG for reproducible weight initialization and shuffling.
struct Rng(u64);
impl Rng {
    fn new(seed: u64) -> Self {
        Self(if seed == 0 { 0x9e37_79b9_7f4a_7c15 } else { seed })
    }
    fn next_u64(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545_f491_4f6c_dd1d)
    }
    /// Uniform in `[-1.0, 1.0]`.
    fn uniform_signed(&mut self) -> f64 {
        let u = (self.next_u64() >> 11) as f64 / ((1u64 << 53) as f64);
        2.0 * u - 1.0
    }
    fn shuffle<T>(&mut self, slice: &mut [T]) {
        for i in (1..slice.len()).rev() {
            let j = (self.next_u64() as usize) % (i + 1);
            slice.swap(i, j);
        }
    }
}

fn fnv1a(bytes: &[u8]) -> u64 {
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    for &b in bytes {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    h
}

fn push_hashed(feats: &mut Vec<(usize, f64)>, buckets: usize, prefix: &[u8], token: &str, weight: f64) {
    if buckets == 0 {
        return;
    }
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    for &b in prefix.iter().chain(b":").chain(token.as_bytes()) {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    feats.push(((h as usize) % buckets, weight));
}

fn normalize_tokens(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    for c in text.chars() {
        if c.is_alphanumeric() || matches!(c, '%' | '<' | '>' | '=' | '_' | '-') {
            for lc in c.to_lowercase() {
                cur.push(lc);
            }
        } else if !cur.is_empty() {
            out.push(std::mem::take(&mut cur));
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

/// Extract L2-normalized sparse hashed features (unigrams, bigrams, char trigrams, numeric shape).
pub fn featurize_text(text: &str, buckets: usize) -> Vec<(usize, f64)> {
    if buckets == 0 {
        return Vec::new();
    }
    let mut raw = Vec::new();
    let tokens = normalize_tokens(text);
    for tok in &tokens {
        push_hashed(&mut raw, buckets, b"w", tok, 1.0);
        if tok.chars().any(|c| c.is_ascii_digit()) {
            push_hashed(&mut raw, buckets, b"shape", "HAS_DIGIT", 1.2);
        }
        if tok.contains('%') {
            push_hashed(&mut raw, buckets, b"shape", "HAS_PERCENT", 1.2);
        }
        let chars: Vec<char> = tok.chars().collect();
        if chars.len() >= 3 {
            for w in chars.windows(3) {
                let tri: String = w.iter().collect();
                push_hashed(&mut raw, buckets, b"c3", &tri, 0.5);
            }
        }
    }
    for pair in tokens.windows(2) {
        let bi = format!("{}_{}", pair[0], pair[1]);
        push_hashed(&mut raw, buckets, b"bi", &bi, 0.8);
    }
    accumulate_and_normalize(raw)
}

/// Extract L2-normalized sparse hashed features for a `(sentence, formal_claim)` pair.
pub fn featurize_pair(left: &str, right: &str, buckets: usize) -> Vec<(usize, f64)> {
    if buckets == 0 {
        return Vec::new();
    }
    let mut raw = Vec::new();
    let lt = normalize_tokens(left);
    let rt = normalize_tokens(right);
    for t in &lt {
        push_hashed(&mut raw, buckets, b"L", t, 0.7);
    }
    for t in &rt {
        push_hashed(&mut raw, buckets, b"R", t, 0.7);
    }
    let lset: std::collections::HashSet<&str> = lt.iter().map(String::as_str).collect();
    let rset: std::collections::HashSet<&str> = rt.iter().map(String::as_str).collect();
    let overlap = lset.intersection(&rset).count();
    let union = lset.union(&rset).count().max(1);
    let jaccard_bin = ((overlap * 10) / union).min(10);
    push_hashed(&mut raw, buckets, b"jac", &jaccard_bin.to_string(), 1.5);
    for shared in lset.intersection(&rset) {
        push_hashed(&mut raw, buckets, b"S", shared, 1.2);
    }
    for only_r in rset.difference(&lset) {
        push_hashed(&mut raw, buckets, b"MR", only_r, 0.9);
    }
    for pair in rt.windows(2) {
        let bi = format!("{}_{}", pair[0], pair[1]);
        push_hashed(&mut raw, buckets, b"Rbi", &bi, 0.8);
    }
    // Order-sensitive hash for `more_than` / comparison symmetry detection.
    let order_sig = format!("{}_{}", lt.first().map(String::as_str).unwrap_or(""), rt.first().map(String::as_str).unwrap_or(""));
    let idx = (fnv1a(order_sig.as_bytes()) as usize) % buckets;
    raw.push((idx, 0.6));
    accumulate_and_normalize(raw)
}

fn accumulate_and_normalize(mut raw: Vec<(usize, f64)>) -> Vec<(usize, f64)> {
    raw.sort_unstable_by_key(|&(i, _)| i);
    let mut merged: Vec<(usize, f64)> = Vec::new();
    for (idx, val) in raw {
        if let Some(last) = merged.last_mut().filter(|(i, _)| *i == idx) {
            last.1 += val;
        } else {
            merged.push((idx, val));
        }
    }
    let norm = merged.iter().map(|(_, v)| v * v).sum::<f64>().sqrt();
    if norm > 0.0 {
        for (_, v) in &mut merged {
            *v /= norm;
        }
    }
    merged
}

fn sigmoid(x: f64) -> f64 {
    if x >= 0.0 {
        1.0 / (1.0 + (-x).exp())
    } else {
        let e = x.exp();
        e / (1.0 + e)
    }
}

impl BinaryMlp {
    pub fn init(cfg: &TrainConfig) -> Self {
        let buckets = cfg.buckets.max(1);
        let hidden_dim = cfg.hidden_dim.max(1);
        let w1_len = buckets.checked_mul(hidden_dim).expect("BinaryMlp weight dimensions overflow usize");
        let mut rng = Rng::new(cfg.seed);
        let scale1 = (2.0 / (buckets as f64)).sqrt();
        let scale2 = (2.0 / (hidden_dim as f64)).sqrt();
        let w1 = (0..w1_len).map(|_| rng.uniform_signed() * scale1).collect();
        let b1 = vec![0.0; hidden_dim];
        let w2 = (0..hidden_dim).map(|_| rng.uniform_signed() * scale2).collect();
        Self { buckets, hidden_dim, w1, b1, w2, b2: 0.0 }
    }

    /// Validate structural integrity and weight dimensions of a model.
    pub fn validate(&self) -> Result<(), String> {
        if self.buckets == 0 || self.hidden_dim == 0 {
            return Err(format!("invalid model dimensions: buckets={}, hidden_dim={}", self.buckets, self.hidden_dim));
        }
        let expected_w1 = self.buckets.checked_mul(self.hidden_dim).ok_or_else(|| "w1 dimension overflow".to_owned())?;
        if self.w1.len() != expected_w1 {
            return Err(format!("w1 length mismatch: got {}, expected {expected_w1}", self.w1.len()));
        }
        if self.b1.len() != self.hidden_dim {
            return Err(format!("b1 length mismatch: got {}, expected {}", self.b1.len(), self.hidden_dim));
        }
        if self.w2.len() != self.hidden_dim {
            return Err(format!("w2 length mismatch: got {}, expected {}", self.w2.len(), self.hidden_dim));
        }
        if !self.b2.is_finite()
            || self.w1.iter().any(|x| !x.is_finite())
            || self.b1.iter().any(|x| !x.is_finite())
            || self.w2.iter().any(|x| !x.is_finite())
        {
            return Err("model contains non-finite weights".into());
        }
        Ok(())
    }

    fn forward_hidden(&self, feats: &[(usize, f64)]) -> (Vec<f64>, f64) {
        let mut h = self.b1.clone();
        for &(idx, val) in feats {
            if idx >= self.buckets || !val.is_finite() {
                continue;
            }
            let Some(row) = idx.checked_mul(self.hidden_dim) else { continue };
            if row.saturating_add(self.hidden_dim) > self.w1.len() {
                continue;
            }
            for (hj, &w) in h.iter_mut().zip(&self.w1[row..row + self.hidden_dim]) {
                *hj += w * val;
            }
        }
        for x in &mut h {
            if *x < 0.0 {
                *x = 0.0;
            }
        }
        let mut logit = self.b2;
        for (&w, &hj) in self.w2.iter().zip(&h) {
            logit += w * hj;
        }
        (h, logit)
    }

    pub fn predict_proba(&self, feats: &[(usize, f64)]) -> f64 {
        let (_, logit) = self.forward_hidden(feats);
        sigmoid(logit)
    }

    pub fn predict_text(&self, text: &str) -> f64 {
        self.predict_proba(&featurize_text(text, self.buckets))
    }

    pub fn predict_pair(&self, left: &str, right: &str) -> f64 {
        self.predict_proba(&featurize_pair(left, right, self.buckets))
    }

    /// Train the neural classifier via online Adam with binary cross-entropy loss.
    pub fn train(samples: &[(Vec<(usize, f64)>, bool)], cfg: &TrainConfig) -> (Self, TrainMetrics) {
        let mut model = Self::init(cfg);
        if samples.is_empty() {
            return (model, TrainMetrics { epochs: 0, samples: 0, final_loss: 0.0, train_accuracy: 0.0 });
        }
        let mut m_w1 = vec![0.0; model.w1.len()];
        let mut v_w1 = vec![0.0; model.w1.len()];
        let mut m_b1 = vec![0.0; model.b1.len()];
        let mut v_b1 = vec![0.0; model.b1.len()];
        let mut m_w2 = vec![0.0; model.w2.len()];
        let mut v_w2 = vec![0.0; model.w2.len()];
        let (mut m_b2, mut v_b2) = (0.0, 0.0);

        let (beta1, beta2, eps) = (0.9_f64, 0.999_f64, 1e-8_f64);
        let lr = if cfg.lr.is_finite() && cfg.lr >= 0.0 { cfg.lr } else { 0.0 };
        let weight_decay = if cfg.weight_decay.is_finite() && cfg.weight_decay >= 0.0 { cfg.weight_decay } else { 0.0 };
        let mut step = 0u64;
        let mut order: Vec<usize> = (0..samples.len()).collect();
        let mut rng = Rng::new(cfg.seed ^ 0x517c_c1b7_2722_0a95);
        let mut last_loss = 0.0;

        for _ in 0..cfg.epochs {
            rng.shuffle(&mut order);
            let mut epoch_loss = 0.0;
            for &si in &order {
                let (feats, label) = &samples[si];
                let y = if *label { 1.0 } else { 0.0 };
                let (h, logit) = model.forward_hidden(feats);
                let p = sigmoid(logit).clamp(1e-12, 1.0 - 1e-12);
                epoch_loss += -(y * p.ln() + (1.0 - y) * (1.0 - p).ln());

                let d_logit = p - y;
                step += 1;
                let bc1 = 1.0 - beta1.powi(step as i32);
                let bc2 = 1.0 - beta2.powi(step as i32);

                // Output bias update
                m_b2 = beta1 * m_b2 + (1.0 - beta1) * d_logit;
                v_b2 = beta2 * v_b2 + (1.0 - beta2) * d_logit * d_logit;
                model.b2 -= lr * (m_b2 / bc1) / ((v_b2 / bc2).sqrt() + eps);

                // Backprop into hidden layer & output weights
                let mut d_h = vec![0.0; model.hidden_dim];
                for j in 0..model.hidden_dim {
                    let g2 = d_logit * h[j] + weight_decay * model.w2[j];
                    let w2_old = model.w2[j];
                    m_w2[j] = beta1 * m_w2[j] + (1.0 - beta1) * g2;
                    v_w2[j] = beta2 * v_w2[j] + (1.0 - beta2) * g2 * g2;
                    model.w2[j] -= lr * (m_w2[j] / bc1) / ((v_w2[j] / bc2).sqrt() + eps);

                    if h[j] > 0.0 {
                        d_h[j] = d_logit * w2_old;
                        m_b1[j] = beta1 * m_b1[j] + (1.0 - beta1) * d_h[j];
                        v_b1[j] = beta2 * v_b1[j] + (1.0 - beta2) * d_h[j] * d_h[j];
                        model.b1[j] -= lr * (m_b1[j] / bc1) / ((v_b1[j] / bc2).sqrt() + eps);
                    }
                }

                // Sparse update for active input rows only
                for &(idx, val) in feats {
                    if idx >= model.buckets || !val.is_finite() {
                        continue;
                    }
                    let Some(row) = idx.checked_mul(model.hidden_dim) else { continue };
                    if row.saturating_add(model.hidden_dim) > model.w1.len() {
                        continue;
                    }
                    for (j, &dh) in d_h.iter().enumerate() {
                        if dh == 0.0 {
                            continue;
                        }
                        let k = row + j;
                        let g1 = dh * val + weight_decay * model.w1[k];
                        m_w1[k] = beta1 * m_w1[k] + (1.0 - beta1) * g1;
                        v_w1[k] = beta2 * v_w1[k] + (1.0 - beta2) * g1 * g1;
                        model.w1[k] -= lr * (m_w1[k] / bc1) / ((v_w1[k] / bc2).sqrt() + eps);
                    }
                }
            }
            last_loss = epoch_loss / samples.len() as f64;
        }

        let correct = samples.iter().filter(|(f, y)| (model.predict_proba(f) >= 0.5) == *y).count();
        let metrics = TrainMetrics {
            epochs: cfg.epochs,
            samples: samples.len(),
            final_loss: (last_loss * 10_000.0).round() / 10_000.0,
            train_accuracy: (correct as f64 / samples.len() as f64 * 10_000.0).round() / 10_000.0,
        };
        (model, metrics)
    }

    pub fn save(&self, path: &Path) -> Result<(), String> {
        let json = serde_json::to_string(self).map_err(|e| e.to_string())?;
        fs::write(path, json).map_err(|e| format!("{}: {e}", path.display()))
    }

    pub fn load(path: &Path) -> Result<Self, String> {
        let text = fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
        let model: Self = serde_json::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))?;
        model.validate().map_err(|e| format!("{}: {e}", path.display()))?;
        Ok(model)
    }
}
