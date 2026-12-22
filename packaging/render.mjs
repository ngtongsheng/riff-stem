// Fills packaging/templates with one release's version and checksums (D7).
// Usage: node packaging/render.mjs --version <x.y.z> --checksums <dir> --out <dir>
import { mkdirSync, readdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join, relative, resolve } from "node:path";
import { parseArgs } from "node:util";

// Archive type per target, as named by .github/workflows/build-packaged.yml.
const archives = {
  "aarch64-apple-darwin": "tar.gz",
  "x86_64-pc-windows-msvc": "zip",
  "x86_64-unknown-linux-gnu": "tar.gz",
};

function readChecksum(dir, target) {
  const file = join(dir, `riff-stem-packaged-${target}.${archives[target]}.sha256`);
  // sha256sum format: "<hash>  <file name>".
  const [hash] = readFileSync(file, "utf8").trim().split(/\s+/);
  if (!/^[0-9a-f]{64}$/i.test(hash)) {
    throw new Error(`${file}: not a sha256 checksum: "${hash}"`);
  }
  return hash.toLowerCase();
}

function render(templates, values) {
  return readdirSync(templates, { recursive: true, withFileTypes: true })
    .filter((entry) => entry.isFile())
    .map((entry) => {
      const source = join(entry.parentPath, entry.name);
      let text = readFileSync(source, "utf8");
      for (const [token, value] of values) {
        text = text.replaceAll(`{{${token}}}`, value);
      }
      const leftover = text.match(/\{\{.*/);
      if (leftover) {
        throw new Error(`${source}: token left over: ${leftover[0]}`);
      }
      return [relative(templates, source), text];
    });
}

function main() {
  const { values: args } = parseArgs({
    options: {
      version: { type: "string" },
      checksums: { type: "string" },
      out: { type: "string" },
    },
  });
  const { version, checksums, out } = args;
  if (!version || !checksums || !out) {
    throw new Error("usage: render.mjs --version <x.y.z> --checksums <dir> --out <dir>");
  }
  // No leading "v" or pre-release suffix: AUR's pkgver cannot hold "-".
  if (!/^\d+\.\d+\.\d+$/.test(version)) {
    throw new Error(`--version must be x.y.z, got "${version}"`);
  }

  const values = [["version", version]];
  for (const target of Object.keys(archives)) {
    values.push([`sha256:${target}`, readChecksum(checksums, target)]);
  }

  // Everything renders before anything is written, so a failure leaves no partial output.
  for (const [path, text] of render(join(import.meta.dirname, "templates"), values)) {
    const destination = resolve(out, path);
    mkdirSync(dirname(destination), { recursive: true });
    writeFileSync(destination, text);
  }
}

try {
  main();
} catch (error) {
  console.error(error instanceof Error ? error.message : error);
  process.exitCode = 1;
}
