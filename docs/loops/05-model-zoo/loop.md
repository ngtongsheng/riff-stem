# Loop 05: Model zoo
Program: 01-v0-1
Orchestrator: standard
## Goal
Every v0.1 preset whose weights carry a clear permissive licence ships: ONNX export (fp32, fp16 where it passes the
gate), parity with audio-separator, a registry entry with Hugging Face URLs, licence evidence in `docs/models.md`,
and a staged upload folder plus the exact `hf upload` command for the owner. Presets without such a licence slip to
`docs/backlog.md`. Done (full) = the owner's MUSDB18-HQ and HF upload steps are in and #08/#09 pass: SDR recorded,
status `quality-evaluated`, real downloads verified. Until then the loop ends `partial` with #01-#07 done.

## Decisions
| ID | Decision | Why | Rejected |
|---|---|---|---|
| P5 | Presets `best` (Mel-Band Roformer, shipped), `karaoke` (Roformer karaoke if permissive, else UVR MDX karaoke ONNX if permissive, else backlog), `fast` (MDX-Net Voc_FT, same rule). 4-stem etc. are backlog | see program | |
| P7 | fp16 ships for a model only if its SDR loss vs fp32 < 0.1 dB; CPU always fp32 | see program | |
| P16 | Registry status levels `downloaded` / `params-checked` / `runtime-tested` / `quality-evaluated` | see program | |
| P17 | Own exports in `tools/reference` (fp32 + fp16, opset >= 17, STFT outside, verified vs PyTorch), owner uploads to `ngtongsheng/riff-stem-models` with `hf upload`. Only explicitly permissive weights. Third-party exports = reference only | see program | |
| P21 | SDR on MUSDB18-HQ test set from `scratch/musdb18hq` (owner downloads), recorded in the registry; research licence data stays local | see program | |
| P23 | Every GPU command through `bash scripts/gpu.sh <cmd...>` | see program | |
| P26 | `loop/05-model-zoo` worktree, merge into `dev`, push `dev`; never push `main` | see program | |
| P30 | No dialogs, no tokens; network tests `#[ignore]` | see program | |
| P33 | DirectML is not in v0.1; fp16 matters for CUDA and CoreML only | see program | |
| D1 | "Clear permissive licence" = an explicit grant by the weights' author or publisher (model card `license:` tag, LICENSE file in the weights repo, or the author's written statement on the release page) of MIT, Apache-2.0, BSD-2/3, ISC, CC0 or CC-BY-4.0. Not enough: no licence, a code-only licence (UVR's MIT says it does not cover models), NC/ND, GPL/AGPL, forum posts by third parties. Evidence = URL + quoted line + date checked | default; P5/P17 say "explicit", this makes the bar checkable | case-by-case judgment |
| D2 | `fast` may use a different MDX-Net vocals ONNX (for example Kim_Vocal_2) when Voc_FT fails D1 and the substitute passes; the preset slips only when no MDX-Net vocal model passes. Logged in `docs/models.md` | default; keeps P5's "fast = MDX-Net" intent | slip on Voc_FT alone |
| D3 | BS-Roformer ships only if D1 passes, as an id-only model (no preset, selectable via `--preset <id>`, which already resolves ids). Registry `preset` becomes optional; arch `bs-roformer` maps to the existing Roformer chunk params (L2 D7) | default; P5 lists no BS preset; D7 foresaw the arch | new preset name |
| D4 | Karaoke stems: names follow the model's yaml target. The model's output stem is listed first (core: second = mix - first, L2 D6). Names: `lead` for lead vocals, `backing` for everything else (backing vocals + instrumental). Documented in `docs/models.md` and SKILL.md | default; one rule for any karaoke checkpoint | `vocals`/`instrumental` (misleading) |
| D5 | fp16 gate before MUSDB18-HQ (per P7, on the L1 eval clip `scratch/eval/`): vocal models = median per-track SDR (L1 D4) loss < 0.1 dB vs fp32; karaoke (no lead/backing ground truth) = fp16-vs-fp32 output SNR >= 40 dB per stem. #08 rechecks vocal models on MUSDB18-HQ; a model failing there loses its fp16 entry | default; earlier work must not wait on the owner download | wait for MUSDB |
| D6 | Parity bar for each new model: Rust (`riff-stem-core`, CUDA fp32) vs audio-separator 0.49.1 reference on the eval clip >= 40 dB SNR per stem (P8 bar); earns `runtime-tested` | default; L1/L2 bar | |
| D7 | Registry gets an optional `[model.quality]` table: `dataset = "musdb18hq-test"`, `metric = "usdr-median"`, `precision`, `vocals_db`, `instrumental_db` (karaoke: none). Status `quality-evaluated` requires it (manifest error otherwise). Not added to the CLI JSON contract (no schema bump); `docs/models.md` shows it | default; P21 says "in the registry"; keeps contract stable | contract field, comment only |
| D8 | SDR metric on MUSDB18-HQ = L1 D4 formula per track over the whole song (uSDR, as the MDX23 challenge), median and mean over the 50 test tracks; instrumental ground truth = drums + bass + other. Not museval/BSSEval v4 (no new dep); `docs/models.md` names the metric | default; existing `metrics.py`, comparable to MDX23 numbers | museval |
| D9 | SDR runs use the shipped binary (`target/release/riff-stem separate`) through `gpu.sh`, one invocation per track into `scratch/musdb-eval/<model>/<precision>/<track>/` (every track's input is named `mixture.wav`), cache seeded from main-checkout scratch by sha256 (L4 D15). Long runs in the background, logs in `scratch/logs/` (L1 D10). Sidecars make reruns resume | default; measures what users get | Python reference SDR |
| D10 | HF staging: `tools/reference/stage_hf.py` copies every registry file into `$RIFF_STEM_SCRATCH/hf-upload/`, verifying size + sha256 against `registry/models.toml`, plus `README.md` (model card from `tools/reference/hf-model-card.md`: per-model source, licence, attribution/copyright text the licence requires). Owner uploads the folder in one command | default; tokens never touch agents (program preflight) | agent uploads |
| D11 | Executors prepend `~/.cargo/bin` to PATH, set `RIFF_STEM_SCRATCH=C:/Users/PC/projects/riff-stem/scratch` (L2 D1), run Python as `env -u PYTHONPATH uv run --project tools/reference ...`, and start GPU tasks with `bash scripts/gpu.sh --restore` (L1 D10) | default; carried from L1-L4 | |
| D12 | Tasks whose model fails D1 are marked `done` with a `skipped: licence` log line, not blocked; the slipped preset gets a `docs/backlog.md` entry (with what would unblock it, e.g. the author's licence grant) | default; P5 makes slipping an expected outcome | blocking the loop |
| Preflight | No new items. MUSDB18-HQ download and `hf auth login` + `hf upload` are owner actions from the program preflight. Agents download public checkpoints (as L1/L2 did) | program preflight | |

## Tasks
| # | Task | Status | Depends | Tier |
|---|---|---|---|---|
| 01 | Licence audit and model picks | done | | standard |
| 02 | Export and reference scripts take any Roformer checkpoint | done | 01 | standard |
| 03 | `karaoke` preset | done | 02 | standard |
| 04 | BS-Roformer (id-only) | done | 03 | frontier |
| 05 | `fast` preset: MDX-Net fp16 + registry entry | done | 04 | standard |
| 06 | Registry quality table + preset docs | done | 05 | standard |
| 07 | Hugging Face staging + upload command | done | 06 | standard |
| 08 | SDR on MUSDB18-HQ (owner download first) | blocked: owner — download MUSDB18-HQ into scratch/musdb18hq (see Owner actions) | 07 | standard |
| 09 | Verify live Hugging Face downloads (owner upload first) | blocked: owner — review staged README.md, then hf auth login + hf upload (see Owner actions) | 07 | economy |
<!-- status: todo | in-progress | done | blocked: <reason> -->

## Owner actions
Neither blocks #01-#07. Do them any time; then rerun `/execute-loop docs/loops/05-model-zoo` (or the program resumes it).
- #08: download MUSDB18-HQ (https://zenodo.org/records/3338373, `musdb18hq.zip`, ~23 GB) and unzip so that
  `C:/Users/PC/projects/riff-stem/scratch/musdb18hq/test/<track>/mixture.wav` exists for all 50 test tracks
  (`ls scratch/musdb18hq/test | wc -l` prints 50). About 30 min download + 5 min unzip.
- #09 (after #07 is done): in the repo, `uvx --from huggingface_hub hf auth login`, then run the `hf upload` command
  #07 writes into `docs/models.md` (uploads `scratch/hf-upload/` to `ngtongsheng/riff-stem-models`). About 2-3 GB.

## Log
<!-- one line per event: YYYY-MM-DD · #NN · result · next -->
2026-12-16 · #01 · in-progress · sonnet
2026-12-16 · #01 · decision · fast = kuielab_a_vocals over kuielab_b_vocals · both pass D1; b has lower SDR and was trained on the MUSDB18 test set, which would invalidate #08
2026-12-16 · #01 · decision · KUIELab MIT LICENSE carries AIcrowd copyright line, authors also publish onnx_A.zip as CC-BY-4.0 (zip not hashed) · accepted under D1, flagged for owner review before HF upload
2026-12-16 · #01 · done · docs: audit model licences and pick v0.1 checkpoints
2026-12-16 · #01 · usage stale · 7 min · tier standard · runner claude-subagent
2026-12-16 · #02 · done · skipped: no new Roformer pick
2026-12-16 · #02 · usage stale · 0 min · tier - · runner none
2026-12-16 · #03 · done · skipped: licence
2026-12-16 · #03 · usage stale · 0 min · tier - · runner none
2026-12-16 · #04 · done · skipped: licence
2026-12-16 · #04 · usage stale · 0 min · tier - · runner none
2026-12-16 · #05 · in-progress · sonnet
2026-12-16 · #05 · decision · fp32 ships as the authors' opset-13 ONNX unmodified · P17 opset >= 17 applies to own exports only
2026-12-16 · #05 · decision · audio-separator reference recorded with segment_size 512; Voc_FT real-model tests replaced by the fast model's
2026-12-16 · #05 · done · feat: add fast preset with MDX-Net fp32 and fp16
2026-12-16 · #05 · usage stale · 17 min · tier standard · runner claude-subagent
2026-12-16 · #06 · in-progress · sonnet
2026-12-16 · #06 · done · feat: add registry quality table and preset docs
2026-12-16 · #06 · usage stale · 2 min · tier standard · runner claude-subagent
2026-12-16 · #07 · in-progress · sonnet
2026-12-16 · #07 · decision · model card marks KUIELab fp32 as the authors' unmodified ONNX and Mel-Roformer as a tag-only MIT grant with no invented copyright line; stage_hf.py fails on unknown files in hf-upload/
2026-12-16 · #07 · done · feat: stage Hugging Face upload with verified models and card
2026-12-16 · #07 · usage stale · 2 min · tier standard · runner claude-subagent
2026-12-16 · #08 · blocked: owner · scratch/musdb18hq/test has 0 tracks
2026-12-16 · #09 · blocked: owner · hf login and upload are owner-only
2026-12-16 · vault · C:/Users/PC/vault/sessions/riff-stem/2026-12-16-loop-05-model-zoo.md
