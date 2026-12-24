//! Splits inputs one by one through one lazily loaded model, for the `sstem` CLI and the desktop app.
//!
//! Create a [`Batch`] per run and call [`Batch::separate`] per input. [`settings`] holds the saved choices a run
//! starts from.

mod backend;
mod batch;
mod choices;
mod error;
pub mod json_file;
mod progress;
pub mod sanitize;
pub mod settings;
mod sidecar;

pub use backend::{Backend, RealBackend, UrlSource};
pub use batch::{Batch, Event, Input, Run, Separated, StemFile, Target, Track};
pub use choices::{DeviceChoice, FormatChoice, PrecisionChoice};
pub use error::{Error, ErrorKind, Result};
pub use sidecar::recorded_input;
