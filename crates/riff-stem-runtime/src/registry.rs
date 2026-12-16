use std::collections::{BTreeMap, HashSet};
use std::fmt;

use serde::Deserialize;

use crate::{Error, Result};

const EMBEDDED: &str = include_str!("../../../registry/models.toml");

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Precision {
    Fp32,
    Fp16,
}

impl Precision {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Fp32 => "fp32",
            Self::Fp16 => "fp16",
        }
    }
}

impl fmt::Display for Precision {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// How far a model has been verified (P16). Later variants imply the earlier ones.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Status {
    Downloaded,
    ParamsChecked,
    RuntimeTested,
    QualityEvaluated,
}

impl Status {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Downloaded => "downloaded",
            Self::ParamsChecked => "params-checked",
            Self::RuntimeTested => "runtime-tested",
            Self::QualityEvaluated => "quality-evaluated",
        }
    }
}

impl fmt::Display for Status {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChunkParams {
    pub n_fft: u32,
    pub hop: u32,
    pub dim_t: u32,
    pub num_overlap: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ModelFile {
    pub file: String,
    pub url: String,
    pub size: u64,
    pub sha256: String,
    pub vram_per_chunk_mib: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ModelEntry {
    pub id: String,
    pub arch: String,
    pub preset: String,
    pub stems: Vec<String>,
    pub chunk: ChunkParams,
    pub licence: String,
    pub source: String,
    pub status: Status,
    pub files: BTreeMap<Precision, ModelFile>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Manifest {
    model: Vec<ModelEntry>,
}

#[derive(Debug, Clone)]
pub struct Registry {
    models: Vec<ModelEntry>,
}

impl Registry {
    /// The manifest compiled into the binary.
    pub fn embedded() -> Result<Self> {
        Self::parse(EMBEDDED)
    }

    pub fn parse(manifest: &str) -> Result<Self> {
        let Manifest { model: models } =
            toml::from_str(manifest).map_err(|e| Error::Manifest(e.to_string()))?;
        validate(&models)?;
        Ok(Self { models })
    }

    pub fn models(&self) -> &[ModelEntry] {
        &self.models
    }

    pub fn get(&self, id: &str) -> Result<&ModelEntry> {
        self.models
            .iter()
            .find(|m| m.id == id)
            .ok_or_else(|| Error::UnknownModel(id.to_owned()))
    }

    pub fn by_preset(&self, preset: &str) -> Result<&ModelEntry> {
        self.models
            .iter()
            .find(|m| m.preset == preset)
            .ok_or_else(|| Error::UnknownModel(preset.to_owned()))
    }
}

fn validate(models: &[ModelEntry]) -> Result<()> {
    let mut ids = HashSet::new();
    let mut presets = HashSet::new();
    for m in models {
        if !ids.insert(m.id.as_str()) {
            return Err(Error::Manifest(format!("duplicate model id `{}`", m.id)));
        }
        if !presets.insert(m.preset.as_str()) {
            return Err(Error::Manifest(format!("duplicate preset `{}`", m.preset)));
        }
        if m.files.is_empty() {
            return Err(Error::Manifest(format!("model `{}` has no files", m.id)));
        }
        for (precision, f) in &m.files {
            let hex = f.sha256.len() == 64 && f.sha256.bytes().all(|b| b.is_ascii_hexdigit());
            if !hex {
                return Err(Error::Manifest(format!(
                    "model `{}` {precision}: sha256 must be 64 hex digits",
                    m.id
                )));
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_manifest_parses_with_the_seed_model() {
        let registry = Registry::embedded().unwrap();
        let model = registry.get("mel-roformer-vocals").unwrap();
        assert_eq!(model.preset, "best");
        assert_eq!(model.status, Status::RuntimeTested);
        assert_eq!(model.chunk.dim_t, 1101);
        assert_eq!(model.files[&Precision::Fp16].vram_per_chunk_mib, 6435);
        assert_eq!(registry.by_preset("best").unwrap().id, model.id);
    }

    #[test]
    fn status_levels_are_ordered() {
        assert!(Status::Downloaded < Status::ParamsChecked);
        assert!(Status::RuntimeTested < Status::QualityEvaluated);
    }

    #[test]
    fn unknown_id_and_preset_are_input_errors() {
        let registry = Registry::embedded().unwrap();
        assert_eq!(
            registry.get("nope").unwrap_err().kind(),
            crate::ErrorKind::Input
        );
        assert_eq!(
            registry.by_preset("nope").unwrap_err().kind(),
            crate::ErrorKind::Input
        );
    }

    #[test]
    fn broken_manifests_are_rejected() {
        assert!(Registry::parse("[[model]]\nid = 'x'").is_err());
        let embedded = EMBEDDED.replace(
            "858157e686b5af462309fdd99328513c69c3402866a5672822688426ca079e66",
            "abc",
        );
        assert!(Registry::parse(&embedded).is_err());
        let doubled = format!("{EMBEDDED}\n{EMBEDDED}");
        assert!(Registry::parse(&doubled).is_err());
    }
}
