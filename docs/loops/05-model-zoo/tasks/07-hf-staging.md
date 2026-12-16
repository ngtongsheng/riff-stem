---
tier: standard
why: script with sha verification plus a licence-accurate model card
depends: [06]
---
# 07 Hugging Face staging + upload command
## Goal
`$RIFF_STEM_SCRATCH/hf-upload/` holds every registry model file (sha256-verified) and a model card; `docs/models.md`
has the one command the owner runs.
## Context
- D10, P17, program preflight (no agent handles a token). Registry: `registry/models.toml` (every `[model.files.*]`
  has `file`, `size`, `sha256`, `url` pointing at `ngtongsheng/riff-stem-models/resolve/main/<file>`). Files live in
  `$RIFF_STEM_SCRATCH/models/` (and `scratch/cache/models`). Licence evidence: `docs/models.md`.
- Python TOML: `tomllib` (stdlib 3.12).
## Files to touch
- `tools/reference/stage_hf.py` (new), `tools/reference/hf-model-card.md` (new), `tools/reference/README.md`,
  `docs/models.md`
## Steps
1. `stage_hf.py`: for every file in the registry, find it in scratch, check size + sha256, hard-link or copy into
   `hf-upload/`; fail listing any missing or mismatched file. Copy the card as `hf-upload/README.md`.
2. Model card: HF YAML header (`license: other` unless all files share one licence, then that id; `tags`), then per
   model: id, file names, source URL, licence, the attribution/copyright notice each licence requires (MIT/BSD/
   CC-BY need it), and "converted to ONNX by riff-stem; STFT outside the graph".
3. `docs/models.md` "Publish" section with exactly:
   `uvx --from huggingface_hub hf auth login` and
   `uvx --from huggingface_hub hf upload ngtongsheng/riff-stem-models "C:/Users/PC/projects/riff-stem/scratch/hf-upload" . --repo-type model`
   (check the `hf upload` syntax with `uvx --from huggingface_hub hf upload --help`; no login needed for `--help`).
4. Run `stage_hf.py`; record total size in `docs/models.md`.
## Acceptance
- `env -u PYTHONPATH uv run --project tools/reference python tools/reference/stage_hf.py` exits 0 and
  `hf-upload/` has one file per registry file plus `README.md`.
- `bash scripts/check.sh` passes.
## Out of scope
Uploading (owner, #09).
