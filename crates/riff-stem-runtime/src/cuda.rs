//! Managed CUDA libraries for ONNX Runtime's CUDA provider: NVIDIA's PyPI wheels, pinned here (D6), unpacked flat
//! into one directory and handed to `riff_stem_engine::init` as [`CudaDirs`].

use std::fs;
use std::path::PathBuf;

use crate::archive::{self, Format};
use crate::{Cache, CudaDirs, Error, Event, Result, download};

struct Wheel {
    name: &'static str,
    url: &'static str,
    sha256: &'static str,
    size: u64,
}

/// Directory name under `Cache::cuda()`; bump it whenever the wheel table changes.
const SET: &str = "cuda13.5-cudnn9.29";

#[cfg(all(windows, target_arch = "x86_64"))]
const WHEELS: &[Wheel] = &[
    Wheel {
        name: "nvidia-cuda-runtime 13.5.76",
        url: "https://files.pythonhosted.org/packages/37/8c/a1a67a5279c74ee8c81645b7525f20fe9a7470015d5af6c6a0146a9b6977/nvidia_cuda_runtime-13.5.76-py3-none-win_amd64.whl",
        sha256: "424d690b162ede9cfca058fb9f48a195d34cd67a424040a75fceb467b5caf9c8",
        size: 2_799_982,
    },
    Wheel {
        name: "nvidia-cublas 13.11.0.59",
        url: "https://files.pythonhosted.org/packages/a9/c8/1cffcc871945b15f841dc38b0667cc9c47581e355765f6a334e5718bdf5f/nvidia_cublas-13.11.0.59-py3-none-win_amd64.whl",
        sha256: "d588500dea1bbb55139862456cfb9d869c984ffd408a28f04351a47f19eec3b0",
        size: 382_714_188,
    },
    Wheel {
        name: "nvidia-cufft 12.5.0.65",
        url: "https://files.pythonhosted.org/packages/29/cc/bcf51cdb1086e551c63af58ec0cd2d2bdf97c1e7319f7f751ef7cd028375/nvidia_cufft-12.5.0.65-py3-none-win_amd64.whl",
        sha256: "4c14de5c90208d5d50c1e2edaa2be6777d9bc7938974a55add94606c0ce20ef7",
        size: 165_610_015,
    },
    Wheel {
        name: "nvidia-cudnn-cu13 9.29.0.40",
        url: "https://files.pythonhosted.org/packages/72/1f/be49a32a69014d8fb1d11542928deb9bb23c187c8164a3b4d091d33986a4/nvidia_cudnn_cu13-9.29.0.40-py3-none-win_amd64.whl",
        sha256: "62d58751d449331dd064c94935a8c89b39c8812b27c10b793e1c457f7a87b0c5",
        size: 408_467_699,
    },
    Wheel {
        name: "nvidia-cuda-nvrtc 13.5.79",
        url: "https://files.pythonhosted.org/packages/9c/ee/fe8d7ad2c5b1622f468679ac61f2d45e046c93e9c53db5a22e8049ce1a02/nvidia_cuda_nvrtc-13.5.79-py3-none-win_amd64.whl",
        sha256: "2c0103d6359b7e4cc772545e61cc0e0c7eb2cc5c20065bd6439293f20eea969f",
        size: 50_215_425,
    },
    Wheel {
        name: "nvidia-nvjitlink 13.5.79",
        url: "https://files.pythonhosted.org/packages/8c/e0/386cbba6ed9cf24475c44c4e85275c5e3c07fdc7a398c5dc6468cacadb39/nvidia_nvjitlink-13.5.79-py3-none-win_amd64.whl",
        sha256: "999db16f69b485ca0ce1c81fbdd28a308137662d8f6585790ab75b49510c83b8",
        size: 42_267_627,
    },
];
/// Loaded before ort's own lists: cuFFT links nvJitLink, cuDNN's runtime-compiled engines use NVRTC.
#[cfg(all(windows, target_arch = "x86_64"))]
const PRELOAD: &[&str] = &[
    "nvJitLink_130_0.dll",
    "nvrtc-builtins64_135.dll",
    "nvrtc64_130_0.dll",
];

