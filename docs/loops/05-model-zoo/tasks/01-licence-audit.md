---
tier: standard
why: web research with a fixed pass/fail rule (D1); judgment is bounded
depends: []
---
# 01 Licence audit and model picks
## Goal
`docs/models.md` names, for each slot (`karaoke`, BS-Roformer, `fast`), the exact checkpoint to ship or "not shipped",
with D1 evidence. Every later task reads its pick from there.
## Context
- Decisions D1, D2, D3, D12, P5, P17 in `docs/loops/05-model-zoo/loop.md`.
- Existing evidence format: `docs/spike.md` (Mel licence section, Voc_FT "Licence evidence: Not established", L2 #02).
- Model lists: audio-separator 0.49.1 in the reference venv (`env -u PYTHONPATH uv run --project tools/reference
  audio-separator --list_models`, plus its `models.json`/`model-data` in site-packages). Candidates to check at least:
  - karaoke Roformer: `mel_band_roformer_karaoke_aufr33_viperx_sdr_10.1956.ckpt`, becruily's Mel-Band karaoke
    (HF `becruily/...`), any other Roformer karaoke audio-separator lists; then UVR MDX karaoke (`UVR_MDXNET_KARA.onnx`,
    `UVR_MDXNET_KARA_2.onnx`).
  - BS-Roformer vocals: `model_bs_roformer_ep_317_sdr_12.9755.ckpt` (viperx), `ep_368`, other listed BS vocal checkpoints.
  - fast: `UVR-MDX-NET-Voc_FT.onnx`, then MDX-Net vocal substitutes (e.g. `Kim_Vocal_2.onnx`, KimberleyJSN) per D2.
- Look where the weights are published: HF model card `license:` tag (raw README), LICENSE in the weights repo,
  GitHub release notes of the uploading repo, the author's own page. UVR's MIT does not cover models (spike.md).
## Files to touch
- `docs/models.md` (new), `docs/backlog.md`
## Steps
1. For each candidate record: file name, author, publisher URL, licence found (quoted line + URL + date), D1 verdict.
2. Pick per slot: the first candidate (order above) that passes D1; prefer higher published SDR among passing ones.
   Record the pick's download URL (the one audio-separator uses) and its yaml/params source.
3. `docs/models.md`: intro (what ships, metric pointer), a "Licence evidence" table (all candidates), a "Picks" table
   (slot, model id to use in the registry, file, arch, verdict). Include `mel-roformer-vocals` (from spike.md).
   Model ids: kebab-case like `mel-roformer-vocals`, `mdx-voc-ft` (already used by L2 tests).
4. Each slot with no pass: append a `docs/backlog.md` item (under "Match UVR") naming the candidates and what would
   unblock them (author licence grant); log `decision` lines.
## Acceptance
- `docs/models.md` has a pick or "not shipped" for karaoke, BS-Roformer and fast, each with a URL + quote or the
  reason it fails D1.
- `bash scripts/check.sh` passes (docs only, sanity).
## Out of scope
Downloading or exporting weights (#02-#05). Contacting authors.
