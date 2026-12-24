//! Fixtures in `src/preview/` that `src/api.ts` and the previews follow, so a changed shape shows up in the diff.

use std::fs;
use std::path::Path;

use serde::Serialize;

/// Fails, after rewriting the file, when `src/preview/<file>` no longer holds `value`.
pub fn assert_preview(file: &str, value: &impl Serialize) {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../src/preview")
        .join(file);
    let expected = serde_json::to_string_pretty(value).unwrap() + "\n";
    let committed = fs::read_to_string(&path).unwrap_or_default();
    if committed.replace("\r\n", "\n") != expected {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, expected).unwrap();
        panic!(
            "app/src/preview/{file} was out of date and is rewritten; commit it and check src/api.ts"
        );
    }
}
