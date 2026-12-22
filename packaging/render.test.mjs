import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { cpSync, existsSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";

const here = import.meta.dirname;
const hashes = {
  "aarch64-apple-darwin.tar.gz": "a".repeat(64),
  "x86_64-pc-windows-msvc.zip": "b".repeat(64),
  "x86_64-unknown-linux-gnu.tar.gz": "c".repeat(64),
};

function setup(t) {
  const dir = mkdtempSync(join(tmpdir(), "riff-stem-packaging-"));
  t.after(() => rmSync(dir, { recursive: true, force: true }));
  for (const [asset, hash] of Object.entries(hashes)) {
    const name = `riff-stem-packaged-${asset}`;
    writeFileSync(join(dir, `${name}.sha256`), `${hash}  ${name}\n`);
  }
  return dir;
}

function render(dir, script = join(here, "render.mjs")) {
  const args = ["--version", "1.2.3", "--checksums", dir, "--out", join(dir, "out")];
  return spawnSync(process.execPath, [script, ...args], { encoding: "utf8" });
}

test("renders all four channels", (t) => {
  const dir = setup(t);
  const run = render(dir);
  assert.equal(run.status, 0, run.stderr);
  const read = (path) => readFileSync(join(dir, "out", path), "utf8");

  const [mac, windows, linux] = Object.values(hashes);
  const formula = read("homebrew/riff-stem.rb");
  assert.ok(formula.includes(mac) && formula.includes(linux));
  assert.ok(formula.includes("/v1.2.3/riff-stem-packaged-aarch64-apple-darwin.tar.gz"));
  assert.ok(read("winget/ngtongsheng.riff-stem.installer.yaml").includes(windows));

  const scoop = JSON.parse(read("scoop/riff-stem.json"));
  assert.equal(scoop.version, "1.2.3");
  assert.equal(scoop.architecture["64bit"].hash, windows);
  // Scoop's own placeholders must survive rendering.
  assert.ok(scoop.autoupdate.architecture["64bit"].url.includes("/v$version/"));

  const pkgbuild = read("aur/PKGBUILD");
  assert.match(pkgbuild, /^pkgver=1\.2\.3$/m);
  assert.ok(pkgbuild.includes(linux));
  const srcinfo = read("aur/.SRCINFO");
  assert.ok(srcinfo.includes(`sha256sums_x86_64 = ${linux}`));
  assert.ok(srcinfo.includes("pkgver = 1.2.3"));
});

test("a missing checksum fails and writes nothing", (t) => {
  const dir = setup(t);
  rmSync(join(dir, "riff-stem-packaged-x86_64-pc-windows-msvc.zip.sha256"));
  const run = render(dir);
  assert.equal(run.status, 1);
  assert.match(run.stderr, /x86_64-pc-windows-msvc/);
  assert.equal(existsSync(join(dir, "out")), false);
});

test("a malformed checksum fails", (t) => {
  const dir = setup(t);
  writeFileSync(join(dir, "riff-stem-packaged-aarch64-apple-darwin.tar.gz.sha256"), "abc123\n");
  const run = render(dir);
  assert.equal(run.status, 1);
  assert.match(run.stderr, /not a sha256 checksum/);
});

test("a leftover token fails and writes nothing", (t) => {
  const dir = setup(t);
  cpSync(join(here, "render.mjs"), join(dir, "render.mjs"));
  cpSync(join(here, "templates"), join(dir, "templates"), { recursive: true });
  writeFileSync(join(dir, "templates", "bad.txt"), "{{sha256:sparc-unknown-none}}\n");
  const run = render(dir, join(dir, "render.mjs"));
  assert.equal(run.status, 1);
  assert.match(run.stderr, /token left over/);
  assert.equal(existsSync(join(dir, "out")), false);
});
