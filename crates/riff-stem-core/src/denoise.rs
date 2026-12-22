//! UVR's MDX-Net "denoise": the network also runs on the negated spectrogram and only the odd part of the two
//! outputs is kept, which cancels whatever the network adds regardless of the input's sign.

use riff_stem_dsp::SpecChunk;
use riff_stem_runtime::EngineError;

use crate::pipeline::Network;

pub(crate) struct Denoise(pub(crate) Box<dyn Network>);

impl Network for Denoise {
    fn run(&mut self, batch: &SpecChunk) -> Result<SpecChunk, EngineError> {
        let negated = batch.as_slice().iter().map(|x| -x).collect();
        let negated =
            SpecChunk::from_vec(batch.shape(), negated).expect("negation keeps the element count");
        // One after the other, so the batch size planned for one run still fits.
        let negative = self.0.run(&negated)?;
        let mut out = self.0.run(batch)?;
        for (x, n) in out.as_mut_slice().iter_mut().zip(negative.as_slice()) {
            *x = 0.5 * *x - 0.5 * n;
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Odd part `2x`, even part `x * x + 1`.
    struct Lopsided;

    impl Network for Lopsided {
        fn run(&mut self, batch: &SpecChunk) -> Result<SpecChunk, EngineError> {
            let mut out = batch.clone();
            out.as_mut_slice()
                .iter_mut()
                .for_each(|x| *x = *x * *x + 2.0 * *x + 1.0);
            Ok(out)
        }
    }

    #[test]
    fn keeps_only_the_odd_part_of_the_network() {
        let input = vec![0.5, -1.0, 2.0, 0.0];
        let batch = SpecChunk::from_vec([2, 1, 1, 2], input.clone()).unwrap();
        let out = Denoise(Box::new(Lopsided)).run(&batch).unwrap();
        let odd: Vec<f32> = input.iter().map(|x| 2.0 * x).collect();
        assert_eq!(out.shape(), batch.shape());
        assert_eq!(out.as_slice(), odd);
    }
}
