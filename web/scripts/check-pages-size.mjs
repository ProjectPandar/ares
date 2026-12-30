import { readdirSync, statSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { PAGES_FILE_LIMIT_BYTES } from "../pages/pagesLimit.ts";

function walk(path) {
  const stat = statSync(path);
  if (!stat.isDirectory()) return [path];
  return readdirSync(path)
    .sort()
    .flatMap((name) => walk(join(path, name)));
}

export function checkPagesFileSize(path, limit = PAGES_FILE_LIMIT_BYTES, display = path) {
  const size = statSync(path).size;
  if (size <= limit) return undefined;
  return `Pages file ${display} is ${size} bytes, above the ${limit}-byte limit`;
}

export function checkPagesPath(path, limit = PAGES_FILE_LIMIT_BYTES) {
  for (const file of walk(path)) {
    const problem = checkPagesFileSize(file, limit);
    if (problem) return problem;
  }
  return undefined;
}

if (process.argv[1] && fileURLToPath(import.meta.url) === process.argv[1]) {
  for (const path of process.argv.slice(2)) {
    const problem = checkPagesPath(path);
    if (problem) {
      console.error(problem);
      process.exit(1);
    }
  }
}
