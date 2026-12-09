import { createHash } from "node:crypto";
import { type BrowserContext, expect, type Page, type Request, type WebSocketRoute } from "@playwright/test";

/** A fake Pandar Hub tenant `t1` for the Cloud menu (docs/architecture/web-pandar-print-host.md). */
export const hub = "http://hub.pandar.test";
export const token = "pandar_web_token";
export const expiresAt = "2099-01-01T00:00:00Z";

export interface FakeHub {
  signIns: string[];
  exchanges: string[];
  /** Each job upload. */
  jobs: Request[];
  /** Each printer-event socket the app opened, by ticket. */
  sockets: { ticket: string; socket: WebSocketRoute }[];
}

type PrinterDetails = Record<string, object>;

/**
 * Routes the Hub for every page of `context`, including the sign-in popup. The Hub returns a
 * ticket immediately or after the user continues. The exchange checks the corresponding challenge.
 */
export async function fakeHub(
  context: BrowserContext,
  printers: object[],
  baseURL: string | undefined,
  signIn: "automatic" | "interactive" = "automatic",
  details: PrinterDetails = {},
): Promise<FakeHub> {
  if (!baseURL) throw new Error("The fake Pandar Hub requires a Playwright baseURL");
  const origin = new URL(baseURL).origin;
  const cors = {
    "access-control-allow-origin": origin,
    "access-control-allow-methods": "GET, POST, OPTIONS",
    "access-control-allow-headers": "authorization, content-type",
  };
  const hubState: FakeHub = { signIns: [], exchanges: [], jobs: [], sockets: [] };
  const challenges = new Map<string, string>();
  await context.route(`${hub}/**`, async (route) => {
    const request = route.request();
    const url = new URL(request.url());
    const path = url.pathname;
    if (path === "/web-sign-in") {
      const redirect = new URL(url.searchParams.get("redirect_url")!);
      if (redirect.href !== `${origin}/cloud-callback.html`)
        return route.fulfill({ status: 400, body: "redirect_url" });
      const ticket = `pandar_web_ticket_${hubState.signIns.length + 1}`;
      hubState.signIns.push(ticket);
      challenges.set(ticket, url.searchParams.get("code_challenge")!);
      redirect.search = new URLSearchParams({ ticket, state: url.searchParams.get("state")! }).toString();
      if (signIn === "interactive")
        return route.fulfill({
          contentType: "text/html",
          body: `<!doctype html><title>Pandar</title><a href="${redirect.href.replaceAll("&", "&amp;")}">Continue</a>`,
        });
      return route.fulfill({ status: 302, headers: { location: redirect.href } });
    }
    if (request.method() === "OPTIONS") return route.fulfill({ status: 204, headers: cors });
    if (request.method() === "POST" && path === "/api/v1/web/login-tickets/exchange") {
      const { ticket, code_verifier } = request.postDataJSON() as { ticket: string; code_verifier: string };
      hubState.exchanges.push(ticket);
      const challenge = createHash("sha256").update(code_verifier).digest("base64url");
      if (challenges.get(ticket) !== challenge)
        return route.fulfill({ status: 401, headers: cors, json: { error: "invalid_plugin_ticket" } });
      challenges.delete(ticket);
      return route.fulfill({
        headers: cors,
        json: {
          token,
          expires_at: expiresAt,
          profile: { user_id: "u1", user_name: "Ada", tenant_id: "t1", tenant_name: "Workshop" },
        },
      });
    }
    if (request.headers().authorization !== `Bearer ${token}`)
      return route.fulfill({ status: 401, headers: cors, json: { error: "unauthorized" } });
    if (request.method() === "GET" && path === "/api/v1/tenants/t1/printers")
      return route.fulfill({ headers: cors, json: { printers } });
    const printer = /^\/api\/v1\/tenants\/t1\/printers\/([^/]+)$/.exec(path);
    if (request.method() === "GET" && printer) {
      const found = printers.find((item) => (item as { id?: string }).id === decodeURIComponent(printer[1]));
      const detail = found && details[decodeURIComponent(printer[1])];
      return found
        ? route.fulfill({ headers: cors, json: detail ?? found })
        : route.fulfill({ status: 404, headers: cors, json: { error: "printer_not_found" } });
    }
    if (request.method() === "POST" && path === "/api/v1/tenants/t1/printer-events/tickets")
      return route.fulfill({
        status: 201,
        headers: cors,
        json: { ticket: `events-${hubState.sockets.length + 1}`, expires_at: expiresAt },
      });
    if (request.method() === "POST" && /^\/api\/v1\/tenants\/t1\/printers\/[^/]+\/jobs$/.test(path)) {
      hubState.jobs.push(request);
      return route.fulfill({ status: 201, headers: cors, json: { id: `job-${hubState.jobs.length}` } });
    }
    return route.fulfill({ status: 404, headers: cors, json: { error: "not_found" } });
  });
  await context.routeWebSocket(/^ws:\/\/hub\.pandar\.test\/api\/v1\/tenants\/t1\/printer-events\?/, (socket) => {
    hubState.sockets.push({ ticket: new URL(socket.url()).searchParams.get("ticket")!, socket });
  });
  return hubState;
}

/** Fills the Cloud sign-in dialog and waits for the popup's round trip. */
export async function signInDialog(page: Page) {
  const dialog = page.getByRole("dialog", { name: "Sign in to Pandar Cloud" });
  await dialog.getByRole("textbox", { name: "Hub URL" }).fill(`${hub}/`);
  await Promise.all([page.waitForEvent("popup"), dialog.getByRole("button", { name: "Sign in" }).click()]);
  await expect(dialog).toBeHidden();
}