#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
const WHEELS: &[Wheel] = &[
    Wheel {
        name: "nvidia-cuda-runtime 13.5.76",
        url: "https://files.pythonhosted.org/packages/88/50/3e587a53bc63b696945a9d40b61c30d4bf96d811883fd84f0b745a3981ce/nvidia_cuda_runtime-13.5.76-py3-none-manylinux2014_x86_64.manylinux_2_17_x86_64.whl",
        sha256: "9b23c3a1cfd00e47ab730c5f74c5ae75521feb803bf4e65b7870e8b6bbff5f13",
        size: 2_510_506,
    },
    Wheel {
        name: "nvidia-cublas 13.11.0.59",
        url: "https://files.pythonhosted.org/packages/04/00/2e4c5fea10635a4c722f5d6e6b854ab6846ece521c0f78c6fe873a84e937/nvidia_cublas-13.11.0.59-py3-none-manylinux1_x86_64.manylinux_2_5_x86_64.whl",
        sha256: "f174229685d908a1c98313d1ac6c9acb7e5072d6c8c3830c237deb8ea3789ad8",
        size: 401_110_711,
    },
    Wheel {
        name: "nvidia-cufft 12.5.0.65",
        url: "https://files.pythonhosted.org/packages/ed/fc/8a5998eb1f67f170f761589ae9b353edc0ae4ebb7ff5270d8a25db4c23f5/nvidia_cufft-12.5.0.65-py3-none-manylinux2014_x86_64.manylinux_2_17_x86_64.whl",
        sha256: "f56d38bf5c3bd3cb31328384f4070700fd145cce6e62efc3e39f587855cae4bc",
        size: 166_236_846,
    },
    Wheel {
        name: "nvidia-cudnn-cu13 9.29.0.40",
        url: "https://files.pythonhosted.org/packages/b7/93/026d80a7faa58a6df3e2fbefb68f8951362d62d91ef9a7f2cea3d586612f/nvidia_cudnn_cu13-9.29.0.40-py3-none-manylinux_2_27_x86_64.whl",
        sha256: "281e8733cf5fa4b43c062d39b4286a053567ac21f786de87a7c1794bd5e92c82",
        size: 498_414_755,
    },
    Wheel {
        name: "nvidia-cuda-nvrtc 13.5.79",
        url: "https://files.pythonhosted.org/packages/8e/1d/dcba3aded6bd4a14f9dea04e701681969a2fdfe59e8e5eeb3c5559dcc294/nvidia_cuda_nvrtc-13.5.79-py3-none-manylinux2010_x86_64.manylinux_2_12_x86_64.whl",
        sha256: "6aa9dc4ff34175ec50027965859672e10adeab03aecf8b1cf67ca37b2764b313",
        size: 58_985_366,
    },
    Wheel {
        name: "nvidia-nvjitlink 13.5.79",
        url: "https://files.pythonhosted.org/packages/b6/09/fe593f429d7ebd80c48f62c2f15b8d73020dff8323e7894aa6daec09653a/nvidia_nvjitlink-13.5.79-py3-none-manylinux2010_x86_64.manylinux_2_12_x86_64.whl",
        sha256: "a5921ccc7a3b110952e60bfac6b4886d296f526d51c07beeef7e51113651dcf0",
        size: 47_296_552,
    },
    // ort's Linux CUDA list names libcurand.so.10; the Windows one does not.
    Wheel {
        name: "nvidia-curand 10.4.5.76",
        url: "https://files.pythonhosted.org/packages/ba/87/2019ee052c035e2e7d41bfd2c9eee424972b547113d6f2583d5ffb52dd95/nvidia_curand-10.4.5.76-py3-none-manylinux_2_27_x86_64.whl",
        sha256: "7a1dc0a6779b2a2f16822b420f36b2c6b1e67efb9f498af913cd21a8acfda16b",
        size: 77_289_393,
    },
];
/// Loaded before ort's own lists (which already name NVRTC here): cuFFT links nvJitLink, NVRTC loads its builtins.
#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
const PRELOAD: &[&str] = &["libnvJitLink.so.13", "libnvrtc-builtins.so.13.5"];

