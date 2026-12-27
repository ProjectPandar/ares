#!/usr/bin/env bun
// Stage a nextest JUnit report and failed tests' artifact directories within a byte cap.
import {
  closeSync,
  copyFileSync,
  existsSync,
  mkdirSync,
  openSync,
  readFileSync,
  readSync,
  readdirSync,
  statSync,
  writeFileSync,
  writeSync,
} from "node:fs";
import { dirname, extname, join, relative, sep } from "node:path";

const DEFAULT_MAX_BYTES = 100 * 1024 * 1024;
const PAYLOAD_SUFFIXES = new Set([".gcode", ".3mf", ".stl"]);

function parseArgs(argv) {
  const args = { maxBytes: DEFAULT_MAX_BYTES };
  for (let i = 0; i < argv.length; i += 1) {
    const arg = argv[i];
    if (!arg.startsWith("--")) throw new Error(`unexpected argument: ${arg}`);
    let key = arg.slice(2);
    let value;
    const equals = key.indexOf("=");
    if (equals !== -1) {
      value = key.slice(equals + 1);
      key = key.slice(0, equals);
    } else {
      value = argv[i + 1];
      if (value === undefined) throw new Error(`missing value for --${key}`);
      i += 1;
    }
    switch (key) {
      case "junit":
        args.junit = value;
        break;
      case "artifacts-root":
        args.artifactsRoot = value;
        break;
      case "out":
        args.out = value;
        break;
      case "max-bytes": {
        const parsed = Number.parseInt(value, 10);
        if (!Number.isInteger(parsed) || String(parsed) !== value.trim()) {
          throw new Error(`invalid --max-bytes: ${value}`);
        }
        args.maxBytes = parsed;
        break;
      }
      default:
        throw new Error(`unknown argument: --${key}`);
    }
  }
  if (!args.junit || !args.artifactsRoot || !args.out) {
    throw new Error("--junit, --artifacts-root, and --out are required");
  }
  return args;
}

function decodeEntities(value) {
  return value.replace(/&(#x[0-9a-fA-F]+|#[0-9]+|amp|lt|gt|quot|apos);/g, (match, entity) => {
    switch (entity) {
      case "amp":
        return "&";
      case "lt":
        return "<";
      case "gt":
        return ">";
      case "quot":
        return '"';
      case "apos":
        return "'";
      default:
        if (entity.startsWith("#x")) return String.fromCodePoint(Number.parseInt(entity.slice(2), 16));
        if (entity.startsWith("#")) return String.fromCodePoint(Number.parseInt(entity.slice(1), 10));
        return match;
    }
  });
}

function parseAttributes(text) {
  const attrs = {};
  const pattern = /([A-Za-z_:][\w:.-]*)\s*=\s*(?:"([^"]*)"|'([^']*)')/g;
  let match;
  while ((match = pattern.exec(text)) !== null) {
    attrs[match[1]] = decodeEntities(match[2] ?? match[3] ?? "");
  }
  return attrs;
}

function findTagEnd(xml, start) {
  let quote = null;
  for (let i = start; i < xml.length; i += 1) {
    const char = xml[i];
    if (quote !== null) {
      if (char === quote) quote = null;
    } else if (char === '"' || char === "'") {
      quote = char;
    } else if (char === ">") {
      return i;
    }
  }
  return -1;
}

function failedCases(xml) {
  const failed = [];
  let pos = 0;
  while (true) {
    const start = xml.indexOf("<testcase", pos);
    if (start === -1) break;
    const boundary = xml[start + "<testcase".length];
    if (boundary !== undefined && !/[\s/>]/.test(boundary)) {
      pos = start + "<testcase".length;
      continue;
    }
    const tagEnd = findTagEnd(xml, start + "<testcase".length);
    if (tagEnd === -1) break;
    const openTag = xml.slice(start, tagEnd + 1);
    const selfClosing = /\/\s*>$/.test(openTag);
    const attrsText = openTag.slice("<testcase".length, openTag.length - (selfClosing ? 2 : 1));
    const attrs = parseAttributes(attrsText);
    let next = tagEnd + 1;
    let body = "";
    if (!selfClosing) {
      const close = xml.indexOf("</testcase", next);
      if (close === -1) break;
      body = xml.slice(next, close);
      const closeEnd = xml.indexOf(">", close);
      next = closeEnd === -1 ? close + "</testcase".length : closeEnd + 1;
    }
    if (/<(?:failure|error)(?=[\s/>])/.test(body)) {
      failed.push([attrs.classname ?? "", attrs.name ?? ""]);
    }
    pos = next;
  }
  return failed;
}

function testDir(binaryId, testName) {
  const binaryRel = binaryId.split("::").join(sep);
  const testRel = testName.split("::").join("--");
  return join(binaryRel || ".", testRel || ".");
}

