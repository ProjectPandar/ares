import { spawnSync } from "node:child_process";
import { mkdirSync, readdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import type { CutDowel } from "@ares-slicer/wasm";
import { expect, type Page } from "@playwright/test";
import { strFromU8, unzipSync } from "fflate";
import { normalize, WINDOW_AMS_COUNTS } from "./orcaGcode";
import { columnMajor, meshSha1, type PublicScene } from "./planarCutOracle";
import type { runCut } from "./cutProbe";
import { setConfigLine } from "./selectedPresetLines";

export const lanes = ["official", "seeded"] as const;
type Lane = (typeof lanes)[number];
type NativeObject = ReturnType<typeof runCut>["receipt"]["objects"][number];
const root = fileURLToPath(new URL("../../", import.meta.url));
const close = (values: number[]) => values.map((value) => expect.closeTo(value, 6));

export function expectFamilyScene(scene: PublicScene, native: NativeObject[]) {
  expect(
    scene.objects.map(({ name, instances, volumes }) => ({
      name,
      instances: instances.map(({ matrix }) => matrix),
      volumes: volumes.map((volume) => ({
        name: volume.name,
        type: volume.type,
        matrix: volume.matrix,
        mesh: meshSha1(scene, volume),
        vertices: volume.vertexCount,
        triangles: volume.indexCount / 3,
      })),
    })),
  ).toEqual(
    native.map(({ name, instances, volumes }) => ({
      name,
      instances: instances.map((matrix) => close(columnMajor(matrix))),
      volumes: volumes.map((volume) => ({
        name: volume.name,
        type: volume.model_part ? "ModelPart" : "NegativeVolume",
        matrix: close(columnMajor(volume.transform)),
        mesh: volume.mesh_sha1_f32le_indices_u32le,
        vertices: volume.vertices,
        triangles: volume.triangles,
      })),
    })),
  );
  expect(scene.plates.find(({ id }) => id === 1)?.instances).toEqual(
    scene.objects.map(({ instances }) => instances[0].id),
  );
}

export async function familyArchive(page: Page, path: string) {
  const members = ["3D/3dmodel.model", "Metadata/model_settings.config", "Metadata/cut_information.xml"];
  const files = unzipSync(readFileSync(path), { filter: (entry) => members.includes(entry.name) });
  const documents = members.map((name) => {
    expect(files[name], `${path}: ${name}`).toBeDefined();
    return strFromU8(files[name]);
  });
  return page.evaluate((sources) => {
    const parser = new DOMParser();
    const [model, settings, cut] = sources.map((xml) => parser.parseFromString(xml, "application/xml"));
    const metadata = (element: Element, key: string) =>
      element.querySelector(`metadata[key="${key}"]`)!.getAttribute("value");
    const attributes = (element: Element) =>
      Object.fromEntries(Array.from(element.attributes, ({ name, value }) => [name, value]));
    const plate = Array.from(settings.querySelectorAll("config > plate")).find(
      (element) => metadata(element, "plater_id") === "1",
    )!;
    const instances = Array.from(plate.querySelectorAll("model_instance"), (item) => ({
      objectId: metadata(item, "object_id"),
      instanceId: metadata(item, "instance_id"),
      identifyId: metadata(item, "identify_id"),
    }));
    const build = Array.from(model.querySelectorAll("build > item"), (item) => item.getAttribute("objectid")!);
    const kinds = build.map((objectId) => {
      const config = settings.querySelector(`config > object[id="${objectId}"]`)!;
      const object = model.querySelector(`resources > object[id="${objectId}"]`)!;
      return Array.from(object.querySelectorAll("components > component"), (component) => {
        const id = component.getAttribute("objectid");
        return config.querySelector(`part[id="${id}"]`)!.getAttribute("subtype");
      });
    });
    const records = Array.from(cut.querySelectorAll("objects > object"), (object) => ({
      ordinal: object.getAttribute("id"),
      identity: attributes(object.querySelector("cut_id")!),
      connectors: Array.from(object.querySelectorAll("connectors > connector"), attributes),
    }));
    return { kinds, records, build, instances };
  }, documents);
}

export async function expectFamilyArchive(
  page: Page,
  path: string,
  retainedId?: string,
  dowels: readonly Pick<CutDowel, "radiusTolerance" | "heightTolerance">[] = [
    { radiusTolerance: 0.25, heightTolerance: 0.5 },
  ],
) {
  const { kinds, records, build, instances } = await familyArchive(page, path);
  const half = ["normal_part", ...dowels.map(() => "negative_part")];
  const memberCount = 2 + dowels.length;
  expect(kinds).toEqual([half, half, ...dowels.map(() => ["normal_part"])]);
  expect(records).toHaveLength(memberCount);
  const id = records[0].identity.id;
  expect(id).toMatch(/^[1-9]\d*$/);
  if (retainedId !== undefined) expect(id).toBe(retainedId);
  const connector = ({ radiusTolerance, heightTolerance }: (typeof dowels)[number], ordinal: number) => ({
    volume_id: String(ordinal),
    type: "1",
    r_tolerance: String(radiusTolerance),
    h_tolerance: String(heightTolerance),
  });
  const holes = dowels.map((dowel, index) => connector(dowel, index + 1));
  const pins = dowels.map((dowel) => [connector(dowel, 0)]);
  expect(records).toEqual(
    [holes, holes, ...pins].map((connectors, index) => ({
      ordinal: String(index + 1),
      identity: { id, check_sum: String(memberCount), connectors_cnt: String(dowels.length) },
      connectors,
    })),
  );
  expect(instances).toHaveLength(memberCount);
  const identifyIds = build.map(
    (objectId) =>
      instances.find((instance) => instance.objectId === objectId && instance.instanceId === "0")!.identifyId!,
  );
  expect(identifyIds).toEqual(Array.from({ length: memberCount }, () => expect.stringMatching(/^\d+$/)));
  expect(new Set(identifyIds).size).toBe(memberCount);
  return { id, identifyIds };
}

function runNative(project: string, lane: Lane, work: string, action: string[], expectedStatus = 0) {
  mkdirSync(work, { recursive: true });
  const script = lane === "official" ? "orca-parity.sh" : "orca-seeded-parity.sh";
  const cpu = /^Cpus_allowed_list:\s*(\d+)/m.exec(readFileSync("/proc/self/status", "utf8"))![1];
  const args = ["--arrange", "0", "--orient", "0", "--outputdir", work, ...action, project];
  const run = spawnSync(join(root, "scripts", script), args, {
    cwd: work,
    env: { ...process.env, ORCA_REPLAY_CPU: cpu, ORCA_REPLAY_SEED: "0" },
    encoding: "utf8",
    timeout: 120_000,
  });
  writeFileSync(join(work, "argv.json"), JSON.stringify({ script, args, status: run.status }));
  writeFileSync(join(work, "stdout"), run.stdout ?? "");
  writeFileSync(join(work, "stderr"), run.stderr ?? "");
  expect(run.error).toBeUndefined();
  expect(run.status, `${lane} ${action.join(" ")} ${project}`).toBe(expectedStatus);
}

export function nativeReadback(project: string, lane: Lane, work: string) {
  runNative(project, lane, work, ["--export-3mf", "reopened.3mf"]);
  return join(work, "reopened.3mf");
}

/**
 * The Native CLI slice of one member of `project` as the plater slices it after opening the file: the plater drops a
 * one-part object by `-min_z` (Plater.cpp:10015, ModelObject::ensure_on_bed, Model.cpp:1909-1934), here the last digit
 * of the float heights, which the CLI does with --ensure-on-bed (OrcaSlicer.cpp:6332-6338), and it keeps empty AMS
 * tables where the CLI puts in one AMS per nozzle (OrcaSlicer.cpp:7001-7026).
 */
export function nativeMember(project: string, lane: Lane, work: string, skip: string[]) {
  // OrcaSlicer.cpp:6582–6618: use loaded identify IDs to mark the two other instances nonprintable.
  runNative(project, lane, work, ["--ensure-on-bed", "--skip-objects", skip.join(","), "--slice", "1"]);
  const lines = normalize(readFileSync(join(work, "plate_1.gcode"), "utf8"), "OrcaSlicer").split("\n");
  setConfigLine(lines, "extruder_ams_count", WINDOW_AMS_COUNTS);
  const gcode = lines.join("\n");
  expect(gcode).toContain(";TYPE:Outer wall");
  return gcode;
}

export function nativeMemberWithEmptyFirstLayer(project: string, lane: Lane, work: string, skip: string) {
  runNative(project, lane, work, ["--skip-objects", skip, "--slice", "1"], 156);
  expect(JSON.parse(readFileSync(join(work, "result.json"), "utf8"))).toMatchObject({
    plate_index: 1,
    return_code: -100,
    error_string: expect.stringMatching(/empty first layer/i),
  });
  expect(readdirSync(work).filter((name) => name.endsWith(".gcode"))).toEqual([]);
}
