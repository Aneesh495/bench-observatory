use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use bo_domain::{
    BoError, BoResult, ModelSubjectConfig, SamplingReceipt, canonical_sha256, sha256_str,
};
use serde::{Deserialize, Serialize};

/// Key locking cached model responses to exact `(subject_id, model_version, input_hash,
/// temperature, top_p, seed)` so hosted version upgrades or parameter edits never
/// serve stale cache hits.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct SamplingCacheKey {
    pub subject_id: String,
    pub model_version: String,
    pub input_hash: String,
    pub seed: u64,
    pub params_hash: String,
}

impl SamplingCacheKey {
    pub fn build(subject: &ModelSubjectConfig, input_hash: &str, seed: u64) -> BoResult<Self> {
        let params_hash = canonical_sha256(&serde_json::json!({
            "backend": subject.backend,
            "temperature_milli": (subject.temperature * 1000.0).round() as i64,
            "top_p_milli": (subject.top_p * 1000.0).round() as i64,
            "max_tokens": subject.max_tokens,
        }))?;
        Ok(Self {
            subject_id: subject.subject_id.clone(),
            model_version: subject.model_version.clone(),
            input_hash: input_hash.to_string(),
            seed,
            params_hash,
        })
    }

    pub fn digest(&self) -> String {
        sha256_str(&format!(
            "{}:{}:{}:{}:{}",
            self.subject_id, self.model_version, self.input_hash, self.seed, self.params_hash
        ))
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CachedSampleEntry {
    pub key_digest: String,
    pub raw_response: String,
    pub receipt: SamplingReceipt,
}

/// Persistent JSONL cache separating fresh model calls from cache hits and retries (G04).
pub struct SamplingCache {
    path: PathBuf,
    entries: BTreeMap<String, CachedSampleEntry>,
}

impl SamplingCache {
    pub fn open(path: impl Into<PathBuf>) -> BoResult<Self> {
        let path = path.into();
        let mut entries = BTreeMap::new();
        if path.exists() {
            let raw = fs::read_to_string(&path).map_err(|source| BoError::Io {
                context: format!("read cache {}", path.display()),
                source,
            })?;
            for line in raw.lines() {
                let t = line.trim();
                if t.is_empty() {
                    continue;
                }
                if let Ok(item) = serde_json::from_str::<CachedSampleEntry>(t) {
                    entries.insert(item.key_digest.clone(), item);
                }
            }
        }
        Ok(Self { path, entries })
    }

    pub fn get(&self, key: &SamplingCacheKey) -> Option<&CachedSampleEntry> {
        self.entries.get(&key.digest())
    }

    pub fn insert(
        &mut self,
        key: &SamplingCacheKey,
        raw_response: String,
        receipt: SamplingReceipt,
    ) -> BoResult<()> {
        let digest = key.digest();
        self.entries.insert(
            digest.clone(),
            CachedSampleEntry {
                key_digest: digest,
                raw_response,
                receipt,
            },
        );
        self.flush()
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn flush(&self) -> BoResult<()> {
        if let Some(parent) = self.path.parent() {
            fs::create_dir_all(parent).map_err(|source| BoError::Io {
                context: format!("create_dir_all {}", parent.display()),
                source,
            })?;
        }
        let mut buf = String::new();
        for item in self.entries.values() {
            let line = serde_json::to_string(item).map_err(|source| BoError::Serialization {
                context: "encode cache entry".to_string(),
                source,
            })?;
            buf.push_str(&line);
            buf.push('\n');
        }
        fs::write(&self.path, buf.as_bytes()).map_err(|source| BoError::Io {
            context: format!("write cache {}", self.path.display()),
            source,
        })
    }
}

pub fn cache_path_for(root: &Path) -> PathBuf {
    root.join("sampling_cache.jsonl")
}
