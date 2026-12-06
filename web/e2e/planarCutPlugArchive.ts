import { readFileSync } from "node:fs";
import { expect, type Page } from "@playwright/test";
import { strFromU8, unzipSync } from "fflate";

export async function expectPlugArchive(page: Page, path: string, retainedId?: string, connectorCount = 1) {
  const names = ["3D/3dmodel.model", "Metadata/model_settings.config", "Metadata/cut_information.xml"];
  const files = unzipSync(readFileSync(path), { filter: ({ name }) => names.includes(name) });
  const xml = names.map((name) => {
    expect(files[name], `${path}: ${name}`).toBeDefined();
    return strFromU8(files[name]);
  });
  const archive = await page.evaluate((sources) => {
    const parser = new DOMParser();
    const [model, settings, cut] = sources.map((source) => parser.parseFromString(source, "application/xml"));
    const field = (element: Element, key: string) =>
      element.querySelector(`metadata[key="${key}"]`)?.getAttribute("value");
    const attributes = (element: Element) =>
      Object.fromEntries(Array.from(element.attributes, ({ name, value }) => [name, value]));
    const builds = Array.from(model.querySelectorAll("build > item"), (item) => item.getAttribute("objectid"));
    const kinds = builds.map((objectId) => {
      const object = model.querySelector(`resources > object[id="${objectId}"]`)!;
      const config = settings.querySelector(`config > object[id="${objectId}"]`)!;
      return Array.from(object.querySelectorAll("components > component"), (component) =>
        config.querySelector(`part[id="${component.getAttribute("objectid")}"]`)?.getAttribute("subtype"),
      );
    });
    const plate = Array.from(settings.querySelectorAll("config > plate")).find(
      (candidate) => field(candidate, "plater_id") === "1",
    )!;
    const instances = Array.from(plate.querySelectorAll("model_instance"));
    const identifyIds = builds.map((objectId) =>
      field(
        instances.find(
          (instance) => field(instance, "object_id") === objectId && field(instance, "instance_id") === "0",
        )!,
        "identify_id",
      ),
    );
    const records = Array.from(cut.querySelectorAll("objects > object"), (object) => ({
      ordinal: object.getAttribute("id"),
      identity: attributes(object.querySelector("cut_id")!),
      connectors: Array.from(object.querySelectorAll("connectors > connector"), attributes),
    }));
    return { kinds, records, identifyIds };
  }, xml);
  expect(archive.kinds).toEqual(
    ["negative_part", "normal_part"].map((kind) => ["normal_part", ...Array<string>(connectorCount).fill(kind)]),
  );
  expect(archive.records).toHaveLength(2);
  const id = archive.records[0].identity.id;
  expect(id).toMatch(/^[1-9]\d*$/);
  if (retainedId !== undefined) expect(id).toBe(retainedId);
  expect(archive.records).toEqual(
    ["1", "2"].map((ordinal) => ({
      ordinal,
      identity: { id, check_sum: "2", connectors_cnt: String(connectorCount) },
      connectors: Array.from({ length: connectorCount }, (_, index) => ({
        volume_id: String(index + 1),
        type: "0",
        r_tolerance: "0.25",
        h_tolerance: "0.5",
      })),
    })),
  );
  expect(archive.identifyIds).toEqual([expect.stringMatching(/^\d+$/), expect.stringMatching(/^\d+$/)]);
  expect(new Set(archive.identifyIds).size).toBe(2);
  return { id, identifyIds: archive.identifyIds as string[] };
}
