//! The one seam (D1): loading a separator and opening a URL source. Tests swap in a fake network and source.

use std::io::Read;
use std::path::Path;

use riff_stem_core::{Options, Separator};
use riff_stem_runtime::{Cache, Event, SourceMeta, YtDlp};

pub trait Backend {
    /// Loads the model `options` names; `events` gets downloads, queueing and fallbacks.
    fn load(
        &self,
        options: &Options,
        events: &mut dyn FnMut(Event),
    ) -> riff_stem_core::Result<Separator>;

    /// Resolves yt-dlp (`yt_dlp` is the `--yt-dlp` override) and starts streaming `url`'s audio.
    fn open_url(
        &self,
        cache: &Cache,
        yt_dlp: Option<&Path>,
        url: &str,
        events: &mut dyn FnMut(Event),
    ) -> riff_stem_runtime::Result<(SourceMeta, Box<dyn Read>)>;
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

    fn open_url(
        &self,
        cache: &Cache,
        yt_dlp: Option<&Path>,
        url: &str,
        events: &mut dyn FnMut(Event),
    ) -> riff_stem_runtime::Result<(SourceMeta, Box<dyn Read>)> {
        let tool = YtDlp::resolve(cache, yt_dlp, events)?;
        let (meta, stream) = tool.open(url, events)?;
        Ok((meta, Box::new(stream)))
    }
}
