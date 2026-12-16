//! NVIDIA GPU facts from `nvidia-smi` (D7): driver, CUDA version the driver supports, name and memory per GPU.
//! Parsing is pure so every driver quirk can be tested from captured text.

use core::fmt;
use std::io;
use std::process::Command;

/// Lowest CUDA version the driver must support for the managed CUDA 13 libraries (P10).
pub const MIN_CUDA: CudaVersion = CudaVersion {
    major: 13,
    minor: 2,
};

const QUERY: &[&str] = &[
    "--query-gpu=name,driver_version,memory.total,memory.free",
    "--format=csv,noheader,nounits",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct CudaVersion {
    pub major: u32,
    pub minor: u32,
}

impl fmt::Display for CudaVersion {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}", self.major, self.minor)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Gpu {
    pub name: String,
    pub memory_total_mib: u64,
    pub memory_free_mib: u64,
}

/// What the NVIDIA driver reports. GPU 0 is the one CUDA runs on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Nvidia {
    pub driver: String,
    pub cuda_version: CudaVersion,
    pub gpus: Vec<Gpu>,
}

impl Nvidia {
    /// The GPU CUDA runs on, or why CUDA cannot run here.
    pub fn cuda_gpu(&self) -> Result<&Gpu, String> {
        if self.cuda_version < MIN_CUDA {
            return Err(format!(
                "NVIDIA driver {} supports CUDA {}, riff-stem needs CUDA {MIN_CUDA} or newer: update the driver",
                self.driver, self.cuda_version
            ));
        }
        self.gpus
            .first()
            .ok_or_else(|| "nvidia-smi lists no GPU".to_owned())
    }
}

/// Runs `nvidia-smi` twice (plain header for the CUDA version, CSV query for the rest). `Err` says why there is
/// no NVIDIA driver to use.
pub fn detect() -> Result<Nvidia, String> {
    let header = run(&[])?;
    let query = run(QUERY)?;
    parse(&header, &query)
}

fn run(args: &[&str]) -> Result<String, String> {
    let output = Command::new("nvidia-smi")
        .args(args)
        .output()
        .map_err(|e| spawn_failure(&e))?;
    if output.status.success() {
        Ok(String::from_utf8_lossy(&output.stdout).into_owned())
    } else {
        let text = String::from_utf8_lossy(&output.stdout).into_owned()
            + &String::from_utf8_lossy(&output.stderr);
        let first = text.lines().map(str::trim).find(|l| !l.is_empty());
        Err(format!(
            "nvidia-smi failed ({}): {}",
            output.status,
            first.unwrap_or("no output")
        ))
    }
}

fn spawn_failure(error: &io::Error) -> String {
    match error.kind() {
        io::ErrorKind::NotFound => "nvidia-smi not found: no NVIDIA driver installed".to_owned(),
        _ => format!("cannot run nvidia-smi: {error}"),
    }
}

/// `header` is plain `nvidia-smi` output, `query` the CSV of [`QUERY`].
pub fn parse(header: &str, query: &str) -> Result<Nvidia, String> {
    let cuda_version =
        cuda_version(header).ok_or_else(|| "nvidia-smi output has no CUDA version".to_owned())?;
    let mut driver = None;
    let mut gpus = Vec::new();
    for line in query.lines().map(str::trim).filter(|l| !l.is_empty()) {
        let fields: Vec<&str> = line.split(',').map(str::trim).collect();
        let [name, version, total, free] = fields[..] else {
            return Err(format!("unexpected nvidia-smi query line: {line}"));
        };
        let mib = |v: &str| {
            v.parse::<u64>()
                .map_err(|_| format!("unexpected nvidia-smi memory value `{v}` in: {line}"))
        };
        gpus.push(Gpu {
            name: name.to_owned(),
            memory_total_mib: mib(total)?,
            memory_free_mib: mib(free)?,
        });
        driver.get_or_insert_with(|| version.to_owned());
    }
    let driver = driver.ok_or_else(|| "nvidia-smi lists no GPU".to_owned())?;
    Ok(Nvidia {
        driver,
        cuda_version,
        gpus,
    })
}

