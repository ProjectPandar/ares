import { expect, type Page } from "@playwright/test";

/**
 * Clicks the physical slot swatch and returns the plain Color Picker. A Bambu preset opens the
 * official FilamentPickerDialog first (PresetComboBoxes.cpp:925-972); its "+ More Colors" button
 * opens the same Color Picker.
 */
export async function openColourPicker(page: Page, slot: number) {
  const swatch = page.getByTestId(`filament-swatch-${slot}`);
  await expect(swatch).toHaveAccessibleName("Click to select filament color");
  await swatch.click();
  const official = page.getByRole("dialog", { name: "Select Filament", exact: true });
  const picker = page.getByRole("dialog", { name: "Color Picker", exact: true });
  await expect(official.or(picker)).toBeVisible({ timeout: 60_000 });
  if (await official.isVisible()) {
    await official.getByRole("button", { name: "+ More Colors", exact: true }).click();
  }
  await expect(picker).toBeVisible();
  return picker;
}

/** OK in the shared Color Picker, then OK in an open official picker (sync_colour_config writes there). */
export async function confirmColourPicker(page: Page, picker: ReturnType<Page["getByRole"]>) {
  await picker.getByRole("button", { name: "OK", exact: true }).click();
  await expect(picker).toHaveCount(0);
  const official = page.getByRole("dialog", { name: "Select Filament", exact: true });
  if (await official.count()) {
    await official.getByRole("button", { name: "OK", exact: true }).click();
    await expect(official).toHaveCount(0);
  }
}

/** Cancel in the shared Color Picker, then Cancel in an open official picker. */
export async function cancelColourPicker(page: Page, picker: ReturnType<Page["getByRole"]>) {
  await picker.getByRole("button", { name: "Cancel", exact: true }).click();
  await expect(picker).toHaveCount(0);
  const official = page.getByRole("dialog", { name: "Select Filament", exact: true });
  if (await official.count()) {
    await official.getByRole("button", { name: "Cancel", exact: true }).click();
    await expect(official).toHaveCount(0);
  }
}
