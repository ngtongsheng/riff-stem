//! Which devices to try, in order (P11), and how many chunks fit in one batch (D8).

use crate::Device;
use crate::registry::Precision;

/// Window at which the registry's VRAM per chunk of a VR model was measured (D9).
const MEASURED_WINDOW: u32 = 320;

/// Head-room kept free on the GPU for ONNX Runtime and the display (D8).
pub const MARGIN_MIB: u64 = 1024;

/// What the caller asked for: `Auto` falls back along the chain, `Forced` fails instead (P11).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeviceRequest {
    Auto,
    Forced(Device),
}

/// `auto` order for this OS. DirectML is left out until a matching ONNX Runtime build exists (L3 #03).
#[cfg(target_os = "macos")]
const AUTO: &[Device] = &[Device::CoreMl, Device::Cpu];
#[cfg(any(windows, target_os = "linux"))]
const AUTO: &[Device] = &[Device::Cuda, Device::Cpu];
#[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
const AUTO: &[Device] = &[Device::Cpu];

pub fn chain(request: DeviceRequest) -> Vec<Device> {
    match request {
        DeviceRequest::Auto => AUTO.to_vec(),
        DeviceRequest::Forced(device) => vec![device],
    }
}

/// fp16 on GPUs, fp32 on the CPU (P7).
pub fn default_precision(device: Device) -> Precision {
    match device {
        Device::Cpu => Precision::Fp32,
        Device::Cuda | Device::DirectMl | Device::CoreMl => Precision::Fp16,
    }
}

/// The CUDA arena cap for a card with `free_mib` free: everything but the head-room, so an oversized batch fails in
/// the allocator instead of exhausting the card. `None` when nothing would be left.
pub fn arena_limit_mib(free_mib: u64) -> Option<u64> {
    Some(free_mib.saturating_sub(MARGIN_MIB)).filter(|&limit| limit > 0)
}

/// Chunks per batch on CUDA: `floor((min(free, cap) - margin) / per_chunk)`, at least 1 (D8).
pub fn batch_size(free_mib: u64, max_memory_mib: Option<u64>, per_chunk_mib: u32) -> usize {
    let budget = max_memory_mib.map_or(free_mib, |cap| cap.min(free_mib));
    let chunks = budget.saturating_sub(MARGIN_MIB) / u64::from(per_chunk_mib.max(1));
    usize::try_from(chunks).unwrap_or(usize::MAX).max(1)
}

/// VRAM one chunk of a VR model takes at `window` frames, which grows with the window (D9).
pub fn window_vram_mib(per_chunk_mib: u32, window: u32) -> u32 {
    let scaled = (u64::from(per_chunk_mib) * u64::from(window)).div_ceil(MEASURED_WINDOW.into());
    u32::try_from(scaled).unwrap_or(u32::MAX)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn auto_ends_on_the_cpu_and_forced_is_alone() {
        let auto = chain(DeviceRequest::Auto);
        assert_eq!(auto.last(), Some(&Device::Cpu));
        assert!(!auto.contains(&Device::DirectMl));
        #[cfg(any(windows, target_os = "linux"))]
        assert_eq!(auto, [Device::Cuda, Device::Cpu]);
        #[cfg(target_os = "macos")]
        assert_eq!(auto, [Device::CoreMl, Device::Cpu]);
        assert_eq!(chain(DeviceRequest::Forced(Device::Cuda)), [Device::Cuda]);
    }

    #[test]
    fn gpus_default_to_fp16() {
        assert_eq!(default_precision(Device::Cuda), Precision::Fp16);
        assert_eq!(default_precision(Device::CoreMl), Precision::Fp16);
        assert_eq!(default_precision(Device::Cpu), Precision::Fp32);
    }

    #[test]
    fn batch_fills_free_memory_minus_the_margin() {
        // 16 GB card with the model server stopped, fp16 Mel-Roformer chunk.
        assert_eq!(batch_size(15_900, None, 6435), 2);
        assert_eq!(batch_size(1024 + 3 * 6435, None, 6435), 3);
        assert_eq!(batch_size(1024 + 3 * 6435 - 1, None, 6435), 2);
    }

    #[test]
    fn a_wider_window_takes_more_memory_per_chunk() {
        assert_eq!(window_vram_mib(1984, 320), 1984);
        assert_eq!(window_vram_mib(1984, 512), 3175);
        assert_eq!(window_vram_mib(1984, 1024), 6349);
        assert_eq!(batch_size(15_900, None, window_vram_mib(1984, 320)), 7);
        assert_eq!(batch_size(15_900, None, window_vram_mib(1984, 1024)), 2);
    }

    #[test]
    fn arena_cap_keeps_the_head_room_free() {
        assert_eq!(arena_limit_mib(15_900), Some(15_900 - MARGIN_MIB));
        assert_eq!(arena_limit_mib(MARGIN_MIB), None);
        assert_eq!(arena_limit_mib(0), None);
    }

    #[test]
    fn less_than_one_chunk_is_still_one() {
        assert_eq!(batch_size(1658, None, 6435), 1);
        assert_eq!(batch_size(500, None, 6435), 1);
        assert_eq!(batch_size(0, None, 6435), 1);
    }

    #[test]
    fn max_memory_caps_the_budget() {
        assert_eq!(batch_size(48_000, Some(8000), 6435), 1);
        assert_eq!(batch_size(48_000, Some(14_000), 6435), 2);
        // A cap above free memory changes nothing.
        assert_eq!(batch_size(15_900, Some(100_000), 6435), 2);
    }
}
