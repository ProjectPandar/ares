import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { strFromU8, strToU8, unzipSync, zipSync } from "fflate";

const repositoryRoot = fileURLToPath(new URL("../../", import.meta.url));
export const FIXTURE = "tests/parity/orca_cli_ender3.3mf";
/** The asymmetric prism of `plater_rotation_pivot.rs`: the triangle (0, 0), (20, 0), (10, 16), 10 high. */
const PRISM = `<mesh><vertices><vertex x="0" y="0" z="0"/><vertex x="20" y="0" z="0"/><vertex x="10" y="16" z="0"/><vertex x="0" y="0" z="10"/><vertex x="20" y="0" z="10"/><vertex x="10" y="16" z="10"/></vertices><triangles><triangle v1="0" v2="2" v3="1"/><triangle v1="3" v2="4" v3="5"/><triangle v1="0" v2="1" v3="4"/><triangle v1="0" v2="4" v3="3"/><triangle v1="2" v2="0" v3="3"/><triangle v1="2" v2="3" v3="5"/><triangle v1="1" v2="2" v3="5"/><triangle v1="1" v2="5" v3="4"/></triangles></mesh>`;

/** The Ender-3 project with its cube replaced by the prism, its build item at `item`. */
export function prismProject(item: string): Uint8Array<ArrayBuffer> {
  const entries = unzipSync(readFileSync(`${repositoryRoot}${FIXTURE}`));
  const mesh = strFromU8(entries["3D/Objects/cube10.stl_1.model"]);
  entries["3D/Objects/cube10.stl_1.model"] = strToU8(
    mesh.slice(0, mesh.indexOf("<mesh>")) + PRISM + mesh.slice(mesh.indexOf("</mesh>") + "</mesh>".length),
  );
  entries["3D/3dmodel.model"] = strToU8(
    strFromU8(entries["3D/3dmodel.model"]).replace('transform="1 0 0 0 1 0 0 0 1 110 110 5"', `transform="${item}"`),
  );
  return zipSync(entries) as Uint8Array<ArrayBuffer>;
}
