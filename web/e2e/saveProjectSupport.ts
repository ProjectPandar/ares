import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import { mkdirSync, readFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { unzipSync } from "fflate";
import { oraclePath } from "./oracleEnv";
import { shownTab } from "./shownTab";

const root = fileURLToPath(new URL("../../", import.meta.url));
const status = (page: Page) => page.getByTestId("status");
const fileMenu = (page: Page) => page.getByRole("button", { name: "File", exact: true });
const saveItem = (page: Page, name: string) => page.getByRole("menuitem", { name, exact: true });

export async function openProject(page: Page, project: string | Buffer) {
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  await page.getByTestId("import-input").setInputFiles(
    typeof project === "string"
      ? project
      : {
          name: "Brackets.3mf",
          mimeType: "model/3mf",
          buffer: project,
        },
  );
  await expect(status(page)).toHaveText("Ready to slice", { timeout: 60_000 });
}

export async function downloadProject(page: Page, label: string, destination: string, filename = "Brackets.3mf") {
  await fileMenu(page).click();
  const save = saveItem(page, label);
  await expect(save).toBeVisible({ timeout: 5_000 });
  await expect(save).toBeEnabled();
  const downloadEvent = page.waitForEvent("download");
  await save.click();
  if (label === "Save Project as…") {
    const dialog = page.getByRole("dialog", { name: "Save file as" });
    await expect(dialog).toBeVisible();
    await dialog.getByRole("textbox", { name: "Project name" }).fill(filename.replace(/\.3mf$/i, ""));
    await dialog.getByRole("button", { name: "Save", exact: true }).click();
  }
  const download = await downloadEvent;
  expect(download.suggestedFilename()).toBe(filename);
  await download.saveAs(destination);
}

type Geometry = {
  objects: { name: string; instances: { printable: boolean; matrix: number[] }[] }[];
  plates: number[][][];
};
export async function geometry(page: Page): Promise<Geometry> {
  const { objects, plates } = JSON.parse(
    (await shownTab(page).locator(".viewport").getAttribute("data-instances"))!,
  ) as Geometry;
  return { objects, plates };
}

const PICTURE_MEMBER = /^Metadata\/(?:plate|plate_no_light|top|pick)_\d+(?:_small)?\.png$/;
/** What names the plate pictures: the browser saves them, the reference project has none. */
const PICTURE_REFERENCES: Record<string, RegExp> = {
  "Metadata/model_settings.config":
    /^\s*<metadata key="(?:thumbnail_file|thumbnail_no_light_file|top_file|pick_file)"[^>]*\/>\r?\n/gm,
  "_rels/.rels": /^\s*<Relationship Target="\/Metadata\/plate_\d+(?:_small)?\.png"[^>]*\/>\r?\n/gm,
  "3D/3dmodel.model": /^\s*<metadata name="Thumbnail_(?:Middle|Small)">[^<]*<\/metadata>\r?\n/gm,
};

export function comparedMembers(path: string, nativeReExport = false) {
  const members = Object.entries(unzipSync(readFileSync(path)))
    .filter(([name]) => !(nativeReExport && PICTURE_MEMBER.test(name)))
    .map(([name, contents]) => {
      const references = nativeReExport ? PICTURE_REFERENCES[name] : undefined;
      const bytes = references ? Buffer.from(Buffer.from(contents).toString("utf8").replace(references, "")) : contents;
      const hash = createHash("sha256").update(bytes).digest("hex");
      if (!nativeReExport || name !== "Metadata/model_settings.config") return [name, hash] as const;

      // bbs_3mf.cpp iterates a pointer-keyed map when emitting this run of object records.
      const parts = Buffer.from(bytes)
        .toString("latin1")
        .split(/(?<=^  )(<object [^\n]*>\n[\s\S]*?^  <\/object>)(?=\n)/m);
      const outside = parts.filter((_, index) => index % 2 === 0);
      if (outside.slice(1, -1).some((gap) => /[^\t\n\r ]/.test(gap))) return [name, hash] as const;
      return [name, { outside, records: parts.filter((_, index) => index % 2 === 1).sort() }] as const;
    });
  const objects = /^3D\/Objects\/[^/]+\.model$/;
  return {
    ordered: members.filter(([name]) => !objects.test(name)),
    objects: members.filter(([name]) => objects.test(name)).sort(([left], [right]) => left.localeCompare(right)),
  };
}

export function nativeExport(project: string, destination: string, leg: "official" | "seeded") {
  const variable = leg === "official" ? "ORCA_APPDIR" : "ORCA_REPLAY_BIN";
  if (!oraclePath(variable, `${leg} OrcaSlicer 2.5.0`, "the pinned 3MF export reference")) return false;
  const work = resolve(destination, "..");
  mkdirSync(work, { recursive: true });
  const script = leg === "official" ? "orca-parity.sh" : "orca-seeded-parity.sh";
  const cpu = /^Cpus_allowed_list:\s*(\d+)/m.exec(readFileSync("/proc/self/status", "utf8"))![1];
  const argv = ["--arrange", "0", "--orient", "0", "--outputdir", work, "--export-3mf", "exported.3mf", project];
  execFileSync(join(root, "scripts", script), argv, {
    cwd: work,
    env: { ...process.env, ORCA_REPLAY_CPU: cpu, ORCA_REPLAY_SEED: "0" },
    stdio: ["ignore", "pipe", "pipe"],
  });
  return true;
}

export async function installPrinters(page: Page, checkbox = "Bambu Lab X1 Carbon") {
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  await page.getByRole("button", { name: "Printer preset", exact: true }).click();
  await page.getByRole("option", { name: "Select/Remove printers (system presets)" }).click();
  const printers = page.getByRole("dialog", { name: "Printer Selection" });
  await printers.getByRole("checkbox", { name: checkbox, exact: true }).check();
  await printers.getByRole("button", { name: "Confirm" }).click();
  await expect(printers).toHaveCount(0, { timeout: 60_000 });
}