#[cfg(not(any(
    all(windows, target_arch = "x86_64"),
    all(target_os = "linux", target_arch = "x86_64")
)))]
const WHEELS: &[Wheel] = &[];
#[cfg(not(any(
    all(windows, target_arch = "x86_64"),
    all(target_os = "linux", target_arch = "x86_64")
)))]
const PRELOAD: &[&str] = &[];

/// Returns the CUDA library directories, downloading, verifying and unpacking the wheels into the cache first.
pub fn ensure(cache: &Cache, events: &mut dyn FnMut(Event)) -> Result<CudaDirs> {
    if WHEELS.is_empty() {
        return Err(Error::Unsupported {
            what: "CUDA libraries".to_owned(),
        });
    }
    let dir = dir(cache);
    if !dir.is_dir() {
        let downloads = cache.cuda().join("downloads");
        let wheels = WHEELS
            .iter()
            .map(|w| {
                download(
                    w.url,
                    &downloads.join(archive::file_name(w.url)),
                    w.sha256,
                    w.size,
                    w.name,
                    events,
                )
            })
            .collect::<Result<Vec<_>>>()?;
        archive::install(&dir, |temp| {
            for (wheel, path) in WHEELS.iter().zip(&wheels) {
                archive::extract(path, Format::Zip, temp, &is_library, wheel.name)?;
            }
            match PRELOAD.iter().find(|name| !temp.join(name).is_file()) {
                Some(missing) => Err(Error::Extract {
                    what: "CUDA libraries".to_owned(),
                    reason: format!("no {missing} in the wheels"),
                }),
                None => Ok(()),
            }
        })?;
        // The unpacked libraries are what counts; the wheels would only double the disk use.
        for path in wheels {
            let _ = fs::remove_file(path);
        }
    }
    Ok(CudaDirs {
        cuda: dir.clone(),
        cudnn: dir.clone(),
        preload: PRELOAD.iter().map(|name| dir.join(name)).collect(),
    })
}

/// Where `ensure` unpacks the libraries; they count as installed when this directory exists.
pub fn dir(cache: &Cache) -> PathBuf {
    cache.cuda().join(SET)
}

/// The wheels not yet unpacked into the cache.
pub fn missing(cache: &Cache) -> Vec<(&'static str, u64)> {
    if dir(cache).is_dir() {
        Vec::new()
    } else {
        plan()
    }
}

/// The wheels `ensure` downloads, as `(what, bytes)`.
pub fn plan() -> Vec<(&'static str, u64)> {
    WHEELS.iter().map(|w| (w.name, w.size)).collect()
}

/// Shared libraries inside the wheel's `nvidia/` tree; headers, import and static libraries stay behind.
fn is_library(path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or_default();
    path.starts_with("nvidia/") && (name.ends_with(".dll") || name.contains(".so"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pins_are_well_formed() {
        for wheel in WHEELS {
            assert!(wheel.url.starts_with("https://files.pythonhosted.org/"));
            assert!(wheel.url.ends_with(".whl"));
            assert_eq!(wheel.sha256.len(), 64);
            assert!(wheel.sha256.bytes().all(|b| b.is_ascii_hexdigit()));
            assert!(wheel.size > 1_000_000);
        }
    }

    #[test]
    fn keeps_shared_libraries_only() {
        assert!(is_library("nvidia/cu13/bin/x86_64/cudart64_13.dll"));
        assert!(is_library("nvidia/cudnn/bin/cudnn64_9.dll"));
        assert!(is_library("nvidia/cu13/lib/libcudart.so.13"));
        assert!(!is_library("nvidia/cu13/lib/x64/cudart.lib"));
        assert!(!is_library("nvidia/cu13/lib/libcudart_static.a"));
        assert!(!is_library("nvidia/cu13/include/cuda_runtime.h"));
        assert!(!is_library("nvidia_cudnn_cu13-9.29.0.40.dist-info/RECORD"));
    }
}