function listFiles(directory) {
  const files = [];
  const stack = [directory];
  while (stack.length > 0) {
    const current = stack.pop();
    for (const entry of readdirSync(current, { withFileTypes: true })) {
      const full = join(current, entry.name);
      if (entry.isDirectory()) {
        stack.push(full);
      } else if (entry.isFile()) {
        files.push(full);
      } else if (entry.isSymbolicLink()) {
        try {
          if (statSync(full).isFile()) files.push(full);
        } catch {
          // Dangling links are not regular files.
        }
      }
    }
  }
  return files;
}

function isPayload(path) {
  const name = path.split(/[\\/]/).pop() ?? path;
  return PAYLOAD_SUFFIXES.has(extname(path)) || name.endsWith(".gcode.tmp");
}

function copyLimited(source, target, remaining) {
  const size = statSync(source).size;
  mkdirSync(dirname(target), { recursive: true });
  if (size === 0) {
    writeFileSync(target, Buffer.alloc(0));
    return { size, copied: 0 };
  }
  const limit = Math.min(size, Math.max(remaining, 0));
  if (limit === 0) return { size, copied: 0 };
  const reader = openSync(source, "r");
  const writer = openSync(target, "w");
  let copied = 0;
  const buffer = Buffer.allocUnsafe(65536);
  try {
    while (copied < limit) {
      const wanted = Math.min(buffer.length, limit - copied);
      const read = readSync(reader, buffer, 0, wanted, null);
      if (read === 0) break;
      let written = 0;
      while (written < read) {
        written += writeSync(writer, buffer, written, read - written);
      }
      copied += read;
    }
  } finally {
    closeSync(reader);
    closeSync(writer);
  }
  return { size, copied };
}

function isDirectory(path) {
  try {
    return statSync(path).isDirectory();
  } catch {
    return false;
  }
}

function main() {
  const args = parseArgs(process.argv.slice(2));
  const { junit, artifactsRoot, out, maxBytes } = args;
  mkdirSync(out, { recursive: true });

  let junitIsFile = false;
  try {
    junitIsFile = statSync(junit).isFile();
  } catch {
    junitIsFile = false;
  }
  if (!junitIsFile) {
    writeFileSync(join(out, "collection-summary.txt"), `junit: missing (${junit})\n`);
    console.error(`junit missing: ${junit}`);
    return 0;
  }

  copyFileSync(junit, join(out, "junit.xml"));
  const cases = failedCases(readFileSync(junit, "utf8"));
  writeFileSync(
    join(out, "failed-tests.txt"),
    cases.map(([binaryId, name]) => `${binaryId} ${name}\n`).join(""),
  );

  let copiedBytes = 0;
  let copiedFiles = 0;
  const missing = [];
  const truncated = [];
  const skipped = [];

  for (const [binaryId, name] of cases) {
    const sourceDir = join(artifactsRoot, testDir(binaryId, name));
    if (!isDirectory(sourceDir)) {
      missing.push(`${binaryId} ${name}`);
      continue;
    }
    const files = listFiles(sourceDir).sort((a, b) => {
      const relativeA = relative(sourceDir, a);
      const relativeB = relative(sourceDir, b);
      const payloadA = isPayload(relativeA) ? 1 : 0;
      const payloadB = isPayload(relativeB) ? 1 : 0;
      if (payloadA !== payloadB) return payloadA - payloadB;
      return relativeA < relativeB ? -1 : relativeA > relativeB ? 1 : 0;
    });
    for (const source of files) {
      const relativeSource = relative(sourceDir, source);
      const relativeTarget = join(testDir(binaryId, name), relativeSource);
      const target = join(out, "artifacts", relativeTarget);
      const remaining = Math.max(maxBytes - copiedBytes, 0);
      const { size, copied } = copyLimited(source, target, remaining);
      if (size === 0) {
        copiedFiles += 1;
        continue;
      }
      if (copied === 0) {
        skipped.push(`${relativeTarget} (${size} bytes)`);
        continue;
      }
      copiedFiles += 1;
      copiedBytes += copied;
      if (copied < size) {
        truncated.push(`${relativeTarget} (${copied}/${size} bytes)`);
      }
    }
  }

  const summary = [
    `junit: ${junit}`,
    `failed-tests: ${cases.length}`,
    `missing-artifact-dirs: ${missing.length}`,
    `max-bytes: ${maxBytes}`,
    `copied-bytes: ${copiedBytes}`,
    `copied-files: ${copiedFiles}`,
    `truncated-files: ${truncated.length}`,
    `skipped-files: ${skipped.length}`,
    ...missing.map((item) => `missing: ${item}`),
    ...truncated.map((item) => `truncated: ${item}`),
    ...skipped.map((item) => `skipped: ${item}`),
  ];
  writeFileSync(join(out, "collection-summary.txt"), `${summary.join("\n")}\n`);
  console.log(`collected ${cases.length} failed tests, ${copiedBytes} bytes -> ${out}`);
  return 0;
}

try {
  process.exit(main());
} catch (error) {
  console.error(error instanceof Error ? error.message : String(error));
  process.exit(1);
}