/// Older drivers print `CUDA Version: 12.4`, R620+ print `CUDA UMD Version: 13.5`.
fn cuda_version(header: &str) -> Option<CudaVersion> {
    ["CUDA Version:", "CUDA UMD Version:"]
        .iter()
        .find_map(|label| header.split_once(label))
        .and_then(|(_, rest)| rest.split_whitespace().next())
        .and_then(|v| v.split_once('.'))
        .and_then(|(major, minor)| {
            Some(CudaVersion {
                major: major.parse().ok()?,
                minor: minor.parse().ok()?,
            })
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    const R620_HEADER: &str = "\
+-----------------------------------------------------------------------------------------+
| NVIDIA-SMI 621.40                 KMD Version: 621.40        CUDA UMD Version: 13.5     |
+-----------------------------------------+------------------------+----------------------+
|   0  NVIDIA GeForce RTX 5060 Ti   WDDM  |   00000000:02:00.0  On |                  N/A |
";
    const R580_HEADER: &str = "\
| NVIDIA-SMI 580.95.05              Driver Version: 580.95.05      CUDA Version: 13.2     |
";
    const OLD_HEADER: &str = "\
| NVIDIA-SMI 550.54.14              Driver Version: 550.54.14      CUDA Version: 12.4     |
";

    #[test]
    fn reads_the_r620_header_and_one_gpu() {
        let nvidia = parse(
            R620_HEADER,
            "NVIDIA GeForce RTX 5060 Ti, 621.40, 16311, 1658\n",
        )
        .unwrap();
        assert_eq!(nvidia.driver, "621.40");
        assert_eq!(
            nvidia.cuda_version,
            CudaVersion {
                major: 13,
                minor: 5
            }
        );
        let gpu = nvidia.cuda_gpu().unwrap();
        assert_eq!(gpu.name, "NVIDIA GeForce RTX 5060 Ti");
        assert_eq!((gpu.memory_total_mib, gpu.memory_free_mib), (16311, 1658));
    }

    #[test]
    fn cuda_13_2_is_enough() {
        let nvidia = parse(R580_HEADER, "Tesla T4, 580.95.05, 15360, 15000").unwrap();
        assert!(nvidia.cuda_gpu().is_ok());
    }

    #[test]
    fn cuda_12_driver_is_too_old_with_the_reason() {
        let nvidia = parse(
            OLD_HEADER,
            "NVIDIA GeForce RTX 3080, 550.54.14, 10240, 9000",
        )
        .unwrap();
        let reason = nvidia.cuda_gpu().unwrap_err();
        assert!(
            reason.contains("12.4") && reason.contains("13.2"),
            "{reason}"
        );
        assert!(reason.contains("update the driver"), "{reason}");
    }

    #[test]
    fn lists_every_gpu_and_runs_on_the_first() {
        let query = "NVIDIA RTX A6000, 580.95.05, 49140, 48000\nNVIDIA GeForce RTX 4090, 580.95.05, 24564, 20000\n";
        let nvidia = parse(R580_HEADER, query).unwrap();
        assert_eq!(nvidia.gpus.len(), 2);
        assert_eq!(nvidia.cuda_gpu().unwrap().name, "NVIDIA RTX A6000");
        assert_eq!(nvidia.gpus[1].memory_free_mib, 20000);
    }

    #[test]
    fn missing_binary_means_no_driver() {
        let reason = spawn_failure(&io::Error::from(io::ErrorKind::NotFound));
        assert!(reason.contains("no NVIDIA driver"), "{reason}");
    }

    #[test]
    fn garbage_is_a_reason_not_a_panic() {
        assert!(parse("garbage", "x").is_err());
        assert!(parse(R580_HEADER, "").is_err());
        assert!(parse(R580_HEADER, "a, b").is_err());
        assert!(parse(R580_HEADER, "GPU, 580, [N/A], 100").is_err());
        assert!(parse("CUDA Version: thirteen", "GPU, 580, 1, 1").is_err());
    }
}
