//! The one seam (D1): loading a separator and opening a URL source. Tests swap in fakes.

use std::io::Read;
use std::path::Path;

use sstem_core::{Options, Separator};
use sstem_runtime::{Cache, Event, SourceMeta, YtDlp};

/// A resolved audio downloader, opened once per URL.
pub trait UrlSource {
    fn open(
        &self,
        url: &str,
        events: &mut dyn FnMut(Event),
    ) -> sstem_runtime::Result<(SourceMeta, Box<dyn Read>)>;
}

impl UrlSource for YtDlp {
    fn open(
        &self,
        url: &str,
        events: &mut dyn FnMut(Event),
    ) -> sstem_runtime::Result<(SourceMeta, Box<dyn Read>)> {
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
    ) -> sstem_core::Result<Separator>;

    /// Resolves yt-dlp; `yt_dlp` replaces the managed one, kept in `cache` (`None`: `Cache::from_env()`). Called once
    /// per batch, on the first URL.
    fn url_source(
        &self,
        yt_dlp: Option<&Path>,
        cache: Option<&Cache>,
        events: &mut dyn FnMut(Event),
    ) -> sstem_runtime::Result<Box<dyn UrlSource>>;
}

/// ONNX Runtime models and the real yt-dlp.
pub struct RealBackend;

impl Backend for RealBackend {
    fn load(
        &self,
        options: &Options,
        events: &mut dyn FnMut(Event),
    ) -> sstem_core::Result<Separator> {
        Separator::load(options, events)
    }

    fn url_source(
        &self,
        yt_dlp: Option<&Path>,
        cache: Option<&Cache>,
        events: &mut dyn FnMut(Event),
    ) -> sstem_runtime::Result<Box<dyn UrlSource>> {
        let cache = cache.cloned().map_or_else(Cache::from_env, Ok)?;
        let tool = YtDlp::resolve(&cache, yt_dlp, events)?;
        Ok(Box::new(tool))
    }
}
