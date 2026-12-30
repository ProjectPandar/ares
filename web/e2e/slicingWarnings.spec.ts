import { spawnSync } from "node:child_process";
import { mkdirSync, mkdtempSync, readFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { chooseProjectDrop } from "./projectDrop";
import { test } from "./failureDiagnostics";
import { oraclePath } from "./oracleEnv";

const repositoryRoot = fileURLToPath(new URL("../../", import.meta.url));
const artifacts = fileURLToPath(new URL("../../target/web-e2e/slicing-warnings/", import.meta.url));
const CANTILEVER = `${repositoryRoot}tests/parity/ordered-slicing-warnings/cantilever-with-gap.3mf`;
const BELT_BRIM = `${repositoryRoot}tests/parity/belt-brim-fallback/auto-brim-on-first-plate.3mf`;

type Expected = { slicing: string[]; validation: string[] };
const cache = new Map<string, Expected | null>();

function allowedCpu() {
  return /^Cpus_allowed_list:\s*(\d+)/m.exec(readFileSync("/proc/self/status", "utf8"))![1];
}

/** The Native CLI warnings for `project` plate `plate`, from the lane's wrapper (`oracleEnv`). */
function nativeExpected(project: string, plate: number, leg: "official" | "seeded", noCheck: boolean): Expected | null {
  const key = `${leg}:${project}:${plate}:${noCheck}`;
  const cached = cache.get(key);
  if (cached !== undefined) return cached;
  const reference =
    leg === "official"
      ? oraclePath("ORCA_APPDIR", "the official OrcaSlicer extraction", "scripts/orca-parity.sh")
      : oraclePath("ORCA_REPLAY_BIN", "the seeded OrcaSlicer replay", "scripts/orca-seeded-parity.sh");
  if (!reference) {
    cache.set(key, null);
    return null;
  }
  const work = mkdtempSync(`${tmpdir()}/ares-web-warnings-${leg}-`);
  mkdirSync(`${work}/out`, { recursive: true });
  const script = leg === "official" ? "orca-parity.sh" : "orca-seeded-parity.sh";
  const args = [
    "--debug",
    "2",
    "--outputdir",
    "out",
    ...(noCheck ? ["--no-check"] : []),
    "--slice",
    String(plate),
    project,
  ];
  const run = spawnSync(`${repositoryRoot}scripts/${script}`, args, {
    cwd: work,
    encoding: "utf8",
    env: {
      ...process.env,
      ORCA_REPLAY_SEED: "0",
      ORCA_REPLAY_CPU: allowedCpu(),
      ORCA_JOB_APPDIR: `${work}/app`,
      ORCA_250_JOB_APPDIR: `${work}/app`,
      TMPDIR: work,
    },
  });
  expect([0, 156], `Native ${leg} plate ${plate} of ${project}: ${run.stderr}`).toContain(run.status);
  const report = JSON.parse(readFileSync(`${work}/out/result.json`, "utf8")) as {
    warnings?: { text?: string }[];
    sliced_plates?: { warning_message?: string }[];
  };
  const slicing = (report.warnings ?? []).map((warning) => warning.text ?? "").filter(Boolean);
  const plateWarning = report.sliced_plates?.[0]?.warning_message;
  if (plateWarning) slicing.push(plateWarning);
  const log = readFileSync(`${work}/00000.log`, "utf8");
  const validation = log
    .split("\n")
    .filter((line) => line.startsWith("got warnings: "))
    .map((line) => line.slice("got warnings: ".length));
  const expected = { slicing, validation };
  cache.set(key, expected);
  return expected;
}

function expectedForBothLanes(project: string, plate: number, noCheck: boolean): Expected {
  const lanes = (["official", "seeded"] as const).map((leg) => nativeExpected(project, plate, leg, noCheck));
  const present = lanes.filter((value): value is Expected => value !== null);
  expect(present.length, "at least one Native lane is configured").toBeGreaterThan(0);
  for (const lane of present) expect(lane).toEqual(present[0]);
  return present[0];
}

async function open(page: Page, project: string) {
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 30_000 });
  await page.getByTestId("import-input").setInputFiles(project);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
}

async function slice(page: Page) {
  await page.getByRole("navigation").getByRole("button", { name: "Slice plate", exact: true }).click();
  await expect(page.getByTestId("status")).toContainText("Slice complete", { timeout: 240_000 });
}

const warnings = (page: Page) => page.getByTestId("slice-warning");
const plateRow = (page: Page, id: number) => page.getByRole("treeitem", { name: new RegExp(`^Plate ${id}\\b`) });

