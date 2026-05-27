use std::path::{Path, PathBuf};
use std::sync::Mutex;

use anyhow::{Context, Result};
use ort::session::Session;

use super::rules::MatchCandidate;

/// Model download sources, ordered by preference.
/// Primary uses hf-mirror.com for China accessibility.
const MODEL_SOURCES: &[(&str, &str)] = &[
    (
        "hf-mirror",
        "https://hf-mirror.com/Xenova/bert-base-NER/resolve/main",
    ),
    (
        "huggingface",
        "https://huggingface.co/Xenova/bert-base-NER/resolve/main",
    ),
];

/// (filename, URL suffix relative to model base)
const MODEL_FILES: &[(&str, &str)] = &[
    ("model.onnx", "/onnx/model.onnx"),
    ("tokenizer.json", "/tokenizer.json"),
];

/// Message shown when the HuggingFace download fails (e.g., model files moved).
const MODEL_FALLBACK_MSG: &str = " Please check the model repository (hf-mirror.com or huggingface.co/Xenova/bert-base-NER), or manually place model.onnx and tokenizer.json in the model directory.";

/// Default BIO label mapping for dslim/bert-base-NER.
const LABEL_NAMES: &[&str] = &[
    "O",      // 0
    "B-PER",  // 1
    "I-PER",  // 2
    "B-ORG",  // 3
    "I-ORG",  // 4
    "B-LOC",  // 5
    "I-LOC",  // 6
    "B-MISC", // 7
    "I-MISC", // 8
];

/// Category mapping from BIO label to sanitizer category.
fn bio_to_category(bio_label: &str) -> &'static str {
    match bio_label {
        "B-PER" | "I-PER" => "PERSON",
        "B-ORG" | "I-ORG" => "ORGANIZATION",
        "B-LOC" | "I-LOC" => "LOCATION",
        "B-MISC" | "I-MISC" => "MISCELLANEOUS",
        _ => "ENTITY",
    }
}

/// Replacement prefix from BIO label.
fn bio_to_prefix(bio_label: &str) -> &'static str {
    match bio_label {
        "B-PER" | "I-PER" => "PERSON",
        "B-ORG" | "I-ORG" => "ORG",
        "B-LOC" | "I-LOC" => "LOC",
        "B-MISC" | "I-MISC" => "MISC",
        _ => "ENTITY",
    }
}

/// ML-based NER engine using ONNX Runtime + HuggingFace tokenizers.
/// Auto-downloads model from HuggingFace on first use.
pub struct MlEngine {
    session: Mutex<Option<Session>>,
    tokenizer: Option<tokenizers::Tokenizer>,
    label_names: Vec<String>,
    pub available: bool,
    model_dir: PathBuf,
}

impl MlEngine {
    /// Create a new ML engine.
    /// If `model_path` is Some, tries to load from that path.
    /// If `model_path` is None, looks in default data directory.
    pub fn load(model_path: Option<&str>) -> Self {
        let model_dir = model_path
            .map(PathBuf::from)
            .unwrap_or_else(Self::default_model_dir);

        std::fs::create_dir_all(&model_dir).ok();

        let model_file = model_dir.join("model.onnx");
        let tokenizer_file = model_dir.join("tokenizer.json");

        if model_file.exists() && tokenizer_file.exists() {
            match Self::load_from_files(&model_file, &tokenizer_file) {
                Ok((session, tokenizer)) => {
                    return Self {
                        session: Mutex::new(Some(session)),
                        tokenizer: Some(tokenizer),
                        label_names: LABEL_NAMES.iter().map(|s| s.to_string()).collect(),
                        available: true,
                        model_dir,
                    }
                }
                Err(e) => {
                    eprintln!("Failed to load ML model: {}. ML NER disabled.", e);
                }
            }
        } else {
            eprintln!(
                "ML model not found at {}. Call download() or place model.onnx and tokenizer.json in that directory.",
                model_dir.display()
            );
        }

        Self {
            session: Mutex::new(None),
            tokenizer: None,
            label_names: Vec::new(),
            available: false,
            model_dir,
        }
    }

    fn default_model_dir() -> PathBuf {
        let base = directories::ProjectDirs::from("com", "cloudsafe", "CloudSafe")
            .map(|d| d.data_dir().to_path_buf())
            .unwrap_or_else(|| PathBuf::from("."));
        base.join("models").join("bert-ner")
    }

