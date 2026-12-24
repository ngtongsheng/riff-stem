//! The choices on the split settings card, as the window sends them and `app.json` keeps them.

use serde::{Deserialize, Serialize};
use sstem_batch::{DeviceChoice, PrecisionChoice};
use sstem_core::Options;
use sstem_core::audio::Format;
use sstem_runtime::{ModelEntry, Registry};

use crate::catalog::MethodDefaults;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct SplitSettings {
    /// A preset or a model id.
    pub model: String,
    /// The model's stem names to keep; `None` keeps all. In the method settings `None` is the model's default.
    pub stems: Option<Vec<String>>,
    /// "Keep original levels".
    pub no_normalize: bool,
    /// Split only 30 s from the middle.
    pub sample: bool,
    pub overlap: Option<f64>,
    pub denoise: bool,
    pub window: Option<u32>,
    pub aggression: Option<i32>,
    pub tta: bool,
    pub post_process: bool,
    pub device: DeviceChoice,
    pub precision: PrecisionChoice,
}

impl Default for SplitSettings {
    fn default() -> Self {
        Self {
            model: "best".to_owned(),
            stems: None,
            no_normalize: true,
            sample: false,
            overlap: None,
            denoise: false,
            window: None,
            aggression: None,
            tta: false,
            post_process: false,
            device: DeviceChoice::Auto,
            precision: PrecisionChoice::Auto,
        }
    }
}

impl SplitSettings {
    /// Splitting always writes FLAC; export converts.
    pub fn options(&self) -> Options {
        Options {
            model: self.model.clone(),
            device: self.device.into(),
            precision: self.precision.precision(),
            stems: self.stems.clone(),
            overlap: self.overlap,
            denoise: self.denoise,
            window: self.window,
            aggression: self.aggression,
            tta: self.tta,
            post_process: self.post_process,
            no_normalize: self.no_normalize,
            format: Format::Flac,
            ..Options::default()
        }
    }

    /// The model, when it exists and can run with these choices.
    pub fn check(&self) -> Result<ModelEntry, String> {
        let registry = Registry::embedded().map_err(|e| e.to_string())?;
        let model = registry.find(&self.model).map_err(|e| e.to_string())?;
        self.options().check(model).map_err(|e| e.to_string())?;
        Ok(model.clone())
    }

    /// Choices that equal the model's defaults become "not set", so sidecars match the CLI's.
    pub fn unset_defaults(&mut self, model: &ModelEntry) {
        let defaults = MethodDefaults::of(model);
        self.overlap = self.overlap.filter(|&v| Some(v) != defaults.overlap);
        self.window = self.window.filter(|&v| Some(v) != defaults.window);
        self.aggression = self.aggression.filter(|&v| Some(v) != defaults.aggression);
        self.stems = self
            .stems
            .take()
            .filter(|kept| !model.stems.iter().all(|stem| kept.contains(stem)));
    }
}
