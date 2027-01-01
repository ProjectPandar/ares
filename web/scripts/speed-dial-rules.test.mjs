import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { test } from "node:test";
import { fileURLToPath } from "node:url";
import vm from "node:vm";
import {
  actionCategory,
  actionLabel,
  commandList,
  commandSections,
  completionFor,
  filterTabs,
  modeFilterFromQuery,
  nextSel,
  resultCountText,
  revealTarget,
  searchActions,
  spacerHeight,
} from "../app/src/speedDial/rules.ts";
import { speedDialPool } from "../app/src/speedDial/actions.ts";
import { SPEED_DIAL_CATALOG } from "../app/src/speedDial/catalog.ts";

const repo = fileURLToPath(new URL("../../", import.meta.url));
const orca = resolve(process.env.ORCA_SLICER_DIR ?? join(repo, "OrcaSlicer"));
const speedDialDir = join(orca, "resources/web/dialog/SpeedDial");

function loadOriginal() {
  const ctx = {};
  ctx.window = ctx;
  vm.createContext(ctx);
  vm.runInContext(readFileSync(join(orca, "resources/web/js/fuzzy-search.js"), "utf8"), ctx);
  vm.runInContext(readFileSync(join(speedDialDir, "speeddial.js"), "utf8"), ctx);
  return ctx;
}

function comparablePool(pool) {
  return pool.map((action) => ({
    id: action.id,
    title: action.title,
    source: action.source,
    group: action.group,
    kind: action.kind,
    input: action.input ?? "",
    icon: action.icon,
    mode: action.mode,
    desc: action.desc ?? "",
    wiki: false,
  }));
}

const plain = (value) => JSON.parse(JSON.stringify(value));

function rangesFor(index, id) {
  const entry = index[id];
  return entry
    ? {
        title: entry.title ?? null,
        group: entry.group ?? null,
        source: entry.source ?? null,
        plugin: entry.plugin ?? null,
        title_en: entry.title_en ?? null,
        group_en: entry.group_en ?? null,
        source_en: entry.source_en ?? null,
        full_label_en: entry.full_label_en ?? null,
      }
    : null;
}

function queryList(pool) {
  const titles = [...new Set(pool.map((action) => action.title))];
  const words = [
    ...new Set(
      titles.flatMap((title) =>
        title
          .toLowerCase()
          .split(/[^a-z0-9]+/)
          .filter(Boolean),
      ),
    ),
  ].sort();
  const queries = [...words];
  // Every adjacent or cross-title two-word mix, deterministically sampled.
  for (let i = 0; i < words.length; i++) {
    for (let j = i + 1; j < words.length; j++) {
      if (queries.length >= 160) break;
      queries.push(`${words[i]} ${words[j]}`);
    }
    if (queries.length >= 160) break;
  }
  // Typing errors (missing, transposed and extra letters) from real titles.
  for (const title of titles) {
    if (queries.length >= 200) break;
    const word = title
      .toLowerCase()
      .split(/[^a-z0-9]+/)
      .find((part) => part.length >= 5);
    if (!word) continue;
    const middle = Math.floor(word.length / 2);
    queries.push(word.slice(0, middle) + word.slice(middle + 1));
    queries.push(word.slice(0, middle - 1) + word[middle] + word[middle - 1] + word.slice(middle + 1));
    queries.push(word.slice(0, middle) + "x" + word.slice(middle));
  }
  queries.push("zzzz", "   ", "layer height");
  for (const word of words) {
    if (queries.length >= 260) break;
    queries.push(word.slice(1), word + "s", `${word} ${word.slice(0, 2)}`);
  }
  for (let i = 0; queries.length < 260 && i < titles.length; i++) {
    const title = titles[i];
    queries.push(
      title.toLowerCase(),
      title
        .toLowerCase()
        .replace(/[aeiou]/g, "")
        .slice(0, 8),
    );
  }
  return [...new Set(queries)].slice(0, Math.max(200, words.length + 1));
}

