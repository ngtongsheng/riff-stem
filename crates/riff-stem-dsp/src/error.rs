use thiserror::Error;

pub type Result<T, E = Error> = std::result::Result<T, E>;

#[derive(Debug, Error)]
pub enum Error {
    #[error("invalid parameter: {0}")]
    InvalidParameter(&'static str),
    #[error("window length {got} does not match n_fft {expected}")]
    WindowLength { expected: usize, got: usize },
    #[error("window and hop fail the overlap-add condition: the iSTFT envelope reaches zero")]
    ZeroEnvelope,
    #[error("expected {expected} channels, got {got}")]
    ChannelCount { expected: usize, got: usize },
    #[error("channels differ in length")]
    ChannelLength,
    #[error("input of {len} samples is too short for reflect padding; needs at least {min}")]
    TooShort { len: usize, min: usize },
    #[error("buffer holds {got} values, expected {expected}")]
    BufferLength { expected: usize, got: usize },
    #[error("network returned shape {got:?}, expected {expected:?}")]
    SpecShape {
        expected: [usize; 4],
        got: [usize; 4],
    },
    #[error("network failed")]
    Network(#[source] Box<dyn std::error::Error + Send + Sync>),
    #[error(transparent)]
    Fft(#[from] realfft::FftError),
}
