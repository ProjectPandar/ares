import { defineConfig, devices } from "@playwright/test";
import { chromiumLaunch as chromium } from "./e2e/chromiumLaunch";

// Touch-emulated phones and tablets run the mobile flow and import interaction checks.
const webkit = { executablePath: process.env.ARES_E2E_WEBKIT || undefined };
const mobileSpecs = /mobile\.spec\.ts$/;
const touchSpecs = [mobileSpecs, /importLoading\.spec\.ts$/];
const streamingSpec = /\/gcodeProcessorStreaming\.spec\.ts$/;
// Specs that pack a workspace package (`bun pm pack` runs `prepack`, which empties its dist) or build
// a page that imports one from its dist: one at a time, so no pack empties a dist another spec is
// reading. A new spec that packs a package or builds a page from one belongs here.
const packageSpecs =
  /\/(package|profiles|configRoundTrip|ksrProject|platerSession|platerSplitUi|platerCutUi|platerCutConnectors|platerPartsAlignUi|platerFillBedUi|planarCut|planarCutConnectorList|planarCutDovetail(?:Grooves)?|planarCutDowel|planarCutDowelRotation|planarCutDowelSave|planarCutHorizontalDowelShapes|planarCutPathConflict|planarCutPlug|planarCutPlugRotation|planarCutPlugSave|planarCutPlugSnap|planarCutSnap|planarCutSnapRotation|planarCutSnapSave|planarCutTiltedConnectorList|planarCutTiltedDowel|planarCutTiltedPlug|planarCutTiltedSnap|planarCutTiltedMixedPlugSnap|profileSlice|pluginAttachment|slicePool)\.spec\.ts$/;
const desktop = {
  browserName: "chromium" as const,
  viewport: { width: 1600, height: 900 },
  // Chrome reads and suggests file names in the locale's encoding, and the CI image runs with LC_ALL=C.
  launchOptions: { ...chromium, env: { ...process.env, LC_ALL: "C.UTF-8" } },
};

export default defineConfig({
  testDir: "e2e",
  outputDir: "../target/web-e2e/test-results",
  preserveOutput: "failures-only",
  reporter: "line",
  timeout: 300_000,
  use: {
    baseURL: "http://127.0.0.1:4174",
    headless: true,
    screenshot: "only-on-failure",
    trace: "retain-on-failure",
  },
  projects: [
    {
      // The large Preview can leave GPU work in flight after its context closes.
      name: "desktop-streaming",
      testMatch: streamingSpec,
      use: desktop,
    },
    {
      name: "desktop",
      testIgnore: [mobileSpecs, packageSpecs, streamingSpec],
      use: desktop,
    },
    {
      name: "packages",
      testMatch: packageSpecs,
      workers: 1,
      use: desktop,
    },
    {
      // Bundled WebKit; on NixOS run through e2e/webkit-env.sh.
      name: "iphone",
      testMatch: touchSpecs,
      use: {
        ...devices["iPhone 15"],
        launchOptions: webkit,
        actionTimeout: 30_000,
      },
    },
    {
      name: "pixel",
      testMatch: touchSpecs,
      use: {
        ...devices["Pixel 7"],
        launchOptions: chromium,
        actionTimeout: 30_000,
      },
    },
    {
      // 810px wide: the tablet layout (641-1024px).
      name: "ipad",
      testMatch: touchSpecs,
      use: {
        ...devices["iPad (gen 7)"],
        launchOptions: webkit,
        actionTimeout: 30_000,
      },
    },
  ],
  webServer: {
    command: "bun run --cwd app preview -- --host 127.0.0.1",
    url: "http://127.0.0.1:4174/",
    reuseExistingServer: false,
  },
});
