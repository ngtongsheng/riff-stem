use std::collections::{BTreeMap, HashSet};
use std::fmt;

use serde::Deserialize;

use crate::vr_layout::VrChunk;
use crate::{Error, Result};

const MODELS: &str = include_str!("../registry/models.toml");
const UVR_MODELS: &str = include_str!("../registry/uvr-models.toml");
const UVR_UNSUPPORTED: &str = include_str!("../registry/uvr-unsupported.toml");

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

/// Chunking parameters of the Roformer family (D7).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RoformerChunk {
    pub n_fft: u32,
    pub hop: u32,
    pub dim_t: u32,
    pub num_overlap: u32,
}

/// Chunking parameters of an MDX-Net model (D7): the STFT shape, the frequency bins the model keeps (`dim_f`),
/// the chunk overlap fraction, and the gain applied to the vocals before they are subtracted from the mix.
#[derive(Debug, Clone, PartialEq)]
pub struct MdxChunk {
    pub n_fft: u32,
    pub hop: u32,
    pub dim_f: u32,
    pub dim_t: u32,
    pub overlap: f64,
    pub compensate: f64,
}

/// Chunk parameters, shaped by the model's `arch`. A field that does not belong to the arch is a manifest error.
#[derive(Debug, Clone, PartialEq)]
pub enum ChunkParams {
    Roformer(RoformerChunk),
    Mdx(MdxChunk),
    Vr(VrChunk),
}

/// The union of every arch's fields, as written in `[model.chunk]`; `ChunkParams::from_raw` picks the arch's set.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawChunk {
    n_fft: Option<u32>,
    hop: Option<u32>,
    dim_f: Option<u32>,
    dim_t: Option<u32>,
    num_overlap: Option<u32>,
    overlap: Option<f64>,
    compensate: Option<f64>,
    layout: Option<String>,
    arch_size: Option<u32>,
    nout: Option<u32>,
    nout_lstm: Option<u32>,
}

impl ChunkParams {
    fn from_raw(arch: &str, raw: RawChunk) -> std::result::Result<Self, String> {
        let RawChunk {
            n_fft,
            hop,
            dim_f,
            dim_t,
            num_overlap,
            overlap,
            compensate,
            layout,
            arch_size,
            nout,
            nout_lstm,
        } = raw;
        if arch != "vr" {
            reject(
                arch,
                &[
                    ("layout", layout.is_some()),
                    ("arch_size", arch_size.is_some()),
                    ("nout", nout.is_some()),
                    ("nout_lstm", nout_lstm.is_some()),
                ],
            )?;
        }
        match arch {
            "mel-band-roformer" => {
                reject(
                    arch,
                    &[("dim_f", dim_f.is_some()), ("overlap", overlap.is_some())],
                )?;
                reject(arch, &[("compensate", compensate.is_some())])?;
                Ok(Self::Roformer(RoformerChunk {
                    n_fft: need(arch, "n_fft", n_fft)?,
                    hop: need(arch, "hop", hop)?,
                    dim_t: need(arch, "dim_t", dim_t)?,
                    num_overlap: need(arch, "num_overlap", num_overlap)?,
                }))
            }
            "mdx-net" => {
                reject(arch, &[("num_overlap", num_overlap.is_some())])?;
                Ok(Self::Mdx(MdxChunk {
                    n_fft: need(arch, "n_fft", n_fft)?,
                    hop: need(arch, "hop", hop)?,
                    dim_f: need(arch, "dim_f", dim_f)?,
                    dim_t: need(arch, "dim_t", dim_t)?,
                    overlap: need(arch, "overlap", overlap)?,
                    compensate: need(arch, "compensate", compensate)?,
                }))
            }
            "vr" => {
                reject(
                    arch,
                    &[
                        ("n_fft", n_fft.is_some()),
                        ("hop", hop.is_some()),
                        ("dim_f", dim_f.is_some()),
                        ("dim_t", dim_t.is_some()),
                        ("num_overlap", num_overlap.is_some()),
                        ("overlap", overlap.is_some()),
                        ("compensate", compensate.is_some()),
                    ],
                )?;
                VrChunk::new(
                    &need(arch, "layout", layout)?,
                    need(arch, "arch_size", arch_size)?,
                    nout,
                    nout_lstm,
                )
                .map(Self::Vr)
            }
            other => Err(format!("unknown arch `{other}`")),
        }
    }
}

fn need<T>(arch: &str, field: &str, value: Option<T>) -> std::result::Result<T, String> {
    value.ok_or_else(|| format!("arch `{arch}` needs chunk field `{field}`"))
}