async function installSliceRelay(page: Page) {
  await page.addInitScript(() => {
    const state = { enabled: false, hold: false, held: false, results: [] as (() => void)[] };
    (window as unknown as { warningRelay: typeof state }).warningRelay = state;
    const slices = new Set<number>();
    const NativeWorker = window.Worker;
    window.Worker = class extends NativeWorker {
      constructor(...args: ConstructorParameters<typeof Worker>) {
        super(...args);
        this.addEventListener("message", (event) => {
          const data = event.data as { id?: number; status?: unknown };
          if (!event.isTrusted || !state.hold || state.held || "status" in data || !slices.has(data.id!)) return;
          event.stopImmediatePropagation();
          state.held = true;
          state.results.push(() => this.dispatchEvent(new MessageEvent("message", { data })));
        });
      }
      postMessage(request: { id: number; kind: string }, options?: Transferable[] | StructuredSerializeOptions) {
        if (request.kind.startsWith("platerSlice") && state.enabled) {
          slices.add(request.id);
          state.hold = true;
          state.held = false;
        }
        if (Array.isArray(options)) super.postMessage(request, options);
        else super.postMessage(request, options);
      }
    };
  });
}

const enableRelay = (page: Page) =>
  page.evaluate(() => {
    const relay = (window as unknown as { warningRelay: { enabled: boolean; hold: boolean; held: boolean } })
      .warningRelay;
    relay.enabled = true;
    relay.hold = false;
    relay.held = false;
  });

const relayResults = (page: Page) =>
  page.evaluate(() => (window as unknown as { warningRelay: { results: unknown[] } }).warningRelay.results.length);

const deliverRelay = (page: Page) =>
  page.evaluate(() => {
    const relay = (window as unknown as { warningRelay: { results: (() => void)[] } }).warningRelay;
    for (const deliver of relay.results.splice(0)) deliver();
  });

test("cantilever warnings show Native text and level, survive themes and 320 px, and a new slice replaces them", async ({
  page,
}) => {
  test.setTimeout(300_000);
  const expected = expectedForBothLanes(CANTILEVER, 1, false);
  const support = expected.slicing.find((text) => text.includes("floating"))!;
  const empty = expected.slicing.find((text) => text.startsWith("The object has empty layers between "))!;
  await open(page, CANTILEVER);
  await slice(page);
  await expect(warnings(page)).toHaveCount(2);
  const supportNotice = warnings(page).filter({ hasText: support });
  await expect(supportNotice.locator("p")).toHaveText(`Warning:\n${support}`);
  await expect(supportNotice).toHaveAttribute("data-level", "warning");
  await expect(supportNotice).toHaveAttribute("data-kind", "slicing");
  const emptyNotice = warnings(page).filter({ hasText: "The object has empty layers between " });
  await expect(emptyNotice.locator("p")).toHaveText(`Warning:\n${empty}`);
  await expect(emptyNotice).toHaveAttribute("data-level", "serious");
  await expect(emptyNotice).toHaveAttribute("data-kind", "slicing");

  // A card catches the mouse for hover pause; only the gap between cards is click-through.
  const card = await page.evaluate(() => {
    const text = document.querySelector("[data-testid=slice-warning] p")!;
    const box = text.getBoundingClientRect();
    const hit = document.elementFromPoint(box.left + box.width / 2, box.top + box.height / 2);
    return { inWarning: !!hit?.closest("[data-testid=slice-warning]") };
  });
  expect(card.inWarning).toBe(true);
  const behind = await page.evaluate(() => {
    const cards = [...document.querySelectorAll("[data-testid=slice-warning]")].map((element) =>
      element.getBoundingClientRect(),
    );
    const first = cards[0];
    const second = cards[1];
    const x = Math.min(first.left, second.left) + Math.min(first.width, second.width) / 2;
    const y = (first.bottom + second.top) / 2;
    const hit = document.elementFromPoint(x, y);
    return { x, y, inWarning: !!hit?.closest("[data-testid=slice-warning]"), hit: hit?.tagName ?? null };
  });
  expect(behind.inWarning).toBe(false);
  await page.evaluate(
    ([x, y]) => {
      const target = document.elementFromPoint(x, y)!;
      (window as unknown as { behindClicks: number }).behindClicks = 0;
      target.addEventListener("click", () => {
        (window as unknown as { behindClicks: number }).behindClicks += 1;
      });
    },
    [behind.x, behind.y],
  );
  await page.mouse.click(behind.x, behind.y);
  expect(await page.evaluate(() => (window as unknown as { behindClicks: number }).behindClicks)).toBe(1);

  // Closing hides only that notice for this slice result; a new slice shows both again.
  await expect(supportNotice.getByRole("button", { name: "Close", exact: true })).toBeVisible();
  await supportNotice.getByRole("button", { name: "Close", exact: true }).click();
  await expect(warnings(page)).toHaveCount(1);
  await expect(warnings(page).locator("p")).toHaveText(`Warning:\n${empty}`);
  await slice(page);
  await expect(warnings(page)).toHaveCount(2);

  await page.screenshot({ path: `${artifacts}cantilever-dark.png` });
  await page.getByRole("button", { name: "Light theme", exact: true }).click();
  await expect(page.locator("html")).toHaveAttribute("data-theme", "light");
  await expect(warnings(page)).toHaveCount(2);
  await page.screenshot({ path: `${artifacts}cantilever-light.png` });
  await page.getByRole("button", { name: "Dark theme", exact: true }).click();
  await page.setViewportSize({ width: 320, height: 640 });
  await expect(warnings(page).first()).toBeVisible();
  const fits = await page.evaluate(() => ({
    scrollWidth: document.documentElement.scrollWidth,
    innerWidth: window.innerWidth,
    boxes: [...document.querySelectorAll("[data-testid=slice-warning]")].map((element) => {
      const box = element.getBoundingClientRect();
      return [box.left, box.right];
    }),
  }));
  expect(fits.scrollWidth).toBeLessThanOrEqual(fits.innerWidth);
  for (const [left, right] of fits.boxes) {
    expect(left).toBeGreaterThanOrEqual(0);
    expect(right).toBeLessThanOrEqual(320);
  }
  await page.screenshot({ path: `${artifacts}cantilever-320.png` });
  await page.setViewportSize({ width: 1600, height: 900 });

  await page.getByRole("link", { name: "Prepare", exact: true }).click();
  await page.getByTestId("object-list").getByText("cantilever-with-gap", { exact: true }).click();
  await page.getByRole("button", { name: "Object process settings", exact: true }).click();
  await page.getByRole("checkbox", { name: "Enable support", exact: true }).click();
  await slice(page);
  await expect(warnings(page).filter({ hasText: support })).toHaveCount(0);
  await expect(warnings(page)).toHaveCount(0);
});

