import { mkdirSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { FIRST_RUN_CONFIG, test } from "./failureDiagnostics";
import { amsMaterials, observeP1s, p1s, save } from "./hubAmsOracle";
import { expiresAt, fakeHub, hub, signInDialog, token } from "./pandarHub";
import { nativeSelection, presetSelectProbe } from "./presetSelectOracle";

// The Cloud menu's Pandar sign-in and the Devices tab (docs/architecture/web-pandar-print-host.md).
const artifacts = fileURLToPath(new URL("../../target/web-e2e/pandar-cloud/", import.meta.url));
const idle = {
  id: "p-bambu",
  name: "Bambu P1S",
  model: "P1S",
  printer_family: "bambu_lab",
  status: "online",
  nozzle_temperatures: [{ label: null, current_celsius: "25", target_celsius: "0" }],
  bed_temperature_celsius: "24",
  bed_target_temperature_celsius: "0",
  chamber_temperature_celsius: null,
  print: { gcode_state: "IDLE", subtask_name: null, progress_percent: null, remaining_time_minutes: null },
};
const voron = {
  id: "p-klipper",
  name: "Voron",
  model: null,
  printer_family: "moonraker",
  status: "offline",
  nozzle_temperatures: [],
  bed_temperature_celsius: null,
  print: null,
};
const printing = {
  ...idle,
  nozzle_temperatures: [{ label: null, current_celsius: "219", target_celsius: "220" }],
  bed_temperature_celsius: "55",
  bed_target_temperature_celsius: "55",
  print: {
    gcode_state: "RUNNING",
    subtask_name: "benchy",
    progress_percent: 42,
    remaining_time_minutes: 75,
    current_layer: 12,
    total_layers: 80,
  },
};

const cloudMenu = (page: Page) => page.getByRole("button", { name: "Cloud" });
const devicesTab = (page: Page) => page.getByRole("link", { name: "Devices" });
const storedCloud = (page: Page) => page.evaluate(() => JSON.parse(localStorage.getItem("ares.config")!).cloud);

async function beginSignIn(page: Page) {
  await page.goto("/#/prepare");
  await cloudMenu(page).click();
  await page.getByRole("menuitem", { name: "Sign in…" }).click();
  const sign = page.getByRole("dialog", { name: "Sign in to Pandar Cloud" });
  const url = sign.getByRole("textbox", { name: "Hub URL" });
  const submit = sign.getByRole("button", { name: "Sign in", exact: true });
  await url.fill(hub);
  const [popup] = await Promise.all([page.waitForEvent("popup"), submit.click()]);
  await expect(popup.getByRole("link", { name: "Continue" })).toBeVisible();
  await expect(sign.getByRole("status")).toBeVisible();
  return { sign, url, submit, popup };
}

async function finishHubSignIn(popup: Page) {
  await Promise.all([popup.waitForEvent("close"), popup.getByRole("link", { name: "Continue" }).click()]);
}

test("cancels Pandar Cloud sign-in without opening another window", async ({ page, context, baseURL }) => {
  const hubState = await fakeHub(context, [], baseURL, "interactive");
  const popups: Page[] = [];
  page.on("popup", (popup) => popups.push(popup));
  const { sign, url, submit, popup } = await beginSignIn(page);

  await sign.getByRole("button", { name: "Cancel", exact: true }).click();
  await expect.soft(url).toBeEditable();
  expect(hubState.signIns).toHaveLength(1);
  await expect(submit).toBeEnabled();
  await finishHubSignIn(popup);
  await expect(sign.getByRole("status")).toBeHidden();
  await expect(devicesTab(page)).toHaveCount(0);
  expect(popups).toHaveLength(1);
  expect(hubState.exchanges).toEqual([]);
});

test("retries Pandar Cloud sign-in in a new window and ignores the earlier ticket", async ({
  page,
  context,
  baseURL,
}) => {
  const hubState = await fakeHub(context, [], baseURL, "interactive");
  const popups: Page[] = [];
  page.on("popup", (popup) => popups.push(popup));
  const { sign, url, popup } = await beginSignIn(page);
  expect(await page.evaluate(() => crossOriginIsolated)).toBe(true);
  const retry = sign.getByRole("button", { name: "Retry", exact: true });
  const initial = new URL(popup.url()).searchParams;
  const earlierCallback = await popup.getByRole("link", { name: "Continue" }).getAttribute("href");
  await page.evaluate(() => {
    const probe = new BroadcastChannel("ares.cloud");
    const target = window as unknown as { cloudMessages: number };
    target.cloudMessages = 0;
    probe.onmessage = () => {
      target.cloudMessages += 1;
    };
  });
  const cloudMessages = () => page.evaluate(() => (window as unknown as { cloudMessages?: number }).cloudMessages ?? 0);

  await expect(retry).toBeEnabled();
  const retriedPopup = page.waitForEvent("popup");
  await retry.click();
  const restarted = await retriedPopup;
  await restarted.waitForURL((address) => address.pathname === "/web-sign-in");
  expect(popups).toHaveLength(2);
  expect(popups[0]).toBe(popup);
  expect(popups[1]).toBe(restarted);
  expect(new URL(popup.url()).searchParams.get("state")).toBe(initial.get("state"));
  await expect(url).toBeDisabled();
  await expect(sign.getByRole("status")).toBeVisible();
  const retryParams = new URL(restarted.url()).searchParams;
  expect(retryParams.get("state")).not.toBe(initial.get("state"));
  expect(retryParams.get("code_challenge")).not.toBe(initial.get("code_challenge"));

  // The earlier ticket posted while the new attempt waits must not sign in or exchange.
  const delivered = await page.evaluate(async (callback) => {
    const frame = document.createElement("iframe");
    frame.hidden = true;
    frame.src = callback;
    const loaded = await new Promise<string | undefined>((resolve) => {
      frame.onload = () => resolve(frame.contentDocument?.URL);
      document.body.append(frame);
    });
    frame.remove();
    return loaded;
  }, earlierCallback!);
  expect(delivered).toBe(earlierCallback);
  await expect.poll(cloudMessages).toBe(1);
  await expect(sign).toBeVisible();
  await expect(sign.getByRole("status")).toBeVisible();
  await expect(devicesTab(page)).toHaveCount(0);
  expect(hubState.exchanges).toEqual([]);

  // Sign-in completes through the new popup, exactly once.
  await finishHubSignIn(restarted);
  await expect(sign).toBeHidden();
  await expect(devicesTab(page)).toBeVisible();
  await expect.poll(cloudMessages).toBe(2);
  expect(hubState.signIns).toHaveLength(2);
  expect(hubState.exchanges).toEqual([hubState.signIns[1]]);
  const session = { token, expiresAt, tenantId: "t1", tenantName: "Workshop", userName: "Ada" };
  expect(await storedCloud(page)).toEqual({ hubUrl: hub, session });

  // Completing the stale popup after the new session must not apply the old ticket again or overwrite it.
  await finishHubSignIn(popup);
  await expect.poll(cloudMessages).toBe(3);
  expect(hubState.exchanges).toEqual([hubState.signIns[1]]);
  expect(await storedCloud(page)).toEqual({ hubUrl: hub, session });
  await expect(devicesTab(page)).toBeVisible();
  expect(popups).toHaveLength(2);
});

test("syncs a signed-in Hub printer's loaded AMS trays like OrcaSlicer", async ({ page, baseURL }, info) => {
  const binary = presetSelectProbe();
  if (!binary) return test.skip();
  const native = observeP1s(binary, info.outputPath("oracle"));
  expect(native.filaments).not.toEqual(p1s.filaments);
  const printer = { ...idle, materials: amsMaterials };
  await fakeHub(page.context(), [printer], baseURL);
  await page.addInitScript((config) => localStorage.setItem("ares.config", JSON.stringify(config)), {
    ...FIRST_RUN_CONFIG,
    installedPrinters: { BBL: { "Bambu Lab P1S": ["0.4"] } },
    installedFilaments: p1s.installed,
    printer: p1s.printer,
    printers: { [p1s.printer]: { filaments: p1s.filaments, process: p1s.process } },
  });
  await page.goto("/#/prepare");
  const slots = page.getByRole("button", { name: /^Filament \d+ preset$/ });
  await expect(page.getByRole("button", { name: "Printer preset", exact: true })).toHaveAttribute(
    "title",
    p1s.printer,
    {
      timeout: 60_000,
    },
  );
  await expect(page.getByRole("button", { name: "Process preset", exact: true })).toHaveAttribute("title", p1s.process);
  await expect(page.getByTestId("preset-filtering")).toHaveCount(0, { timeout: 60_000 });
  await expect(slots).toHaveText(p1s.filaments);
  await cloudMenu(page).click();
  await page.getByRole("menuitem", { name: "Sign in…" }).click();
  await signInDialog(page);
  await devicesTab(page).click();
  const card = page.getByRole("article", { name: printer.name });
  const sync = card.getByRole("button", { name: "Sync AMS" });
  await expect(sync).toBeVisible();
  const detailStatuses: number[] = [];
  page.on("response", (response) => {
    if (response.url() === `${hub}/api/v1/tenants/t1/printers/${printer.id}` && response.request().method() === "GET") {
      detailStatuses.push(response.status());
    }
  });
  await sync.click();
  await expect(card.getByRole("status")).toHaveText(`${native.filaments.length} filaments synced.`);
  expect(detailStatuses).toEqual([200]);
  // The app passes auto_calculate_flush = all (default): the changed colours recalculate the
  // synced matrix instead of keeping the resized vector fill.
  const syncedMatrix = await page.evaluate(
    (name) => JSON.parse(localStorage.getItem("ares.config")!).printers[name].flushVolumesMatrix,
    p1s.printer,
  );
  expect(syncedMatrix).toHaveLength(4);
  expect(syncedMatrix).not.toEqual([0, 280, 280, 0]);
  await page.getByRole("link", { name: "Prepare" }).click();
  await expect(slots).toHaveText(native.filaments);
  for (const [index, hex] of native.filament_colour.entries()) {
    const rgb = [1, 3, 5].map((at) => parseInt(hex.slice(at, at + 2), 16)).join(", ");
    await expect(page.getByTestId(`filament-swatch-${index + 1}`)).toHaveCSS("background-color", `rgb(${rgb})`);
  }
  save(info.outputPath("applied.json"), { filaments: await slots.allTextContents() });
});

test("a Hub AMS sync with a High Flow nozzle recalculates the synced matrix", async ({ page, baseURL }) => {
  test.setTimeout(180_000);
  const h2d = "Bambu Lab H2D 0.4 nozzle";
  const h2dMaterials = {
    ams_units: [
      {
        unit_id: "0",
        toolhead: "R",
        trays: [
          { tray_id: "0", type: "TPU", color: "ABFECD", multi_color: [], filament_id: "OFgbpcy9", exists: true },
          { tray_id: "1", type: "PLA", color: "30BD60", multi_color: [], filament_id: "OFoiVqVM", exists: true },
        ],
      },
    ],
    external_spools: [],
  };
  const printer = { ...idle, id: "p-h2d", name: "Bambu H2D", model: "H2D", materials: h2dMaterials };
  await fakeHub(page.context(), [printer], baseURL);
  await page.addInitScript((config) => localStorage.setItem("ares.config", JSON.stringify(config)), {
    ...FIRST_RUN_CONFIG,
    mode: "expert",
    installedPrinters: { BBL: { "Bambu Lab H2D": ["0.4"] } },
    installedFilaments: ["Generic TPU @BBL H2D", "Bambu PLA Basic @BBL H2D"],
    printer: h2d,
    printers: {
      [h2d]: {
        process: "0.20mm Standard @BBL H2D",
        filaments: ["Generic TPU @BBL H2D", "Bambu PLA Basic @BBL H2D"],
        filamentColours: ["#F2754E", "#0000FF"],
        filamentMultiColours: ["#F2754E", "#0000FF"],
        filamentColourTypes: ["1", "1"],
        flushVolumesMatrix: [0, 140, 140, 0, 0, 140, 140, 0],
        flushVolumesVector: [140, 140, 140, 140, 140, 140, 140, 140],
        flushMultiplier: [1, 1],
      },
    },
    nozzleVolumeTypes: { [h2d]: ["Standard", "High Flow"] },
  });
  const matrix = () =>
    page.evaluate(
      (name) => JSON.parse(localStorage.getItem("ares.config")!).printers[name].flushVolumesMatrix as number[],
      h2d,
    );
  const recolour = async (slot: number, hex: string) => {
    await page.getByTestId(`filament-swatch-${slot}`).click();
    const picker = page.getByRole("dialog", { name: "Color Picker", exact: true });
    await expect(picker).toBeVisible();
    const field = picker.getByRole("textbox", { name: "Hex color", exact: true });
    await field.fill(hex);
    await field.press("Enter");
    await picker.getByRole("button", { name: "OK", exact: true }).click();
    await expect(picker).toHaveCount(0);
  };

  await page.goto("/#/prepare");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  await expect(page.getByRole("combobox", { name: "Right Nozzle flow", exact: true })).toHaveValue("High Flow", {
    timeout: 60_000,
  });
  await expect(page.getByTestId("preset-filtering")).toHaveCount(0, { timeout: 60_000 });
  await page
    .getByTestId("import-input")
    .setInputFiles(fileURLToPath(new URL("../../tests/parity/cube10.stl", import.meta.url)));
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  await cloudMenu(page).click();
  await page.getByRole("menuitem", { name: "Sign in…" }).click();
  await signInDialog(page);
  await devicesTab(page).click();
  const card = page.getByRole("article", { name: printer.name });
  await card.getByRole("button", { name: "Sync AMS" }).click();
  await expect(card.getByRole("status")).toHaveText("2 filaments synced.");
  // Left nozzle half from w36-769-dataset-left, right nozzle half from w36-769-dataset-ref.
  const native = [0, 200, 424, 0, 0, 218, 442, 0];
  await expect.poll(matrix).toEqual(native);
  await page.getByRole("link", { name: "Prepare" }).click();
  await expect(page.getByTestId("filament-swatch-1")).toHaveCSS("background-color", "rgb(171, 254, 205)");
  await expect(page.getByTestId("filament-swatch-2")).toHaveCSS("background-color", "rgb(48, 189, 96)");
  await recolour(1, "F2754E");
  await recolour(1, "ABFECD");
  await recolour(2, "0000FF");
  await recolour(2, "30BD60");
  await expect(page.getByTestId("filament-swatch-1")).toHaveCSS("background-color", "rgb(171, 254, 205)");
  await expect(page.getByTestId("filament-swatch-2")).toHaveCSS("background-color", "rgb(48, 189, 96)");
  await expect.poll(matrix).toEqual(native);
});

test("syncs a signed-in H2S printer's single-head nozzle like OrcaSlicer", async ({ page, baseURL }, info) => {
  const binary = presetSelectProbe();
  if (!binary) return test.skip();
  const project = `${fileURLToPath(new URL("../../", import.meta.url))}tests/parity/gcode-skip-config-block/h2s.3mf`;
  const native = nativeSelection(binary, `${info.outputPath("native")}/`, project, ["BBL"], {
    wizard: { BBL: { "Bambu Lab H2S": ["0.2", "0.4"] } },
    sync_nozzle_diameter: "0.2",
  });
  const nativeConfig = JSON.parse(native.full_fff_config) as { nozzle_diameter: string[] };
  expect(native.printer.selected.name).toBe("Bambu Lab H2S 0.2 nozzle");
  expect(nativeConfig.nozzle_diameter).toEqual(["0.2"]);
  const listPrinter = { ...idle, id: "p-h2s", name: "Bambu H2S" };
  const missingPrinter = { ...idle, id: "p-h2s-missing", name: "Bambu H2S without report" };
  const detail = {
    ...listPrinter,
    compatibility: { normalized_model: "Bambu Lab H2S", nozzle_layout: "single" },
    nozzle_temperatures: [
      { label: null, current_celsius: "25", target_celsius: "0", diameter_mm: "0.2", nozzle_type: "standard" },
    ],
  };
  const missingDetail = {
    ...missingPrinter,
    compatibility: { normalized_model: "Bambu Lab H2S", nozzle_layout: "single" },
    nozzle_temperatures: [{ label: null, current_celsius: "25", target_celsius: "0" }],
  };
  await fakeHub(page.context(), [listPrinter, missingPrinter], baseURL, "automatic", {
    [listPrinter.id]: detail,
    [missingPrinter.id]: missingDetail,
  });
  await page.addInitScript((config) => localStorage.setItem("ares.config", JSON.stringify(config)), {
    ...FIRST_RUN_CONFIG,
    installedPrinters: { BBL: { "Bambu Lab H2S": ["0.2", "0.4"] } },
    installedFilaments: ["Bambu PLA Basic @BBL H2S"],
    printer: "Bambu Lab H2S 0.4 nozzle",
    printers: {
      "Bambu Lab H2S 0.4 nozzle": {
        filaments: ["Bambu PLA Basic @BBL H2S"],
        process: "0.20mm Standard @BBL H2S",
      },
    },
  });
  await page.goto("/#/prepare");
  const printerPreset = page.getByRole("button", { name: "Printer preset", exact: true });
  const nozzle = page.getByRole("button", { name: "Nozzle diameter", exact: true });
  // The stored printer names the preset before the engine loads; the nozzle selector shows once startup has
  // applied that printer.
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  await expect(printerPreset).toHaveAttribute("title", "Bambu Lab H2S 0.4 nozzle", { timeout: 60_000 });
  await expect(nozzle).toHaveText("0.4 mm");
  const initial = { printer: await printerPreset.getAttribute("title"), nozzle: await nozzle.textContent() };
  await cloudMenu(page).click();
  await page.getByRole("menuitem", { name: "Sign in…" }).click();
  await signInDialog(page);
  await devicesTab(page).click();
  const missingCard = page.getByRole("article", { name: missingPrinter.name });
  const missingSync = missingCard.getByRole("button", { name: "Sync nozzle" });
  await expect(missingSync).toBeVisible();
  await missingSync.click();
  await expect(missingCard.getByRole("alert")).toBeVisible();
  await page.getByRole("link", { name: "Prepare" }).click();
  await expect(printerPreset).toHaveAttribute("title", initial.printer!);
  await expect(nozzle).toHaveText(initial.nozzle!);
  await devicesTab(page).click();
  const card = page.getByRole("article", { name: listPrinter.name, exact: true });
  const sync = card.getByRole("button", { name: "Sync nozzle" });
  await sync.click();
  await expect(sync).toBeEnabled();
  await page.getByRole("link", { name: "Prepare" }).click();
  await expect(printerPreset).toHaveAttribute("title", native.printer.selected.name);
  await expect(nozzle).toHaveText(`${nativeConfig.nozzle_diameter[0]} mm`);
  await devicesTab(page).click();
  await card.getByRole("button", { name: "Sync nozzle" }).click();
  await expect(card.getByRole("button", { name: "Sync nozzle" })).toBeEnabled();
  await page.getByRole("link", { name: "Prepare" }).click();
  await expect(printerPreset).toHaveAttribute("title", native.printer.selected.name);
  await expect(nozzle).toHaveText(`${nativeConfig.nozzle_diameter[0]} mm`);
});

test("signs in to Pandar Cloud and shows its printers live in the Devices tab", async ({ page, baseURL }) => {
  mkdirSync(artifacts, { recursive: true });
  const hubState = await fakeHub(page.context(), [idle, voron], baseURL);
  await page.goto("/#/devices");
  // Signed out: no Devices tab, and its route falls back to Prepare.
  await expect(page).toHaveURL(/#\/prepare$/);
  await expect(devicesTab(page)).toHaveCount(0);

  await cloudMenu(page).click();
  await page.getByRole("menuitem", { name: "Sign in…" }).click();
  await signInDialog(page);
  const session = { token, expiresAt, tenantId: "t1", tenantName: "Workshop", userName: "Ada" };
  expect(await storedCloud(page)).toEqual({ hubUrl: hub, session });

  await devicesTab(page).click();
  await expect(page).toHaveURL(/#\/devices$/);
  const bambu = page.getByRole("article", { name: "Bambu P1S" });
  await expect(bambu).toContainText("online");
  await expect(bambu).toContainText("Nozzle 125 °C");
  await expect(bambu).toContainText("Bed24 °C");
  await expect(bambu.getByRole("progressbar")).toHaveCount(0);
  await expect(page.getByRole("article", { name: "Voron" })).toContainText("offline");
  await expect.poll(() => hubState.sockets.map(({ ticket }) => ticket)).toEqual(["events-1"]);
  const signedIn = await page.screenshot();

  // A printer_snapshot replaces the printer it names.
  hubState.sockets[0]!.socket.send(JSON.stringify({ type: "printer_snapshot", printer: printing }));
  await expect(bambu).toContainText("Nozzle 1219 / 220 °C");
  await expect(bambu).toContainText("benchy · Layer 12/80 · 1 h 15 min left");
  await expect(bambu.getByRole("progressbar", { name: "Bambu P1S progress" })).toHaveAttribute("value", "42");
  const live = await page.screenshot();

  // The session outlives a reload.
  await page.reload();
  await expect(page.getByRole("article", { name: "Bambu P1S" })).toBeVisible();
  await expect.poll(() => hubState.sockets.length).toBe(2);

  await cloudMenu(page).click();
  await expect(page.getByRole("menu", { name: "Cloud" })).toContainText("Ada · Workshop");
  await page.getByRole("menuitem", { name: "Sign out" }).click();
  await expect(page).toHaveURL(/#\/prepare$/);
  await expect(devicesTab(page)).toHaveCount(0);
  expect(await storedCloud(page)).toEqual({ hubUrl: hub });

  // The next sign-in offers the last Hub.
  await cloudMenu(page).click();
  await page.getByRole("menuitem", { name: "Sign in…" }).click();
  await expect(page.getByRole("textbox", { name: "Hub URL" })).toHaveValue(hub);

  writeFileSync(`${artifacts}signed-in.png`, signedIn);
  writeFileSync(`${artifacts}live.png`, live);
  writeFileSync(
    `${artifacts}session.json`,
    JSON.stringify({ signedIn: session, sockets: hubState.sockets.map(({ ticket }) => ticket) }, null, 2),
  );
});
