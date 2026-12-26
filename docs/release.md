# Release

Steps for v0.1.0 and every later release. Only the maintainer runs the steps that publish.

## Cannot be undone

| Step | Why |
|---|---|
| Making the repository public (step 2) | Whatever was visible may already be cloned, forked or cached |
| `cargo publish` (step 8) | A crates.io version can never be overwritten or deleted; `cargo yank` only stops new use |
| Publishing the models, tag, release, channels (1, 6, 10) | Can be removed, but copies already downloaded stay out. A pushed tag is never moved, deleted or reused: release a new version |

## Commands

Run them in order, in bash (git-bash on Windows), from the repository root. Stop at the first one that fails. Set the
version first:

```sh
V=0.3.0
```

### 0. Bump the version (every release after v0.1.0)

1. `Cargo.toml`: `[workspace.package] version` and the five `sstem-*` versions in `[workspace.dependencies]`.
   `app/src-tauri/Cargo.toml`: `[package] version`, the same value; the release run fails when they differ.
2. `cargo update --workspace` to refresh `Cargo.lock`, then
   `cargo update --workspace --manifest-path app/src-tauri/Cargo.toml` for `app/src-tauri/Cargo.lock`.
3. `README.md`: the two installer one-liners name the version (`releases/download/vX.Y.Z/`).
4. `CHANGELOG.md`: a new `## X.Y.Z` section. It becomes the release notes: `dist` finds it by the version in the
   heading. `dist plan --tag=vX.Y.Z --output-format=json` shows the text in `announcement_changelog`.
   The section is written by hand; `uvx git-cliff@2.14.2 --unreleased` prints a draft from the commit messages.
5. Commit on a release branch. Steps 3 and 4 run on that branch.

### 1. Models live (done for v0.1.0)