test("rules match the original speeddial.js search and completion on the complete Ares pool", () => {
  const original = loadOriginal();
  const pool = comparablePool(speedDialPool());
  assert.ok(pool.length > 20, "the Ares command pool is populated");
  const tableById = new Map(speedDialPool().map((action) => [action.id, action]));
  for (const entry of SPEED_DIAL_CATALOG) {
    const action = tableById.get(entry.id);
    assert.ok(action, `catalog id ${entry.id} is in the command table`);
    assert.deepEqual(
      { title: entry.title, group: entry.group, icon: entry.icon },
      { title: action.title, group: action.group, icon: action.icon },
      `catalog metadata for ${entry.id} matches the command table`,
    );
  }
  const queries = queryList(pool);
  assert.ok(queries.length >= 200, "at least 200 comparison queries");
  assert.equal(queries[0] !== undefined && queries.includes(""), false);
  queries.unshift("");

  let checked = 0;
  for (const query of queries) {
    const ours = searchActions(pool, query);
    const theirs = original.searchActions(pool, query);
    assert.deepEqual(
      ours.list.map((action) => action.id),
      Array.from(theirs, (action) => action.id),
      `ids for query ${JSON.stringify(query)}`,
    );
    for (const action of theirs) {
      assert.deepEqual(
        rangesFor(ours.matchIndex, action.id),
        plain(rangesFor(vm.runInContext("matchIndex", original), action.id)),
        `ranges for ${action.id} on ${JSON.stringify(query)}`,
      );
    }
    assert.deepEqual(
      plain(completionFor(query, ours.list)),
      plain(original.completionFor(query, theirs)),
      `completion for ${JSON.stringify(query)}`,
    );
    checked += 1;
  }
  assert.equal(checked, queries.length);
});

test("grouping, listing, sections and small helpers match the original", () => {
  const original = loadOriginal();
  const pool = comparablePool(speedDialPool());
  const oursEmpty = commandList(pool, [], "");
  const theirsEmpty = original.commandList(pool, [], "");
  assert.deepEqual(
    oursEmpty.map((action) => action.id),
    Array.from(theirsEmpty, (action) => action.id),
  );
  const oursTyped = commandList(pool, [], "export");
  const theirsTyped = original.commandList(pool, [], "export");
  assert.deepEqual(
    oursTyped.map((action) => action.id),
    Array.from(theirsTyped, (action) => action.id),
  );
  assert.deepEqual(plain(commandSections(oursEmpty, 0, "")), plain(original.commandSections(theirsEmpty, 0, "")));
  assert.deepEqual(
    Object.fromEntries(pool.map((action) => [action.id, actionCategory(action)])),
    plain(Object.fromEntries(pool.map((action) => [action.id, original.actionCategory(action)]))),
  );
  assert.deepEqual(
    Object.fromEntries(pool.map((action) => [action.id, actionLabel(action, pool)])),
    plain(Object.fromEntries(pool.map((action) => [action.id, original.actionLabel(action, pool)]))),
  );
  for (const [sel, key, listLen, favLen] of [
    [{ zone: "list", i: 2 }, "ArrowDown", 3, 0],
    [{ zone: "list", i: 0 }, "ArrowUp", 3, 0],
    [{ zone: "list", i: 0 }, "ArrowUp", 3, 2],
    [{ zone: "fav", i: 1 }, "ArrowDown", 3, 2],
  ]) {
    assert.deepEqual(nextSel(sel, key, listLen, favLen), plain(original.nextSel(sel, key, listLen, favLen)));
  }
  assert.equal(revealTarget(200, 50, 100), original.revealTarget(200, 50, 100));
  assert.equal(spacerHeight(100, 50, 3, 1), original.spacerHeight(100, 50, 3, 1));
  assert.equal(resultCountText(100, 3, "lay"), original.resultCountText(100, 3, "lay"));
  assert.equal(resultCountText(100, 100, ""), original.resultCountText(100, 100, ""));
  assert.deepEqual(modeFilterFromQuery("advanced expert"), plain(original.modeFilterFromQuery("advanced expert")));
  const tabs = [
    { id: "home", title: "Home" },
    { id: "prepare", title: "Prepare" },
    { id: "monitor", title: "Device" },
  ];
  assert.deepEqual(
    filterTabs(tabs, "prep").map((tab) => tab.id),
    Array.from(original.filterTabs(tabs, "prep"), (tab) => tab.id),
  );
  assert.deepEqual(
    filterTabs(tabs, "").map((tab) => tab.id),
    Array.from(original.filterTabs(tabs, ""), (tab) => tab.id),
  );
});