    fn load_from_files(
        model_path: &Path,
        tokenizer_path: &Path,
    ) -> Result<(Session, tokenizers::Tokenizer)> {
        // Check CPU compatibility before loading ONNX Runtime.
        // Prebuilt ORT binaries require AVX2; crash with SIGILL on older CPUs.
        if !Self::cpu_supports_ort() {
            anyhow::bail!("CPU does not support AVX2 (required for ONNX Runtime). Try running on a newer CPU.");
        }
        let session = Session::builder()?.commit_from_file(model_path)?;
        let tokenizer = tokenizers::Tokenizer::from_file(tokenizer_path)
            .map_err(|e| anyhow::anyhow!("failed to load tokenizer: {}", e))?;
        Ok((session, tokenizer))
    }

    /// Check if CPU supports ONNX Runtime's AVX2 requirement.
    #[cfg(target_arch = "x86_64")]
    fn cpu_supports_ort() -> bool {
        std::fs::read_to_string("/proc/cpuinfo")
            .map(|s| s.contains("avx2"))
            .unwrap_or(false)
    }
    #[cfg(not(target_arch = "x86_64"))]
    fn cpu_supports_ort() -> bool {
        true
    }

    /// Download the default NER model from available sources (tries each in order).
    /// Downloads model.onnx (~170MB) and tokenizer.json.
    pub async fn download(&self) -> Result<()> {
        for (file_name, url_suffix) in MODEL_FILES {
            let dest = self.model_dir.join(file_name);
            if dest.exists() {
                println!("  {} already exists, skipping", file_name);
                continue;
            }
            Self::download_file(file_name, url_suffix, &dest).await?;
        }
        println!("Model download complete.");
        Ok(())
    }

    /// Try to download a single file from all sources.
    async fn download_file(file_name: &str, url_suffix: &str, dest: &Path) -> Result<()> {
        let mut last_err = None;
        for &(source_name, base_url) in MODEL_SOURCES {
            let url = format!("{}{}", base_url, url_suffix);
            println!(
                "  Downloading {} from {} ({}) ...",
                file_name, source_name, url
            );
            match Self::download_from_url(&url).await {
                Ok(bytes) => {
                    tokio::fs::write(dest, &bytes)
                        .await
                        .with_context(|| format!("failed to write {}", dest.display()))?;
                    println!("  Saved {} to {}", file_name, dest.display());
                    return Ok(());
                }
                Err(e) => {
                    eprintln!("  Failed to download from {}: {}", source_name, e);
                    last_err = Some(e);
                }
            }
        }
        let err_msg = last_err.map(|e| e.to_string()).unwrap_or_default();
        Err(anyhow::anyhow!(
            "Failed to download {} from all sources: {}. {}",
            file_name,
            err_msg,
            MODEL_FALLBACK_MSG
        ))
    }

    /// Download a single file from a URL.
    async fn download_from_url(url: &str) -> Result<Vec<u8>> {
        let response = reqwest::get(url)
            .await
            .with_context(|| format!("failed to download {}", url))?;
        if !response.status().is_success() {
            anyhow::bail!("HTTP {}", response.status());
        }
        let bytes = response
            .bytes()
            .await
            .with_context(|| format!("failed to read response from {}", url))?;
        Ok(bytes.to_vec())
    }