Run it again only when `crates/sstem-runtime/registry/models.toml` changes. Read
`scratch/hf-upload/README.md` first (licence calls: [models.md](models.md#publish)). About 1.4 GB.

```sh
uvx --from huggingface_hub hf auth login
uvx --from huggingface_hub hf upload ngtongsheng/riff-stem-models scratch/hf-upload . --repo-type model
```

Check: every line prints `200`. Then pull each model into an empty cache, as `models.md` (Publish) describes.

```sh
grep -o 'https://huggingface.co/[^"]*/resolve/[^"]*' crates/sstem-runtime/registry/models.toml |
  while read -r url; do curl -sIL --max-time 60 -o /dev/null -w "%{http_code} $url\n" "$url"; done
```

### 2. Make the repository public (done for v0.1.0)

Scan the whole history again. It must end with `no leaks found` (it did on 2026-12-22).

```sh
git fetch --all --tags
gitleaks git --redact --log-opts="--all" .
```

Going public also reveals these, none of them secrets. History is not rewritten, so accept them or stop here.

- The maintainer's name and personal email address as commit author, besides the GitHub noreply address
  (`git log --all --format='%an %ae' | sort -u`), commit time zones and AI co-author trailers.
- Local Windows paths, with the user name, in `docs/models.md` and `scripts/gpu.sh`.
- In history: removed planning documents and spike files with more local paths, the local AI model server setup and
  the development hardware.
- Past and cancelled Actions runs.

**Cannot be undone.**

```sh
gh repo edit github.com/ngtongsheng/sstem --visibility public --accept-visibility-change-consequences
```

Installers, crates.io links and all four channels need public release assets. Fixing Actions billing alone would
unblock CI, not these.

### 3. Full run and installer proof

One full run on GitHub for the tree that will be tagged, on the release commit. Do step 4 first and commit its row: a
commit made after the run means running again. This is the one place to wait.

A push to `dev` and a pull request run Linux and Windows only, and a pull request only plans the release. So before the
tag, start the other systems and build the installers by hand.

1. Bring the release branch up to date with `dev`, push it and start the checks: `ci.yml` runs Linux, `platforms.yml`
   runs Windows and macOS.

   ```sh
   git fetch origin && git merge origin/dev && git push -u origin HEAD
   B=$(git branch --show-current)
   gh workflow run ci.yml --ref "$B"
   gh workflow run platforms.yml --ref "$B"
   ```

2. Prove the installers on a throwaway branch from the release commit, so that the release commit stays exactly what was
   tested. In `dist-workspace.toml` set `pr-run-mode = "upload"`, generate `release.yml` with the `dist` version named
   there and open a draft pull request. Its `Release` run builds every file without releasing.

   ```sh
   git switch -c "proof-v$V"
   # edit dist-workspace.toml: pr-run-mode = "upload"
   dist generate
   git commit -am "chore: build the installers for v$V"
   git push -u origin HEAD
   gh pr create --draft --base dev --title "Installer proof v$V" --body "Closed without a merge."
   git switch "$B"
   ```

3. Do not watch the runs. Look once, about 25 minutes later:

   ```sh
   gh run list --branch "$B" -L 2
   gh run list --branch "proof-v$V" --workflow Release -L 1
   ```

4. A run failed: once it has ended, list the jobs that did not pass (`<id>` is from the list above).

   ```sh
   gh run view <id> --json status,jobs --jq '.status, (.jobs[]
     | select(.conclusion != "success" and .conclusion != "skipped")
     | "\(.name): \(.conclusion), \(.steps | length) steps")'
   ```

   - **0 steps: no runner.** GitHub never started the job, and `gh run view <id>` says "The job was not acquired by
     Runner of type hosted". Common on macOS. When the run has ended, rerun with `gh run rerun <id> --failed`.
   - **1 step or more: a real failure.** Read `gh run view <id> --log-failed`, close the proof pull request (6),
     fix on the release branch and start again at 1.
5. To go on, every Linux and Windows job is green and no macOS job failed in a step. A macOS job that still has no
   runner after two reruns counts as "pending, not tested": the run on the tag builds macOS again and publishes nothing
   until that build passes.
6. Close the proof pull request without a merge and delete its branch, also when a run failed:

   ```sh
   gh pr close "proof-v$V" --delete-branch
   ```

7. Note the tested commit (`git rev-parse HEAD` on the release branch). Merge the branch into `dev` and push `dev`.

`release.yml` is generated by `dist`. actionlint rejects its `uses: $/...` syntax, so only a real Actions run proves
the workflow: do not tag before the proof run has passed. Do not edit the file by hand.

### 4. Audit and smoke tests

Run the dependency audit (it needs the network, `pnpm` and `cargo-deny`) and, on Windows, open the built app once:

```sh
bash scripts/audit.sh
bash scripts/smoke-app.sh
```

A new Windows row in [smoke-test.md](smoke-test.md) is required for the code being released. Add Linux and macOS rows
when a machine is at hand. For a platform without a new row, the platform table in `README.md` and the
`CHANGELOG.md` section say what was last run there.

```sh
bash scripts/smoke.sh <windows|linux|macos> <song file>
```

Add the printed row, update the platform table if a note there is now settled, and commit on the release branch. On
Windows the script runs through `scripts/gpu.sh`, which stops a running local model server: run it only when nothing
else needs that server.

### 5. Fast-forward `main`

`main` moves only by a fast-forward, and only to the tree that step 3 tested.

```sh
TESTED=<commit from step 3>
git fetch origin &&
  git diff --quiet "$TESTED" origin/dev &&
  git merge-base --is-ancestor origin/main origin/dev &&
  git push origin origin/dev:refs/heads/main
git fetch origin && git rev-parse origin/main origin/dev   # the same hash twice
```

The hashes differ when a check stopped the push:

- `dev` no longer has the tested tree: do step 3 again.
- `main` has commits that `dev` lacks: merge `origin/main` into `dev`, then do step 3 again.

Never force it.

### 6. Tag

An annotated tag on `main`. It starts the release workflow, which publishes the GitHub release on its own, and
`ci.yml` on all three systems.

```sh
git fetch origin && git tag -a "v$V" -m "v$V" origin/main && git push origin "v$V"
```

**A pushed tag is never moved, deleted or reused.** A fault in the code or the workflow after the tag: fix it on `dev`,
take the next patch version and start again at step 0.

Do not watch the run. Look once, about 25 minutes later:

```sh
gh run list --workflow Release --branch "v$V" -L 1
gh release view "v$V"
```

#### No runner after the tag

`dist` publishes only when every build job has passed, so one macOS job without a runner holds back all files. Check
the jobs as in step 3. For 0 steps, run `gh run rerun <id> --failed` at most three times, each after the run has ended:
at once, one hour later, and three hours after that.

Still no runner: stop. Keep the tag and the macOS target, and do not make the release by hand. Come back once a day and
rerun once. A release with only the Windows and Linux files is the maintainer's explicit decision, never the default.
GitHub allows reruns for 30 days after the first run; after that, release the next patch version.

### 7. Check the release assets

```sh
dir=$(mktemp -d)
gh release download "v$V" -D "$dir"
(cd "$dir" && sha256sum -c ./*.sha256 && ls)
```

Every checksum prints `OK`, and the list is these 20 files:

- Installers: `sstem-installer.sh`, `sstem-installer.ps1`
- Desktop app installer for Windows, with a `.sha256`: `Stem_X.Y.Z_x64-setup.exe`. It is unsigned, so Windows
  SmartScreen warns when it is started: choose "More info", then "Run anyway"
- Archives used by the installers, each with a `.sha256`: `sstem-aarch64-apple-darwin.tar.xz`,
  `sstem-x86_64-pc-windows-msvc.zip`, `sstem-x86_64-unknown-linux-gnu.tar.xz`
- Archives used by the package managers, each with a `.sha256`: `sstem-packaged-aarch64-apple-darwin.tar.gz`,
  `sstem-packaged-x86_64-pc-windows-msvc.zip`, `sstem-packaged-x86_64-unknown-linux-gnu.tar.gz`
- `source.tar.gz` with its `.sha256`, `sha256.sum`, `dist-manifest.json`

Then do rows 1 and 2 of the [manual list](#manual-list), and the other rows that apply.

### 8. crates.io

Not run for any release yet, and not part of the GitHub release. Needs a crates.io account with a verified email. From a clean checkout of the tag:

```sh
git switch --detach "v$V"
cargo login
cargo package --workspace --locked
```

**Cannot be undone.**

```sh
cargo publish --workspace --locked
```

Cargo publishes the six crates in dependency order, but not atomically. If it stops part way, publish only the
missing ones with `cargo publish -p <crate> --locked`, in this order: `sstem-dsp`, `sstem-engine`,
`sstem-runtime`, `sstem-core`, `sstem-batch`, `sstem`.

Afterwards return to your branch with `git switch -`.

### 9. Render the manifests

With `$dir` from step 7:

```sh
node packaging/render.mjs --version "$V" --checksums "$dir" --out packaging/out
winget validate --manifest packaging/out/winget
```

Commit `packaging/out/` and merge to `dev`, so the Mac and Linux machines can use it. If a channel check below fails,
fix `packaging/templates/`, not `packaging/out/`, and render again.

### 10. Channels

Not run for any release yet, and not part of the GitHub release. All four install the `sstem-packaged-*` archives and get yt-dlp and deno as dependencies. Later releases reuse the
repositories and clones below: `git pull` a clone instead of creating or cloning it.

#### Homebrew (not validated yet: validate before you push)

Run the block on Linux first, without `git push`, then all of it on the Mac. The tap
repository `ngtongsheng/homebrew-tap` does not exist yet; create it once:
`gh repo create ngtongsheng/homebrew-tap --public --add-readme`.

```sh
src=$PWD
gh repo clone ngtongsheng/homebrew-tap ../homebrew-tap && cd ../homebrew-tap
mkdir -p Formula && cp "$src/packaging/out/homebrew/sstem.rb" Formula/
git add Formula && git commit -m "sstem $V"

brew tap ngtongsheng/tap "$PWD"               # the local clone, before pushing
brew trust --formula ngtongsheng/tap/sstem
brew style ngtongsheng/tap
brew audit --strict --online --formula ngtongsheng/tap/sstem
brew install ngtongsheng/tap/sstem && brew test ngtongsheng/tap/sstem && sstem doctor

git push                                      # publishes
brew uninstall sstem && brew untap ngtongsheng/tap
cd "$src"
```

#### AUR (`sstem-bin`, not validated yet)

The SSH address and the `master` branch below are **unverified**: check them against the AUR submission guidelines
first. Needs an AUR account with your SSH key. Validate on Arch before you push:

```sh
tmp=$(mktemp -d) && cp packaging/out/aur/PKGBUILD "$tmp/"
(cd "$tmp" && makepkg -si)
(cd "$tmp" && makepkg --printsrcinfo) | diff - packaging/out/aur/.SRCINFO   # no output
sstem doctor && sudo pacman -R sstem-bin
```

Then publish:

```sh
git clone ssh://aur@aur.archlinux.org/sstem-bin.git ../sstem-aur
cp packaging/out/aur/PKGBUILD packaging/out/aur/.SRCINFO ../sstem-aur/
cd ../sstem-aur && git add PKGBUILD .SRCINFO && git commit -m "sstem $V" && git push origin HEAD:master
```

#### winget (submission not validated yet)

Test the local manifest first. Enabling local manifests needs an administrator terminal; the setting name
`LocalManifestFiles` is **unverified**.

```powershell
winget settings --enable LocalManifestFiles
winget install --manifest packaging/out/winget
sstem --version
winget uninstall --manifest packaging/out/winget
winget settings --disable LocalManifestFiles
```

Then open the pull request to `microsoft/winget-pkgs`. Passing the manifest directory to `submit` is **unverified**.
Without `--token` it asks you to sign in to GitHub, which keeps the token out of your shell history.

```powershell
winget install Microsoft.WingetCreate
wingetcreate submit --prtitle "ngtongsheng.sstem version X.Y.Z" packaging/out/winget
```

#### scoop (not validated yet)

Create the bucket once: `gh repo create ngtongsheng/scoop-bucket --public --add-readme`. Test, then publish:

```powershell
scoop install .\packaging\out\scoop\sstem.json
sstem --version
scoop uninstall sstem

gh repo clone ngtongsheng/scoop-bucket ..\scoop-bucket
New-Item -ItemType Directory -Force ..\scoop-bucket\bucket
Copy-Item packaging\out\scoop\sstem.json ..\scoop-bucket\bucket\
git -C ..\scoop-bucket add bucket
git -C ..\scoop-bucket commit -m "sstem X.Y.Z"
git -C ..\scoop-bucket push
```

Users then run `scoop bucket add sstem https://github.com/ngtongsheng/scoop-bucket` and `scoop install sstem`.
Scoop only suggests the Visual C++ redistributable, so tell them it is required: `scoop bucket add extras`,
`scoop install extras/vcredist2022`.

#### After the channels accept

Add each package-manager install line to `README.md` once that channel is live.

### 11. Install on this computer

From the tag, then back to your branch. This installs the command and the agent skill; Stem has its own installer.

```sh
git switch --detach "v$V"
bash scripts/install.sh
git switch -
```

## Manual list

At most 10 checks that need ears, eyes or hardware; everything else belongs in `scripts/check.sh` or the smoke tests. A
person does them. A release waits for a check only when the change since the last tag touches its files; the release
notes name the checks that were skipped. Rows 1 and 2 need the published files, so they are done after the release
([commands](smoke-test.md#manual-checks)).

| # | Do | Expect | Files |
|---|---|---|---|
| 1 | Run the installer one-liner on Linux, macOS and Windows, then `sstem --version` in a new shell | The new version | `dist-workspace.toml`, `.github/workflows/release.yml` |
| 2 | On a machine without Rust, yt-dlp or deno: install, run `sstem doctor` and split a YouTube link | Models, libraries and tools download on their own, and both stems play | `crates/sstem-runtime/` |
| 3 | Install Stem with its installer and start it | It installs for this user with no administrator prompt and opens the main screen | `app/src-tauri/tauri.conf.json`, `.github/workflows/build-app.yml` |
| 4 | Split a song in Stem and play it, with mute and solo | Vocals and backing sound right and stay in time | `crates/sstem-core/`, `crates/sstem-dsp/`, `crates/sstem-engine/`, `app/src-tauri/src/worker.rs`, `app/src-tauri/src/stem_audio.rs`, `app/src/player/` |
| 5 | Export separate stems and one mixed file, then open them in another player | The files play; the mix sounds as it did in Stem | `app/src-tauri/src/export.rs`, `app/src-tauri/src/export_turns.rs`, `app/src/components/export-popup.tsx` |
| 6 | Choose another cache folder in Settings, restart Stem and split a song | Downloads land in the new folder | `app/src-tauri/src/cache_folder.rs`, `app/src-tauri/src/cache_use.rs`, `crates/sstem-runtime/src/cache.rs` |
| 7 | On a PC without an NVIDIA card, choose "Fast" in Stem and split a song | The split runs on the CPU and finishes | `crates/sstem-runtime/src/plan.rs`, `crates/sstem-runtime/src/gpu.rs`, `app/src-tauri/src/gpu.rs` |