fn reject(arch: &str, fields: &[(&str, bool)]) -> std::result::Result<(), String> {
    match fields.iter().find(|(_, present)| *present) {
        Some((field, _)) => Err(format!("arch `{arch}` has no chunk field `{field}`")),
        None => Ok(()),
    }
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

/// Measured separation quality (D7). Required once a model is `quality-evaluated`.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Quality {
    pub dataset: String,
    pub metric: String,
    pub precision: Precision,
    pub vocals_db: Option<f64>,
    pub instrumental_db: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(try_from = "RawEntry")]
pub struct ModelEntry {
    pub id: String,
    /// Display name; only UVR entries have one.
    pub name: Option<String>,
    pub arch: String,
    /// Only the preset models have one.
    pub preset: Option<String>,
    pub stems: Vec<String>,
    pub chunk: ChunkParams,
    pub licence: String,
    pub source: String,
    pub status: Status,
    pub quality: Option<Quality>,
    pub files: BTreeMap<Precision, ModelFile>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawEntry {
    id: String,
    name: Option<String>,
    arch: String,
    preset: Option<String>,
    stems: Vec<String>,
    chunk: RawChunk,
    licence: String,
    source: String,
    status: Status,
    quality: Option<Quality>,
    files: BTreeMap<Precision, ModelFile>,
}

impl TryFrom<RawEntry> for ModelEntry {
    type Error = String;

    fn try_from(raw: RawEntry) -> std::result::Result<Self, String> {
        let chunk = ChunkParams::from_raw(&raw.arch, raw.chunk)
            .map_err(|reason| format!("model `{}`: {reason}", raw.id))?;
        Ok(Self {
            id: raw.id,
            name: raw.name,
            arch: raw.arch,
            preset: raw.preset,
            stems: raw.stems,
            chunk,
            licence: raw.licence,
            source: raw.source,
            status: raw.status,
            quality: raw.quality,
            files: raw.files,
        })
    }
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Manifest {
    model: Vec<ModelEntry>,
}

/// A UVR model the catalog knows about and cannot run yet.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UnsupportedModel {
    pub id: String,
    pub name: String,
    pub arch: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct UnsupportedManifest {
    model: Vec<UnsupportedModel>,
}

#[derive(Debug, Clone)]
pub struct Registry {
    models: Vec<ModelEntry>,
    unsupported: Vec<UnsupportedModel>,
}

impl Registry {
    /// The manifests compiled into the binary.
    pub fn embedded() -> Result<Self> {
        // Arrays of tables concatenate, so both files parse as one manifest.
        let mut registry = Self::parse(&[MODELS, UVR_MODELS].join("\n"))?;
        let UnsupportedManifest { model } =
            toml::from_str(UVR_UNSUPPORTED).map_err(|e| Error::Manifest(e.to_string()))?;
        registry.unsupported = model;
        Ok(registry)
    }

    pub fn parse(manifest: &str) -> Result<Self> {
        let Manifest { model: models } =
            toml::from_str(manifest).map_err(|e| Error::Manifest(e.to_string()))?;
        validate(&models)?;
        Ok(Self {
            models,
            unsupported: Vec::new(),
        })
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
            .find(|m| m.preset.as_deref() == Some(preset))
            .ok_or_else(|| Error::UnknownModel(preset.to_owned()))
    }

    /// The runnable model a preset name or id refers to.
    pub fn find(&self, preset_or_id: &str) -> Result<&ModelEntry> {
        self.by_preset(preset_or_id)
            .or_else(|_| self.get(preset_or_id))
            .map_err(
                |unknown| match self.unsupported.iter().find(|m| m.id == preset_or_id) {
                    Some(m) => Error::UnsupportedModel {
                        id: m.id.clone(),
                        arch: m.arch.clone(),
                    },
                    None => unknown,
                },
            )
    }

