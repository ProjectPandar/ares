import { expect, test } from "bun:test";
import { spawnSync } from "node:child_process";
import { closeSync, ftruncateSync, mkdtempSync, openSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { PAGES_FILE_LIMIT_BYTES } from "../pages/pagesLimit.ts";
import { checkPagesFileSize } from "./check-pages-size.mjs";

function sized(path, bytes) {
  const fd = openSync(path, "w");
  ftruncateSync(fd, bytes);
  closeSync(fd);
}

test("Pages file size accepts a file at the limit and rejects one byte over", () => {
  const root = mkdtempSync(join(tmpdir(), "pages-size-"));
  try {
    const atLimit = join(root, "at-limit.wasm");
    const overLimit = join(root, "over-by-one.wasm");
    sized(atLimit, PAGES_FILE_LIMIT_BYTES);
    sized(overLimit, PAGES_FILE_LIMIT_BYTES + 1);
    expect(checkPagesFileSize(atLimit)).toBeUndefined();
    const result = checkPagesFileSize(overLimit);
    expect(result).toContain("over-by-one.wasm");
    expect(result).toContain(`${PAGES_FILE_LIMIT_BYTES + 1} bytes`);
    expect(result).toContain(`${PAGES_FILE_LIMIT_BYTES}-byte`);
    const script = fileURLToPath(new URL("./check-pages-size.mjs", import.meta.url));
    const command = spawnSync(process.execPath, ["run", script, overLimit], { encoding: "utf8" });
    expect(command.status).toBe(1);
    expect(command.stderr.trim().split("\n")).toHaveLength(1);
    expect(command.stderr).toContain("over-by-one.wasm");
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
});
