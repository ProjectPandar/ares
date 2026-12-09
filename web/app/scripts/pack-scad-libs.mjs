import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import {
  existsSync,
  mkdirSync,
  mkdtempSync,
  readdirSync,
  readFileSync,
  rmSync,
  statSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { join, relative } from "node:path";
import { fileURLToPath } from "node:url";
import { zipSync } from "fflate";

// ARD-0095: Ares-written ZIP members use fixed DOS epoch 1980-01-01 00:00:00 and deterministic member order.
const DOS_EPOCH = new Date("1980-01-01T00:00:00Z");
const USER_AGENT =
  "Mozilla/5.0 (compatible; Google-Agent; +https://developers.google.com/crawling/docs/crawlers-fetchers/google-agent)";

const LIBRARIES = [
  {
    name: "MCAD",
    url: "https://codeload.github.com/openscad/MCAD/tar.gz/bd0a7ba3f042bfbced5ca1894b236cea08904e26",
    tarSha256: "1f7003bf1bdfe9c7e5898eb5e82c54834b156569e79da97d906f3bbcf7c5549c",
    keep: (rel) => /\.(scad|txt|md|license)$/i.test(rel) && !rel.startsWith("tests/"),
  },
  {
    name: "BOSL2",
    url: "https://codeload.github.com/BelfrySCAD/BOSL2/tar.gz/8158a70535ac09fd6d84235a168610f941e10217",
    tarSha256: "a7c8b0cb57cfda6a62661c24a43a9b14fd1b7625a3b2d46e763eac5af1b124f8",
    keep: (rel) =>
      /\.(scad|license|md)$/i.test(rel) &&
      !rel.startsWith("examples/") &&
      !rel.startsWith("tests/") &&
      !rel.startsWith("docs/"),
  },
];

const outDir = fileURLToPath(new URL("../public/openscad/libraries/", import.meta.url));
const stampPath = join(outDir, "manifest.json");

function sha256(bytes) {
  return createHash("sha256").update(bytes).digest("hex");
}

function collectSortedFiles(root, dir, filter, found = []) {
  for (const entry of readdirSync(dir).sort()) {
    if (entry === ".git") continue;
    const full = join(dir, entry);
    const rel = relative(root, full).replaceAll("\\", "/");
    if (statSync(full).isDirectory()) collectSortedFiles(root, full, filter, found);
    else if (filter(rel)) found.push([rel, new Uint8Array(readFileSync(full))]);
  }
  return found;
}

function upToDate() {
  if (!existsSync(stampPath)) return false;
  try {
    const manifest = JSON.parse(readFileSync(stampPath, "utf8"));
    return LIBRARIES.every((lib) => {
      const zipFile = join(outDir, `${lib.name}.zip`);
      const rec = manifest[lib.name];
      return (
        rec && rec.tarSha256 === lib.tarSha256 && existsSync(zipFile) && sha256(readFileSync(zipFile)) === rec.zipSha256
      );
    });
  } catch {
    return false;
  }
}

export async function ensureOpenScadLibraries() {
  if (upToDate()) return;
  mkdirSync(outDir, { recursive: true });
  const work = mkdtempSync(join(tmpdir(), "ares-scad-libs-"));
  const manifest = {};
  try {
    for (const lib of LIBRARIES) {
      const tarPath = join(work, `${lib.name}.tar.gz`);
      const extractDir = join(work, lib.name);
      mkdirSync(extractDir, { recursive: true });

      const resp = await fetch(lib.url, { headers: { "User-Agent": USER_AGENT } });
      if (!resp.ok) throw new Error(`Failed to fetch ${lib.url}: ${resp.status}`);
      const tarBytes = new Uint8Array(await resp.arrayBuffer());
      const actualSha = sha256(tarBytes);
      if (actualSha !== lib.tarSha256) {
        throw new Error(`${lib.name} tarball SHA-256 mismatch: expected ${lib.tarSha256}, got ${actualSha}`);
      }
      writeFileSync(tarPath, tarBytes);
      execFileSync("tar", ["-xzf", tarPath, "--strip-components=1", "-C", extractDir]);

      const entries = {};
      for (const [rel, data] of collectSortedFiles(extractDir, extractDir, lib.keep)) {
        entries[rel] = [data, { level: 9, mtime: DOS_EPOCH }];
      }
      const zipped = zipSync(entries);
      writeFileSync(join(outDir, `${lib.name}.zip`), zipped);
      manifest[lib.name] = { tarSha256: lib.tarSha256, zipSha256: sha256(zipped), bytes: zipped.byteLength };
    }
    writeFileSync(stampPath, `${JSON.stringify(manifest, null, 2)}\n`);
  } finally {
    rmSync(work, { recursive: true, force: true });
  }
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  await ensureOpenScadLibraries();
}
