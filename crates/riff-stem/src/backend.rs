//! The one seam (D1): loading a separator and opening a URL source. Tests swap in a fake network and source.

use std::io::Read;
use std::path::Path;

use riff_stem_core::{Options, Separator};
use riff_stem_runtime::{Cache, Event, SourceMeta, YtDlp};

/// A resolved audio downloader, opened once per URL.
pub trait UrlSource {
    fn open(
        &self,
        url: &str,
        events: &mut dyn FnMut(Event),
    ) -> riff_stem_runtime::Result<(SourceMeta, Box<dyn Read>)>;
}

impl UrlSource for YtDlp {
    fn open(
        &self,
        url: &str,
        events: &mut dyn FnMut(Event),
    ) -> riff_stem_runtime::Result<(SourceMeta, Box<dyn Read>)> {
        let (meta, stream) = YtDlp::open(self, url, events)?;
        Ok((meta, Box::new(stream)))
    }
}

pub trait Backend {
    /// Loads the model `options` names; `events` gets downloads, queueing and fallbacks.
    fn load(
        &self,
        options: &Options,
        events: &mut dyn FnMut(Event),
    ) -> riff_stem_core::Result<Separator>;

    /// Resolves yt-dlp; `yt_dlp` is the `--yt-dlp` override. Called once per run, on the first URL.
    fn url_source(
        &self,
        yt_dlp: Option<&Path>,
        events: &mut dyn FnMut(Event),
    ) -> riff_stem_runtime::Result<Box<dyn UrlSource>>;
}

/// ONNX Runtime models and the real yt-dlp.
pub struct RealBackend;

impl Backend for RealBackend {
    fn load(
        &self,
        options: &Options,
        events: &mut dyn FnMut(Event),
    ) -> riff_stem_core::Result<Separator> {
        Separator::load(options, events)
    }

    fn url_source(
        &self,
        yt_dlp: Option<&Path>,
        events: &mut dyn FnMut(Event),
    ) -> riff_stem_runtime::Result<Box<dyn UrlSource>> {
        let tool = YtDlp::resolve(&Cache::from_env()?, yt_dlp, events)?;
        Ok(Box::new(tool))
    }
}
