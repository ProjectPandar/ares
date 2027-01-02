import { copyFileSync, existsSync, mkdirSync, readdirSync, rmSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

// Emboss text fonts and their licence are copied from the OrcaSlicer checkout at build time,
// like the OpenSCAD libraries. They are not stored in this repository.
const orca = process.env.ORCA_SLICER_DIR ?? fileURLToPath(new URL("../../../OrcaSlicer/", import.meta.url));
const source = join(orca, "resources", "fonts");
const outDir = fileURLToPath(new URL("../public/fonts/", import.meta.url));

export function ensureEmbossFonts() {
  if (!existsSync(source)) {
    throw new Error(`Emboss font source not found at ${source}; set ORCA_SLICER_DIR to the OrcaSlicer checkout`);
  }
  rmSync(outDir, { recursive: true, force: true });
  mkdirSync(outDir, { recursive: true });
  for (const entry of readdirSync(source).sort()) {
    if (/\.(ttf|ttc|otf|txt)$/i.test(entry)) copyFileSync(join(source, entry), join(outDir, entry));
  }
}

if (process.argv[1] === fileURLToPath(import.meta.url)) ensureEmbossFonts();
