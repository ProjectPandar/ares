import { copyFileSync, existsSync, mkdirSync } from "node:fs";
import { fileURLToPath } from "node:url";

// `GUI_Factories.cpp:645-663`: the bundled handy models under <resources>/handy_models.
const SOURCE = fileURLToPath(new URL("../../../OrcaSlicer/resources/handy_models/", import.meta.url));
const OUT = fileURLToPath(new URL("../public/handy-models/", import.meta.url));
const FILES = [
  "3DBenchy.drc",
  "calicat.drc",
  "ksr_fdmtest_v4.drc",
  "OrcaBadge.3mf",
  "OrcaCube_v2.drc",
  "OrcaPlug_v2.drc",
  "OrcaSliced.3mf",
  "Orca_stringhell.drc",
  "OrcaToleranceTest.drc",
  "Stanford_Bunny.drc",
  "Voron_Design_Cube_v7.drc",
];

export function ensureHandyModels() {
  mkdirSync(OUT, { recursive: true });
  for (const name of FILES) {
    const source = `${SOURCE}${name}`;
    if (!existsSync(source))
      throw new Error(`Missing handy model ${source}; is the OrcaSlicer resources tree present?`);
    copyFileSync(source, `${OUT}${name}`);
  }
}
