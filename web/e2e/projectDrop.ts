import type { Locator, Page } from "@playwright/test";

export const projectDropDialog = (page: Page) => page.getByRole("dialog", { name: "Drop project file" });

export async function pickProjectDrop(dialog: Locator, action: "Open as project" | "Import geometry only") {
  await dialog.getByRole("radio", { name: action, exact: true }).check();
  await dialog.getByRole("button", { name: "OK", exact: true }).click();
}

export async function chooseProjectDrop(page: Page, action: "Open as project" | "Import geometry only") {
  await pickProjectDrop(projectDropDialog(page), action);
}