    /// Predict entities in text using the ML model.
    pub fn predict(
        &self,
        text: &str,
        _entity_types: &[String],
        min_confidence: f64,
    ) -> Vec<MatchCandidate> {
        let mut session_guard = self.session.lock().unwrap();
        let session = match session_guard.as_mut() {
            Some(s) => s,
            None => return Vec::new(),
        };
        let tokenizer = match &self.tokenizer {
            Some(t) => t,
            None => return Vec::new(),
        };

        if text.trim().is_empty() {
            return Vec::new();
        }

        // Tokenize
        let encoding = match tokenizer.encode(text, true) {
            Ok(enc) => enc,
            Err(_) => return Vec::new(),
        };

        let input_ids = encoding.get_ids();
        let attention_mask = encoding.get_attention_mask();
        let token_type_ids = encoding.get_type_ids();
        let seq_len = input_ids.len();

        // BERT max sequence length
        const MAX_LEN: usize = 512;
        let padded_len = seq_len.min(MAX_LEN);

        if padded_len < 3 {
            return Vec::new();
        }

        // Build input arrays (batch=1)
        let mut ids_arr = vec![0i64; MAX_LEN];
        let mut mask_arr = vec![0i64; MAX_LEN];
        let mut types_arr = vec![0i64; MAX_LEN];

        for i in 0..padded_len {
            ids_arr[i] = input_ids[i] as i64;
            mask_arr[i] = attention_mask[i] as i64;
            types_arr[i] = token_type_ids[i] as i64;
        }

        // Build input data (use boxed slices to avoid ndarray version conflicts with ort)
        let ids_box: Box<[i64]> = ids_arr.into_boxed_slice();
        let mask_box: Box<[i64]> = mask_arr.into_boxed_slice();
        let types_box: Box<[i64]> = types_arr.into_boxed_slice();
        let shape = vec![1i64, MAX_LEN as i64];

        let ids_val = match ort::value::Value::from_array((shape.clone(), ids_box)) {
            Ok(v) => v,
            Err(_) => return Vec::new(),
        };
        let mask_val = match ort::value::Value::from_array((shape.clone(), mask_box)) {
            Ok(v) => v,
            Err(_) => return Vec::new(),
        };
        let types_val = match ort::value::Value::from_array((shape.clone(), types_box)) {
            Ok(v) => v,
            Err(_) => return Vec::new(),
        };

        // Run inference
        let outputs = match session.run(ort::inputs![
            "input_ids" => ids_val,
            "attention_mask" => mask_val,
            "token_type_ids" => types_val,
        ]) {
            Ok(o) => o,
            Err(_) => return Vec::new(),
        };

        // Get logits output
        let logits_tensor = match outputs.get("logits") {
            Some(t) => t,
            None => return Vec::new(),
        };

        let logits = match logits_tensor.try_extract_tensor::<f32>() {
            Ok(t) => t,
            Err(_) => return Vec::new(),
        };

        // logits shape: (1, seq_len, num_labels)
        // `try_extract_tensor` returns (&Shape, &[f32])
        let logits_slice = logits.1;
        if logits_slice.is_empty() {
            return Vec::new();
        }

        let num_labels = self.label_names.len();

        let logits_per_token: Vec<&[f32]> = logits_slice.chunks(num_labels).collect();
        let num_tokens = logits_per_token.len().min(padded_len);

        let mut predictions: Vec<(usize, f32)> = Vec::new(); // (label_idx, confidence)
        for token_logits in &logits_per_token[..num_tokens] {
            let (best_label, prob) = softmax_argmax(token_logits);
            predictions.push((best_label, prob));
        }

        // Decode BIO tags to entities and map to character positions
        let decoded = self.decode_bio(&predictions, &encoding, text);

        // Convert to MatchCandidate
        let mut candidates: Vec<MatchCandidate> = Vec::new();
        for (entity_text, label, conf, start_offset, end_offset) in decoded {
            if min_confidence > 0.0 && conf < min_confidence {
                continue;
            }

            candidates.push(MatchCandidate {
                start: start_offset,
                end: end_offset,
                original: entity_text,
                category: bio_to_category(&label).to_string(),
                confidence: conf,
                source: "ml".to_string(),
                replacement_prefix: bio_to_prefix(&label).to_string(),
            });
        }

        candidates
    }

    /// Decode BIO-tagged token predictions into entity spans.
    fn decode_bio(
        &self,
        predictions: &[(usize, f32)],
        encoding: &tokenizers::Encoding,
        original_text: &str,
    ) -> Vec<(String, String, f64, usize, usize)> {
        let mut entities: Vec<(String, String, f64, usize, usize)> = Vec::new();
        let mut current_entity: Option<(String, Vec<usize>, Vec<f32>)> = None;

        let num_tokens = predictions.len().min(encoding.get_ids().len());

        for (i, &(label_idx, conf)) in predictions.iter().enumerate().take(num_tokens) {
            let label = if label_idx < self.label_names.len() {
                &self.label_names[label_idx]
            } else {
                "O"
            };

            // Get character offsets for this token
            let (token_start, token_end) = encoding.get_offsets()[i];

            // Skip special tokens [CLS] (index 0) and [SEP] (last)
            // Special tokens typically have (0,0) offsets
            if token_start == 0 && token_end == 0 {
                Self::close_entity(&mut current_entity, &mut entities, encoding, original_text);
                continue;
            }

            if let Some(entity_type) = label.strip_prefix("B-") {
                // Close previous entity if any
                Self::close_entity(&mut current_entity, &mut entities, encoding, original_text);

                // Start new entity
                current_entity = Some((entity_type.to_string(), vec![i], vec![conf]));
            } else if let Some(entity_type) = label.strip_prefix("I-") {
                match &mut current_entity {
                    Some((ref et, ref mut indices, ref mut confs)) if et == entity_type => {
                        indices.push(i);
                        confs.push(conf);
                    }
                    _ => {
                        // Mismatched I- without B-: close old, start new
                        Self::close_entity(
                            &mut current_entity,
                            &mut entities,
                            encoding,
                            original_text,
                        );
                        current_entity = Some((entity_type.to_string(), vec![i], vec![conf]));
                    }
                }
            } else {
                // "O" token — close any open entity
                Self::close_entity(&mut current_entity, &mut entities, encoding, original_text);
            }
        }

        // Close any remaining entity
        Self::close_entity(&mut current_entity, &mut entities, encoding, original_text);

        entities
    }

