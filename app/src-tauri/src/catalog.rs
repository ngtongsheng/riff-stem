//! The models the window can choose from: names, stems, size and whether they are on disk.

use std::collections::HashMap;
use std::sync::OnceLock;

use serde::Serialize;
use sstem_core::{DEFAULT_AGGRESSION, DEFAULT_WINDOW};
use sstem_runtime::{
    Cache, ChunkParams, Device, Host, ModelEntry, Precision, Registry, default_precision, models,
};

use crate::model_download::Downloads;
use crate::queue::Queue;

const NAMES: &str = include_str!("../model-names.json");

/// The models drawn on the "Choose a model" board, in its order. They lead their group.
const DRAWN: [&str; 10] = [
    "UVR-MDX-NET-Voc_FT",
    "UVR-MDX-NET-Inst_HQ_5",
    "UVR_MDXNET_KARA_2",
    "Reverb_HQ_By_FoxJoy",
    "kuielab_a_drums",
    "kuielab_a_bass",
    "6_HP-Karaoke-UVR",
    "UVR-De-Echo-Normal",
    "UVR-DeNoise-Lite",
    "17_HP-Wind_Inst-UVR",
];

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CatalogModel {
    pub id: String,
    /// `split.model` and `lastModel` hold this instead of the id for the preset models.
    pub preset: Option<String>,
    pub name: String,
    pub group: Group,
    /// Which settings the model has; `None` for none.
    pub method: Option<Method>,
    pub defaults: MethodDefaults,
    /// In the order of the buttons and lanes.
    pub stems: Vec<Stem>,
    pub sub_line: String,
    pub on_disk: bool,
}

/// In the dialog's order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub enum Group {
    Presets,
    #[serde(rename = "MDX-Net")]
    MdxNet,
    #[serde(rename = "VR")]
    Vr,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Method {
    MdxNet,
    Vr,
}

/// What a method setting that is not set stands for.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct MethodDefaults {
    pub overlap: Option<f64>,
    pub window: Option<u32>,
    pub aggression: Option<i32>,
}

impl MethodDefaults {
    pub fn of(model: &ModelEntry) -> Self {
        match &model.chunk {
            ChunkParams::Mdx(chunk) => Self {
                overlap: Some(chunk.overlap),
                ..Self::default()
            },
            ChunkParams::Vr(_) => Self {
                window: Some(DEFAULT_WINDOW),
                aggression: Some(DEFAULT_AGGRESSION),
                ..Self::default()
            },
            ChunkParams::Roformer(_) => Self::default(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Stem {
    /// What `split.stems` and a done song's `stems` hold.
    pub name: String,
    pub label: String,
}

/// The device `auto` uses here. Asked once, because it runs `nvidia-smi`.
pub fn machine_device(cache: &Cache) -> Device {
    static DEVICE: OnceLock<Device> = OnceLock::new();
    *DEVICE.get_or_init(|| Host::detect().map_or(Device::Cpu, |host| host.probe(cache).auto))
}

/// The file a run on `device` takes: the one asked for or the device's own, else whatever the model has.
pub fn precision_for(model: &ModelEntry, device: Device, asked: Option<Precision>) -> Precision {
    let wanted = asked.unwrap_or_else(|| default_precision(device));
    match model.files.keys().next() {
        Some(&any) if !model.files.contains_key(&wanted) => any,
        _ => wanted,
    }
}

/// Every registry model, grouped and ordered as the dialog shows them. Size and disk state are those of the file
/// this machine would use.
pub fn list(cache: &Cache, registry: &Registry, device: Device) -> Vec<CatalogModel> {
    let names = names();
    let mut catalog: Vec<_> = registry
        .models()
        .iter()
        .zip(models::list(cache, registry))
        .map(|(model, listing)| {
            let precision = precision_for(model, device, None);
            let on_disk = listing
                .files
                .iter()
                .any(|file| file.precision == precision && file.downloaded);
            CatalogModel {
                id: model.id.clone(),
                preset: model.preset.clone(),
                name: name_of(&names, &model.id),
                group: group(model),
                method: method(model),
                defaults: MethodDefaults::of(model),
                stems: stems(&model.stems),
                sub_line: sub_line(&model.stems, model.files[&precision].size),
                on_disk,
            }
        })
        .collect();
    // Stable, so models that are not drawn keep the registry's order.
    catalog.sort_by_key(|model| {
        let drawn = DRAWN.iter().position(|id| *id == model.id);
        (model.group, drawn.unwrap_or(DRAWN.len()))
    });
    catalog
}

/// Deletes a model from disk, unless something needs it.
pub fn remove(
    cache: &Cache,
    registry: &Registry,
    queue: &Queue,
    downloads: &Downloads,
    id: &str,
) -> Result<(), String> {
    let model = registry.get(id).map_err(|e| e.to_string())?;
    // The queue holds a preset or an id.
    let is_this = |choice: &str| registry.find(choice).is_ok_and(|m| m.id == model.id);
    let (selected, running) = queue.models_in_use();
    let refusal = if running.is_some_and(|choice| is_this(&choice)) {
        Some("is splitting songs")
    } else if is_this(&selected) {
        Some("is the selected model")
    } else if downloads.is_pending(&model.id) {
        Some("is still downloading")
    } else {
        None
    };
    if let Some(refusal) = refusal {
        return Err(format!("{} {refusal}", name_of(&names(), &model.id)));
    }
    models::rm(cache, registry, &model.id).map_err(|e| e.to_string())
}

fn names() -> HashMap<String, String> {
    // Compiled in, and the tests read it.
    serde_json::from_str(NAMES).expect("model-names.json is an object of strings")
}

fn name_of(names: &HashMap<String, String>, id: &str) -> String {
    names.get(id).map_or(id, String::as_str).to_owned()
}

fn group(model: &ModelEntry) -> Group {
    match model.chunk {
        _ if model.preset.is_some() => Group::Presets,
        ChunkParams::Vr(_) => Group::Vr,
        ChunkParams::Mdx(_) | ChunkParams::Roformer(_) => Group::MdxNet,
    }
}

fn method(model: &ModelEntry) -> Option<Method> {
    match model.chunk {
        ChunkParams::Mdx(_) => Some(Method::MdxNet),
        ChunkParams::Vr(_) => Some(Method::Vr),
        ChunkParams::Roformer(_) => None,
    }
}

/// A vocal model's pair reads "Vocals" then "Backing"; other stems keep the model's order and names.
fn stems(raw: &[String]) -> Vec<Stem> {
    let stem = |name: &str, label: String| Stem {
        name: name.to_owned(),
        label,
    };
    let has = |name: &str| raw.iter().any(|s| s == name);
    if raw.len() == 2 && has("vocals") && has("instrumental") {
        return vec![
            stem("vocals", "Vocals".to_owned()),
            stem("instrumental", "Backing".to_owned()),
        ];
    }
    raw.iter().map(|name| stem(name, readable(name))).collect()
}

/// "no_echo" as "No echo".
fn readable(text: &str) -> String {
    let spaced = text.replace('_', " ");
    let mut rest = spaced.chars();
    rest.next()
        .map(|first| first.to_uppercase().chain(rest).collect())
        .unwrap_or_default()
}

fn sub_line(stems: &[String], bytes: u64) -> String {
    let megabytes = (bytes + 500_000) / 1_000_000;
    format!("{} · {megabytes} MB", readable(&stems.join(", ")))
}
