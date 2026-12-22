//! Band DSP and mask steps of UVR's VR Architecture models: stereo audio to the combined multi-band spectrogram the
//! network reads, and back.
//!
//! The maths comes from audio-separator 0.49.1 (MIT licence): `uvr_lib_v5/spec_utils.py` and
//! `architectures/vr_separator.py`. All band resampling is polyphase, which audio-separator itself uses on Apple
//! silicon. Goldens: `tools/reference/goldens_vr.py`.

mod bands;
mod layout;
mod mask;
mod resample;
mod spectrogram;
mod stft;
mod windows;

pub use bands::{StereoWave, VrBands};
pub use layout::{Band, ChannelMix, Fade, Layout};
pub use mask::Mask;
pub use resample::resample;
pub use spectrogram::Spectrogram;
pub use windows::WindowPlan;