    fn close_entity(
        current: &mut Option<(String, Vec<usize>, Vec<f32>)>,
        entities: &mut Vec<(String, String, f64, usize, usize)>,
        encoding: &tokenizers::Encoding,
        original_text: &str,
    ) {
        if let Some((entity_type, token_indices, confs)) = current.take() {
            let avg_conf = confs.iter().sum::<f32>() / confs.len() as f32;
            let start_offset = encoding.get_offsets()[token_indices[0]].0;
            let end_offset = encoding.get_offsets()[*token_indices.last().unwrap()].1;
            let end = end_offset.min(original_text.len());
            if start_offset < end {
                let original_slice = &original_text[start_offset..end];
                entities.push((
                    original_slice.to_string(),
                    entity_type,
                    avg_conf as f64,
                    start_offset,
                    end,
                ));
            }
        }
    }
}

/// Compute softmax over logits and return (argmax_label_index, max_probability).
fn softmax_argmax(logits: &[f32]) -> (usize, f32) {
    if logits.is_empty() {
        return (0, 0.0);
    }
    let max_val = logits.iter().cloned().fold(f32::NEG_INFINITY, f32::max);
    let mut exp_sum = 0.0f32;
    let mut exps = Vec::with_capacity(logits.len());
    for &l in logits {
        let e = (l - max_val).exp();
        exps.push(e);
        exp_sum += e;
    }
    if exp_sum <= 0.0 {
        return (0, 0.0);
    }
    let mut best_label = 0;
    let mut best_prob = 0.0f32;
    for (i, e) in exps.iter().enumerate() {
        let p = e / exp_sum;
        if p > best_prob {
            best_prob = p;
            best_label = i;
        }
    }
    (best_label, best_prob)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_model_not_available() {
        let engine = MlEngine::load(Some("/nonexistent/model.onnx"));
        let results = engine.predict("hello world", &["person".to_string()], 0.7);
        assert!(results.is_empty());
    }

    #[test]
    fn test_empty_model_path() {
        let engine = MlEngine::load(None);
        let results = engine.predict("张三", &["person".to_string()], 0.5);
        assert!(results.is_empty());
    }

    #[test]
    fn test_empty_text() {
        let engine = MlEngine::load(None);
        let results = engine.predict("", &[], 0.0);
        assert!(results.is_empty());
    }

    #[test]
    fn test_bio_category_mapping() {
        assert_eq!(bio_to_category("B-PER"), "PERSON");
        assert_eq!(bio_to_category("I-PER"), "PERSON");
        assert_eq!(bio_to_category("B-ORG"), "ORGANIZATION");
        assert_eq!(bio_to_category("I-LOC"), "LOCATION");
        assert_eq!(bio_to_category("B-MISC"), "MISCELLANEOUS");
    }

    #[test]
    fn test_softmax_argmax() {
        let logits = vec![0.0, 1.0, 2.0, 3.0];
        let (_label, prob) = softmax_argmax(&logits);
        assert!(prob > 0.5);
        assert!(prob <= 1.0);
    }

    #[test]
    fn test_softmax_argmax_empty() {
        let (label, prob) = softmax_argmax(&[]);
        assert_eq!(label, 0);
        assert_eq!(prob, 0.0);
    }

    #[test]
    fn test_softmax_all_equal() {
        let logits = vec![1.0, 1.0, 1.0];
        let (_label, prob) = softmax_argmax(&logits);
        assert!((prob - 1.0 / 3.0).abs() < 0.01);
    }
}