    pub fn unsupported(&self) -> &[UnsupportedModel] {
        &self.unsupported
    }
}

fn validate(models: &[ModelEntry]) -> Result<()> {
    let mut ids = HashSet::new();
    let mut presets = HashSet::new();
    for m in models {
        if !ids.insert(m.id.as_str()) {
            return Err(Error::Manifest(format!("duplicate model id `{}`", m.id)));
        }
        if let Some(preset) = &m.preset
            && !presets.insert(preset.as_str())
        {
            return Err(Error::Manifest(format!("duplicate preset `{preset}`")));
        }
        if m.status == Status::QualityEvaluated && m.quality.is_none() {
            return Err(Error::Manifest(format!(
                "model `{}` is quality-evaluated but has no [model.quality]",
                m.id
            )));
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
    use crate::ConvertChannels;

    #[test]
    fn embedded_manifest_parses_with_the_seed_model() {
        let registry = Registry::embedded().unwrap();
        let model = registry.get("mel-roformer-vocals").unwrap();
        assert_eq!(model.preset.as_deref(), Some("best"));
        assert_eq!(model.status, Status::QualityEvaluated);
        let ChunkParams::Roformer(chunk) = &model.chunk else {
            panic!("expected Roformer chunk params");
        };
        assert_eq!(
            (chunk.n_fft, chunk.hop, chunk.dim_t, chunk.num_overlap),
            (2048, 441, 1101, 1)
        );
        assert_eq!(model.files[&Precision::Fp16].vram_per_chunk_mib, 6435);
        assert_eq!(registry.by_preset("best").unwrap().id, model.id);
    }

    #[test]
    fn embedded_registry_holds_the_presets_and_the_uvr_models() {
        let registry = Registry::embedded().unwrap();
        let ids: HashSet<_> = registry.models().iter().map(|m| &m.id).collect();
        assert_eq!((registry.models().len(), ids.len()), (58, 58));
        assert!(registry.unsupported().iter().all(|m| !ids.contains(&m.id)));
    }

    #[test]
    fn find_takes_a_preset_or_an_id() {
        let registry = Registry::embedded().unwrap();
        assert_eq!(registry.find("best").unwrap().id, "mel-roformer-vocals");
        let uvr = registry.find("UVR-MDX-NET-Inst_HQ_1").unwrap();
        assert_eq!(uvr.name.as_deref(), Some("UVR-MDX-NET Inst HQ 1"));
        assert_eq!(uvr.preset, None);
    }

    #[test]
    fn find_tells_an_unsupported_model_from_an_unknown_one() {
        let registry = Registry::embedded().unwrap();
        let unknown = registry.find("nope").unwrap_err();
        assert!(matches!(unknown, Error::UnknownModel(_)), "{unknown}");
        assert_eq!(registry.find("1_HP-UVR").unwrap().arch, "vr");
        let unsupported = registry.find("vr.vr6-bass-drypaint").unwrap_err();
        assert_eq!(unsupported.kind(), crate::ErrorKind::Input);
        assert_eq!(
            unsupported.to_string(),
            "model vr.vr6-bass-drypaint (VR) is not supported yet"
        );
    }

    fn vr_chunk(registry: &Registry, id: &str) -> VrChunk {
        match &registry.get(id).unwrap().chunk {
            ChunkParams::Vr(chunk) => chunk.clone(),
            other => panic!("expected VR chunk params, got {other:?}"),
        }
    }

    #[test]
    fn a_v5_1_model_carries_its_network_sizes_and_layout() {
        let registry = Registry::embedded().unwrap();
        let chunk = vr_chunk(&registry, "UVR-BVE-4B_SN-44100-1");
        assert_eq!(
            (chunk.arch_size, chunk.nout, chunk.nout_lstm, chunk.v5_1),
            (218409, Some(64), Some(128), true)
        );
        assert_eq!(chunk.layout.name, "4band_v3_sn");
        assert_eq!((chunk.layout.bins, chunk.layout.bands.len()), (672, 4));
        assert_eq!(
            chunk.layout.bands[3].convert_channels,
            Some(ConvertChannels::StereoN)
        );
        // v5.1 by network size alone.
        assert!(vr_chunk(&registry, "17_HP-Wind_Inst-UVR").v5_1);
    }

    #[test]
    fn a_one_band_layout_has_no_filters() {
        let registry = Registry::embedded().unwrap();
        let chunk = vr_chunk(&registry, "MGM_LOWEND_B_v4");
        assert!(!chunk.v5_1);
        assert_eq!((chunk.layout.sr, chunk.layout.bins), (33075, 1024));
        let [band] = chunk.layout.bands.as_slice() else {
            panic!("expected one band");
        };
        assert_eq!((band.hl, band.n_fft, band.crop_stop), (384, 2048, 1024));
        assert_eq!((band.hpf_start, band.lpf_start), (None, None));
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

    fn manifest_with(arch: &str, chunk: &str) -> String {
        MODELS
            .replace(
                "arch = \"mel-band-roformer\"",
                &format!("arch = \"{arch}\""),
            )
            .replace(
                "n_fft = 2048\nhop = 441\ndim_t = 1101\nnum_overlap = 1",
                chunk,
            )
    }

    #[test]
    fn mdx_entry_carries_its_own_chunk_fields() {
        let manifest = manifest_with(
            "mdx-net",
            "n_fft = 7680\nhop = 1024\ndim_f = 3072\ndim_t = 256\noverlap = 0.25\ncompensate = 1.021",
        );
        let registry = Registry::parse(&manifest).unwrap();
        let ChunkParams::Mdx(chunk) = &registry.models()[0].chunk else {
            panic!("expected MDX chunk params");
        };
        assert_eq!(
            (chunk.n_fft, chunk.hop, chunk.dim_f, chunk.dim_t),
            (7680, 1024, 3072, 256)
        );
        assert_eq!((chunk.overlap, chunk.compensate), (0.25, 1.021));
    }

    #[test]
    fn chunk_fields_must_match_the_arch() {
        let roformer = "n_fft = 2048\nhop = 441\ndim_t = 1101\nnum_overlap = 1";
        let mdx = "n_fft = 7680\nhop = 1024\ndim_f = 3072\ndim_t = 256\noverlap = 0.25\ncompensate = 1.021";
        // MDX fields on a Roformer arch, Roformer fields on an MDX arch.
        for (arch, chunk) in [
            ("mel-band-roformer", format!("{roformer}\ndim_f = 3072")),
            ("mel-band-roformer", format!("{roformer}\ncompensate = 1.0")),
            ("mdx-net", format!("{mdx}\nnum_overlap = 1")),
            // Missing field for the arch.
            (
                "mel-band-roformer",
                "n_fft = 2048\nhop = 441\ndim_t = 1101".to_owned(),
            ),
            (
                "mdx-net",
                "n_fft = 7680\nhop = 1024\ndim_t = 256".to_owned(),
            ),
            // VR fields on another arch.
            ("mdx-net", format!("{mdx}\nnout = 16")),
            // A VR entry with a missing or foreign field, or an unknown layout.
            ("vr", "arch_size = 31191".to_owned()),
            (
                "vr",
                "layout = \"4band_v3\"\narch_size = 31191\nhop = 1".to_owned(),
            ),
            ("vr", "layout = \"nope\"\narch_size = 31191".to_owned()),
            // Field no arch knows.
            ("mel-band-roformer", format!("{roformer}\nbogus = 1")),
        ] {
            let err = Registry::parse(&manifest_with(arch, &chunk)).unwrap_err();
            assert!(matches!(err, Error::Manifest(_)), "{arch}: {chunk}");
        }
    }

    #[test]
    fn unknown_arch_is_rejected() {
        let manifest = manifest_with(
            "no-such-arch",
            "n_fft = 1\nhop = 1\ndim_t = 1\nnum_overlap = 1",
        );
        let Error::Manifest(reason) = Registry::parse(&manifest).unwrap_err() else {
            panic!("expected a manifest error");
        };
        assert!(reason.contains("unknown arch"), "{reason}");
    }

    /// The `best` entry alone, with the given status and text inserted before its files.
    fn manifest_with_quality(status: &str, quality: &str) -> String {
        let second = MODELS.rfind("[[model]]").unwrap();
        let best = &MODELS[..second];
        let start = best.find("[model.quality]").unwrap();
        let end = best.find("[model.chunk]").unwrap();
        format!("{}{}", &best[..start], &best[end..])
            .replace("quality-evaluated\"", &format!("{status}\""))
            .replacen(
                "[model.files.fp32]",
                &format!("{quality}\n[model.files.fp32]"),
                1,
            )
    }

    const QUALITY: &str = "[model.quality]\ndataset = \"musdb18hq-test\"\nmetric = \"usdr-median\"\nprecision = \"fp16\"\nvocals_db = 10.5\n";

    #[test]
    fn quality_table_is_optional() {
        let without = Registry::parse(&manifest_with_quality("runtime-tested", "")).unwrap();
        assert_eq!(without.models()[0].quality, None);

        let with = Registry::parse(&manifest_with_quality("quality-evaluated", QUALITY)).unwrap();
        assert_eq!(
            with.models()[0].quality,
            Some(Quality {
                dataset: "musdb18hq-test".to_owned(),
                metric: "usdr-median".to_owned(),
                precision: Precision::Fp16,
                vocals_db: Some(10.5),
                instrumental_db: None,
            })
        );
    }

    #[test]
    fn quality_evaluated_without_a_quality_table_is_rejected() {
        let manifest = manifest_with_quality("quality-evaluated", "");
        let Error::Manifest(reason) = Registry::parse(&manifest).unwrap_err() else {
            panic!("expected a manifest error");
        };
        assert!(reason.contains("no [model.quality]"), "{reason}");
    }

    #[test]
    fn broken_manifests_are_rejected() {
        assert!(Registry::parse("[[model]]\nid = 'x'").is_err());
        let embedded = MODELS.replace(
            "858157e686b5af462309fdd99328513c69c3402866a5672822688426ca079e66",
            "abc",
        );
        assert!(Registry::parse(&embedded).is_err());
        let doubled = format!("{MODELS}\n{MODELS}");
        assert!(Registry::parse(&doubled).is_err());
    }
}
