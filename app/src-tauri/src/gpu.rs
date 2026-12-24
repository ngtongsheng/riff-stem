//! The graphics card: the facts the Settings screen draws, and the memory limit a run loads its model under.

use std::path::Path;

use serde::Serialize;
use sstem_batch::{Backend, UrlSource};
use sstem_core::{Device, DeviceRequest, Options, Separator};
use sstem_runtime::gpu::{self, Nvidia};
use sstem_runtime::{Cache, Event};

/// The card CUDA runs on, or why there is none to use.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(
    tag = "state",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum GpuInfo {
    Usable {
        name: String,
        cuda: String,
        driver: String,
        total_mib: u64,
        used_mib: u64,
    },
    Unusable {
        reason: String,
    },
}

/// Off the window's thread, because it asks the driver each time.
#[tauri::command(async)]
pub fn gpu_info() -> GpuInfo {
    info(gpu::detect())
}

fn info(detected: Result<Nvidia, String>) -> GpuInfo {
    let usable = detected.and_then(|nvidia| {
        let card = nvidia.cuda_gpu()?;
        Ok(GpuInfo::Usable {
            name: short_name(&card.name),
            cuda: nvidia.cuda_version.to_string(),
            driver: nvidia.driver.clone(),
            total_mib: card.memory_total_mib,
            used_mib: card.memory_total_mib.saturating_sub(card.memory_free_mib),
        })
    });
    usable.unwrap_or_else(|reason| GpuInfo::Unusable { reason })
}

/// "NVIDIA GeForce RTX 5060 Ti" as "RTX 5060 Ti".
fn short_name(name: &str) -> String {
    let name = name.strip_prefix("NVIDIA ").unwrap_or(name);
    name.strip_prefix("GeForce ").unwrap_or(name).to_owned()
}

/// What is left of a limit on the whole card for Stem (D7). `None` without a limit, away from CUDA or without a
/// usable card. The driver is asked only when there is a limit to apply.
fn max_memory_mib(
    limit_gb: Option<u32>,
    device: DeviceRequest,
    detect: impl FnOnce() -> Result<Nvidia, String>,
) -> Option<u64> {
    let limit_mib = u64::from(limit_gb?) * 1024;
    if !matches!(
        device,
        DeviceRequest::Auto | DeviceRequest::Forced(Device::Cuda)
    ) {
        return None;
    }
    let nvidia = detect().ok()?;
    let card = nvidia.cuda_gpu().ok()?;
    let used = card.memory_total_mib.saturating_sub(card.memory_free_mib);
    Some(limit_mib.saturating_sub(used))
}

/// A backend that loads each model under the run's memory limit.
pub struct MemoryLimited<B> {
    pub backend: B,
    pub limit_gb: Option<u32>,
}

impl<B: Backend> Backend for MemoryLimited<B> {
    fn load(
        &self,
        options: &Options,
        events: &mut dyn FnMut(Event),
    ) -> sstem_core::Result<Separator> {
        let options = Options {
            max_memory_mib: max_memory_mib(self.limit_gb, options.device, gpu::detect),
            ..options.clone()
        };
        self.backend.load(&options, events)
    }

    fn url_source(
        &self,
        yt_dlp: Option<&Path>,
        cache: Option<&Cache>,
        events: &mut dyn FnMut(Event),
    ) -> sstem_runtime::Result<Box<dyn UrlSource>> {
        self.backend.url_source(yt_dlp, cache, events)
    }
}

#[cfg(test)]
mod tests {
    use sstem_runtime::gpu::{CudaVersion, Gpu, MIN_CUDA};

    use super::*;

    fn card(cuda_version: CudaVersion, used_mib: u64) -> Result<Nvidia, String> {
        Ok(Nvidia {
            driver: "621.40".to_owned(),
            cuda_version,
            gpus: vec![Gpu {
                name: "NVIDIA GeForce RTX 5060 Ti".to_owned(),
                memory_total_mib: 16 * 1024,
                memory_free_mib: 16 * 1024 - used_mib,
            }],
        })
    }

    const OLD: CudaVersion = CudaVersion {
        major: 12,
        minor: 4,
    };

    #[test]
    fn the_limit_counts_what_the_card_already_holds() {
        let left =
            |used_mib| max_memory_mib(Some(14), DeviceRequest::Auto, || card(MIN_CUDA, used_mib));
        assert_eq!(left(3 * 1024), Some(11 * 1024));
        assert_eq!(left(15 * 1024), Some(0));
    }

    #[test]
    fn without_a_limit_or_away_from_cuda_the_driver_is_not_asked() {
        let asked = || panic!("the driver is not asked");
        assert_eq!(max_memory_mib(None, DeviceRequest::Auto, asked), None);
        let cpu = DeviceRequest::Forced(Device::Cpu);
        assert_eq!(max_memory_mib(Some(14), cpu, asked), None);
    }

    #[test]
    fn without_a_usable_card_there_is_no_limit() {
        let cuda = DeviceRequest::Forced(Device::Cuda);
        let none = || Err("no driver".to_owned());
        assert_eq!(max_memory_mib(Some(14), cuda, none), None);
        assert_eq!(max_memory_mib(Some(14), cuda, || card(OLD, 0)), None);
    }

    #[test]
    fn the_name_drops_the_maker_and_the_product_line() {
        for (full, short) in [
            ("NVIDIA GeForce RTX 5060 Ti", "RTX 5060 Ti"),
            ("NVIDIA RTX A6000", "RTX A6000"),
            ("Tesla T4", "Tesla T4"),
        ] {
            assert_eq!(short_name(full), short);
        }
    }

    #[test]
    fn a_card_is_shown_with_its_use_or_the_reason_it_cannot_be() {
        assert_eq!(
            info(card(MIN_CUDA, 3 * 1024)),
            GpuInfo::Usable {
                name: "RTX 5060 Ti".to_owned(),
                cuda: "13.2".to_owned(),
                driver: "621.40".to_owned(),
                total_mib: 16 * 1024,
                used_mib: 3 * 1024,
            }
        );
        let GpuInfo::Unusable { reason } = info(card(OLD, 0)) else {
            panic!("an old driver cannot run CUDA");
        };
        assert!(reason.contains("update the driver"), "{reason}");
    }
}
