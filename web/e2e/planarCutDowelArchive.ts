import { spawnSync } from "node:child_process";
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { strFromU8, unzipSync } from "fflate";
import { normalize } from "./orcaGcode";
import { columnMajor, meshSha1, type nativeCut, type PublicScene } from "./planarCutOracle";

export const lanes = ["official", "seeded"] as const;
type Lane = (typeof lanes)[number];
type NativeObject = ReturnType<typeof nativeCut>["receipt"]["objects"][number];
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

export async function expectFamilyArchive(page: Page, path: string, retainedId?: string) {
  const { kinds, records, build, instances } = await familyArchive(page, path);
  expect(kinds).toEqual([["normal_part", "negative_part"], ["normal_part", "negative_part"], ["normal_part"]]);
  expect(records).toHaveLength(3);
  const id = records[0].identity.id;
  expect(id).toMatch(/^[1-9]\d*$/);
  if (retainedId !== undefined) expect(id).toBe(retainedId);
  expect(records).toEqual(
    ["1", "1", "0"].map((volume_id, index) => ({
      ordinal: String(index + 1),
      identity: { id, check_sum: "3", connectors_cnt: "1" },
      connectors: [{ volume_id, type: "1", r_tolerance: "0.25", h_tolerance: "0.5" }],
    })),
  );
  expect(instances).toHaveLength(3);
  const identifyIds = build.map(
    (objectId) =>
      instances.find((instance) => instance.objectId === objectId && instance.instanceId === "0")!.identifyId!,
  );
  expect(identifyIds).toEqual(Array.from({ length: 3 }, () => expect.stringMatching(/^\d+$/)));
  expect(new Set(identifyIds).size).toBe(3);
  return { id, identifyIds };
}

function runNative(project: string, lane: Lane, work: string, action: string[]) {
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
  expect(run.status, `${lane} ${action.join(" ")} ${project}`).toBe(0);
}

export function nativeReadback(project: string, lane: Lane, work: string) {
  runNative(project, lane, work, ["--export-3mf", "reopened.3mf"]);
  return join(work, "reopened.3mf");
}

export function nativeMember(project: string, lane: Lane, work: string, skip: string[]) {
  // OrcaSlicer.cpp:6582–6618: use loaded identify IDs to mark the two other instances nonprintable.
  runNative(project, lane, work, ["--skip-objects", skip.join(","), "--slice", "1"]);
  const gcode = normalize(readFileSync(join(work, "plate_1.gcode"), "utf8"), "OrcaSlicer");
  expect(gcode).toContain(";TYPE:Outer wall");
  return gcode;
}
