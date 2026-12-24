//! Exit codes (P12, P32, D5): one per error kind, plus the batch rule.

use crate::contract::{Body, ErrorInfo, ErrorKind, ExitCodeInfo};

pub const OK: u8 = 0;
pub const PARTIAL: u8 = 7;

pub fn code(kind: ErrorKind) -> u8 {
    match kind {
        ErrorKind::Internal | ErrorKind::InUse => 1,
        ErrorKind::Input => 2,
        ErrorKind::Download => 3,
        ErrorKind::DeviceForced => 4,
        ErrorKind::OutOfMemory => 5,
        ErrorKind::Source => 6,
        ErrorKind::Output => 8,
        ErrorKind::Cancelled => 130,
    }
}

/// P32: 0 when every input succeeded, 7 when some did, else the first failure's code.
pub fn batch(codes: &[u8]) -> u8 {
    if codes.iter().all(|&c| c == OK) {
        OK
    } else if codes.contains(&OK) {
        PARTIAL
    } else {
        codes[0]
    }
}

/// The exit code a finished report stands for.
pub fn of(body: &Body) -> u8 {
    match body {
        Body::Separate(report) => {
            let codes: Vec<u8> = report
                .results
                .iter()
                .map(|r| r.error.as_ref().map_or(OK, |e| e.code))
                .collect();
            batch(&codes)
        }
        other => other.error().map_or(OK, |e| e.code),
    }
}

pub fn core_kind(kind: sstem_core::ErrorKind) -> ErrorKind {
    use sstem_core::ErrorKind as K;
    match kind {
        K::Input => ErrorKind::Input,
        K::Download => ErrorKind::Download,
        K::DeviceForced => ErrorKind::DeviceForced,
        K::Source => ErrorKind::Source,
        K::OutOfMemory => ErrorKind::OutOfMemory,
        K::Cancelled => ErrorKind::Cancelled,
        K::Output => ErrorKind::Output,
    }
}

pub fn runtime_kind(kind: sstem_runtime::ErrorKind) -> ErrorKind {
    use sstem_runtime::ErrorKind as K;
    match kind {
        K::Input => ErrorKind::Input,
        K::Download => ErrorKind::Download,
        K::DeviceForced => ErrorKind::DeviceForced,
        K::Source => ErrorKind::Source,
    }
}

pub fn batch_kind(kind: sstem_batch::ErrorKind) -> ErrorKind {
    use sstem_batch::ErrorKind as K;
    match kind {
        K::Input => ErrorKind::Input,
        K::Download => ErrorKind::Download,
        K::DeviceForced => ErrorKind::DeviceForced,
        K::OutOfMemory => ErrorKind::OutOfMemory,
        K::Source => ErrorKind::Source,
        K::Output => ErrorKind::Output,
        K::Cancelled => ErrorKind::Cancelled,
    }
}

pub fn core_error(error: &sstem_core::Error) -> ErrorInfo {
    ErrorInfo::new(core_kind(error.kind()), error.to_string())
}

pub fn runtime_error(error: &sstem_runtime::Error) -> ErrorInfo {
    ErrorInfo::new(runtime_kind(error.kind()), error.to_string())
}

pub fn batch_error(error: &sstem_batch::Error) -> ErrorInfo {
    ErrorInfo::new(batch_kind(error.kind), error.message.as_str())
}

/// What `describe` lists.
pub fn table() -> Vec<ExitCodeInfo> {
    [
        (OK, "success"),
        (1, "internal error, or a cache file held by another run"),
        (2, "bad input or flags"),
        (3, "download failed"),
        (4, "the forced --device cannot be used"),
        (5, "out of memory"),
        (6, "the URL source failed"),
        (PARTIAL, "some inputs of a batch failed"),
        (8, "an output file could not be written"),
        (130, "cancelled"),
    ]
    .into_iter()
    .map(|(code, meaning)| ExitCodeInfo {
        code,
        meaning: meaning.to_owned(),
    })
    .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_ok_is_zero() {
        assert_eq!(batch(&[0, 0, 0]), 0);
    }

    #[test]
    fn mixed_is_partial() {
        assert_eq!(batch(&[0, 3, 0]), 7);
        assert_eq!(batch(&[2, 0]), 7);
    }

    #[test]
    fn all_failed_is_the_first_code() {
        assert_eq!(batch(&[6, 3, 2]), 6);
    }

    #[test]
    fn every_kind_code_is_in_the_table() {
        let table = table();
        for kind in [
            ErrorKind::Input,
            ErrorKind::Download,
            ErrorKind::DeviceForced,
            ErrorKind::OutOfMemory,
            ErrorKind::Source,
            ErrorKind::Output,
            ErrorKind::Cancelled,
            ErrorKind::InUse,
            ErrorKind::Internal,
        ] {
            assert!(table.iter().any(|row| row.code == code(kind)), "{kind:?}");
        }
    }
}
