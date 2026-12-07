import { mkdirSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { FIRST_RUN_CONFIG, test } from "./failureDiagnostics";
import { amsMaterials, observeP1s, p1s, save } from "./hubAmsOracle";
import { expiresAt, fakeHub, hub, signInDialog, token } from "./pandarHub";
import { presetSelectProbe } from "./presetSelectOracle";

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

test("retries Pandar Cloud sign-in in the same window and ignores the earlier ticket", async ({
  page,
  context,
  baseURL,
}) => {
  const hubState = await fakeHub(context, [], baseURL, "interactive");
  const popups: Page[] = [];
  page.on("popup", (popup) => popups.push(popup));
  const { sign, url, popup } = await beginSignIn(page);
  const retry = sign.getByRole("button", { name: "Retry", exact: true });
  const initial = new URL(popup.url()).searchParams;
  const earlierCallback = await popup.getByRole("link", { name: "Continue" }).getAttribute("href");

  await expect(retry).toBeEnabled();
  await Promise.all([
    popup.waitForURL(
      (address) => address.pathname === "/web-sign-in" && address.searchParams.get("state") !== initial.get("state"),
    ),
    retry.click(),
  ]);
  await expect(url).toBeDisabled();
  await expect(sign.getByRole("status")).toBeVisible();
  const restarted = new URL(popup.url()).searchParams;
  expect(restarted.get("code_challenge")).not.toBe(initial.get("code_challenge"));

  // Deliver the earlier Hub redirect without navigating the retried sign-in window away.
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
  await expect(sign).toBeVisible();
  await expect(devicesTab(page)).toHaveCount(0);
  await finishHubSignIn(popup);
  await expect(sign).toBeHidden();
  await expect(devicesTab(page)).toBeVisible();
  expect(popups).toHaveLength(1);
  expect(hubState.signIns).toHaveLength(2);
  expect(hubState.exchanges).toEqual([hubState.signIns[1]]);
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
  await page.getByRole("link", { name: "Prepare" }).click();
  await expect(slots).toHaveText(native.filaments);
  for (const [index, hex] of native.filament_colour.entries()) {
    const rgb = [1, 3, 5].map((at) => parseInt(hex.slice(at, at + 2), 16)).join(", ");
    await expect(page.getByTestId(`filament-swatch-${index + 1}`)).toHaveCSS("background-color", `rgb(${rgb})`);
  }
  save(info.outputPath("applied.json"), { filaments: await slots.allTextContents() });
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
