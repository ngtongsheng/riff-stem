# Debt

| What | Why | When to fix |
|---|---|---|
| `riff-stem-engine` GPU tests copy `onnxruntime_providers_*.dll` and `DirectML.dll` next to the test executable | Cargo 1.100 puts test binaries under `target/debug/build/.../out/`, where ort's `copy-dylibs` does not reach | L3, when the managed runtime switches ort to `load-dynamic` |
| `Engine::active_device()` proves provider registration (`error_on_failure`), not that every node runs on it | ort 2.0.0-rc.15 has no API that lists the providers a session uses | When ort exposes per-node placement, or if the spike gate shows unexplained CPU time |