test("two plates keep their own warnings and a cancelled slice leaves none", async ({ page }) => {
  test.setTimeout(300_000);
  const expected = expectedForBothLanes(BELT_BRIM, 1, false);
  const validation = expected.validation[0];
  expect(validation).toContain("Belt printers support outer and inner brim only.");
  expect(expectedForBothLanes(BELT_BRIM, 2, false)).toEqual({ slicing: [], validation: [] });
  await installSliceRelay(page);
  await open(page, BELT_BRIM);
  await slice(page);
  await expect(warnings(page)).toHaveCount(1);
  await expect(warnings(page).locator("p")).toHaveText(`WARNING:\n${validation}`);
  await expect(warnings(page)).toHaveAttribute("data-kind", "validation");
  await expect(warnings(page)).toHaveAttribute("data-level", "warning");

  await page.getByRole("link", { name: "Prepare", exact: true }).click();
  await plateRow(page, 2).locator(".object-name").click();
  await slice(page);
  await expect(warnings(page)).toHaveCount(0);
  await page.getByRole("link", { name: "Prepare", exact: true }).click();
  await plateRow(page, 1).locator(".object-name").click();
  await expect(warnings(page)).toHaveCount(1);
  await expect(warnings(page).locator("p")).toHaveText(`WARNING:\n${validation}`);

  // Hold a replacement slice, invalidate it while held, then deliver it: its warnings must not
  // return.
  await open(page, CANTILEVER);
  await slice(page);
  await expect(warnings(page)).toHaveCount(2);
  await enableRelay(page);
  await page.getByRole("navigation").getByRole("button", { name: "Slice plate", exact: true }).click();
  await expect.poll(() => relayResults(page)).toBe(1);
  await page.getByTestId("import-input").setInputFiles(BELT_BRIM);
  await chooseProjectDrop(page, "Open as project");
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  await expect(warnings(page)).toHaveCount(0);
  await deliverRelay(page);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice");
  await expect(warnings(page)).toHaveCount(0);
});

test("held slice invalidated by a process edit leaves no result or warnings", async ({ page }) => {
  test.setTimeout(300_000);
  await installSliceRelay(page);
  await open(page, CANTILEVER);
  await slice(page);
  await expect(warnings(page)).toHaveCount(2);
  await enableRelay(page);
  await page.getByRole("navigation").getByRole("button", { name: "Slice plate", exact: true }).click();
  await expect.poll(() => relayResults(page)).toBe(1);
  await page.getByRole("link", { name: "Prepare", exact: true }).click();
  const process = page.getByTestId("process-settings");
  await process.getByRole("tab", { name: "Strength", exact: true }).click();
  const wallLoops = process.getByRole("spinbutton", { name: "wall_loops", exact: true });
  await wallLoops.fill("3");
  await wallLoops.press("Enter");
  await expect(warnings(page)).toHaveCount(0);
  await deliverRelay(page);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice");
  await expect(warnings(page)).toHaveCount(0);
  await page.getByRole("link", { name: "Preview", exact: true }).click();
  await expect(page.getByTestId("slice-summary")).toContainText("Plate not sliced");
});
