//! What a run needs from outside: the batch's models and URL sources, and Ctrl+C. Tests swap in fakes.

use std::path::Path;

use sstem_batch::UrlSource;
use sstem_core::{CancellationToken, Options, Separator};
use sstem_runtime::{Cache, Event};

use crate::interrupt;

pub trait Backend {
    /// Called once, when a separation run starts, with the token that stops it. The default never cancels.
    fn watch_interrupt(&self, _cancel: &CancellationToken) {}

    /// See [`sstem_batch::Backend::load`].
    fn load(
        &self,
        options: &Options,
        events: &mut dyn FnMut(Event),
    ) -> sstem_core::Result<Separator>;

    /// See [`sstem_batch::Backend::url_source`].
    fn url_source(
        &self,
        yt_dlp: Option<&Path>,
        cache: Option<&Cache>,
        events: &mut dyn FnMut(Event),
    ) -> sstem_runtime::Result<Box<dyn UrlSource>>;
}

impl sstem_batch::Backend for &dyn Backend {
    fn load(
        &self,
        options: &Options,
        events: &mut dyn FnMut(Event),
    ) -> sstem_core::Result<Separator> {
        Backend::load(*self, options, events)
    }

    fn url_source(
        &self,
        yt_dlp: Option<&Path>,
        cache: Option<&Cache>,
        events: &mut dyn FnMut(Event),
    ) -> sstem_runtime::Result<Box<dyn UrlSource>> {
        Backend::url_source(*self, yt_dlp, cache, events)
    }
}

/// The real models and yt-dlp, and the process's Ctrl+C.
pub struct RealBackend;

impl Backend for RealBackend {
    fn watch_interrupt(&self, cancel: &CancellationToken) {
        interrupt::cancel_on_ctrl_c(cancel.clone());
    }

    fn load(
        &self,
        options: &Options,
        events: &mut dyn FnMut(Event),
    ) -> sstem_core::Result<Separator> {
        sstem_batch::Backend::load(&sstem_batch::RealBackend, options, events)
    }

    fn url_source(
        &self,
        yt_dlp: Option<&Path>,
        cache: Option<&Cache>,
        events: &mut dyn FnMut(Event),
    ) -> sstem_runtime::Result<Box<dyn UrlSource>> {
        sstem_batch::Backend::url_source(&sstem_batch::RealBackend, yt_dlp, cache, events)
    }
}
