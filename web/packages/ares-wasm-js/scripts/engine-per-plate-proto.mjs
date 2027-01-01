import http from "node:http";
import fs from "node:fs";
import path from "node:path";
import { spawn } from "node:child_process";
const HOME = "/home/indexyz";
const ENGINE = process.env.ENGINE || `${HOME}/ares-evidence/w30/todo791/engineA`;
const PLATES = `${HOME}/ares-evidence/w30/todo791/plates`;
const CATALOG = `${HOME}/ares-evidence/w30/todo791/system-presets.json`;
const CHROME_WRAPPER = process.env.CHROME_WRAPPER || `${HOME}/ares-evidence/w30/todo791/chrome-24-27`;
const CDP_PORT = Number(process.env.CDP_PORT || "4338");
const HTTP_PORT = Number(process.env.HTTP_PORT || "4329");
const OUT = process.argv[2] || `${HOME}/ares-evidence/w30/todo791/epp.json`;
const HTML = `<!doctype html><meta charset="utf-8"><script>
window.events=[];
window.addEventListener('error', e=>window.events.push({type:'error',message:String(e.message)}));
window.addEventListener('unhandledrejection', e=>window.events.push({type:'unhandledrejection',message:String(e.reason)}));
let workers=[]; let pending=new Map(); let nextReq=1;
function call(w, body){ return new Promise((resolve,reject)=>{ const id=nextReq++; pending.set(id,{resolve,reject,w}); w.postMessage({id,...body}); }); }
window.terminateAll = () => { for (const p of pending.values()) p.reject(new Error('cancelled')); pending.clear(); for (const w of workers) w.terminate(); workers=[]; };
window.run = async (name, n, opts={}) => {
  const bytes = new Uint8Array(await (await fetch('/files/'+name+'.3mf')).arrayBuffer());
  const catalogJson = await (await fetch('/catalog.json')).text();
  const t0 = performance.now();
  const ready = [];
  workers = Array.from({length:n}, () => new Worker('/proto-worker.mjs', {type:'module'}));
  workers.forEach((w, wi) => {
    w.onerror = (e) => window.events.push({type:'worker.onerror', worker:wi, message:String(e.message||e)});
    w.onmessage = ({data}) => {
      if (data && data.id !== undefined) {
        const p=pending.get(data.id); if(!p) return; pending.delete(data.id);
        if (data.ok) p.resolve(data.value); else p.reject(new Error(data.error));
      }
    };
  });
  let cancelled=false;
  let cancelTimer=null;
  const results={};
  let firstReady=null, lastReady=null;
  const startPromise = Promise.all(workers.map(async (w, wi) => {
    const r = await call(w, {kind:'init', bytes: bytes.slice(), filename: name+'.3mf', catalogJson});
    const t = performance.now()-t0;
    ready.push({worker:wi, ready_ms:t, ...r});
    return wi;
  }));
  const allReady = await startPromise;
  const readyAt = performance.now()-t0;
  if (opts.cancelAfterMs !== undefined) {
    cancelTimer = setTimeout(() => { if (!cancelled) { cancelled=true; window.terminateAll(); } }, opts.cancelAfterMs);
  }
  const plates=[1,2,3,4]; let next=0; let done=0;
  await new Promise((resolve) => {
    const check = () => { if (done===plates.length || cancelled) { if (cancelTimer) clearTimeout(cancelTimer); resolve(); } };
    const assign = async (wi) => {
      while (!cancelled && next < plates.length) {
        const plate = plates[next++];
        try {
          const r = await call(workers[wi], {kind:'slice', plate});
          const t = performance.now()-t0;
          results[plate] = {plate, ...r, ready_ms:t, worker:wi};
          if (firstReady === null) firstReady = t;
          lastReady = t;
        } catch(e) {
          results[plate] = {plate, error:String(e), cancelled:true};
        }
        done++;
        if (done===plates.length || cancelled) break;
      }
      check();
    };
    if (cancelled) { check(); return; }
    for (let wi=0; wi<workers.length; wi++) assign(wi).catch(()=>{});
    check();
  });
  return {name, workers:n, worker_ready:ready, all_workers_ready_ms:readyAt, first_ms:firstReady, last_ms:lastReady, results, cancelled, events: window.events};
};
</script>`;
const WORKER = `import init, * as W from '/wasm/ares_wasm.js';
const __is = WebAssembly.instantiateStreaming ? WebAssembly.instantiateStreaming.bind(WebAssembly) : null;
if (__is) WebAssembly.instantiateStreaming = async (resp, imports) => { const r = await __is(resp, imports); self.__wm = r.instance.exports.memory; return r; };
let session=null, catalog=null;
self.onmessage = async ({data}) => {
  const {id, kind} = data;
  try {
    if (kind === 'init') {
      const t0=performance.now();
      await init({module_or_path:'/wasm/ares_wasm_bg.wasm'});
      const initMs=performance.now()-t0;
      let catalogMs=0;
      if (data.catalogJson) { const c0=performance.now(); catalog = W.PresetCatalog.fromJson(data.catalogJson); catalogMs=performance.now()-c0; }
      const l0=performance.now();
      session = new W.PlaterSession(data.bytes, data.filename);
      const loadMs=performance.now()-l0;
      self.postMessage({id, ok:true, value:{init_ms:initMs, catalog_ms:catalogMs, load_ms:loadMs, total_ms:performance.now()-t0, memory:self.__wm?self.__wm.buffer.byteLength:0, catalog_bytes:data.catalogJson?data.catalogJson.length:0}});
    } else if (kind === 'slice') {
      const t0=performance.now();
      const out=await session.sliceProcessed(data.plate, undefined, false, undefined);
      const ms=performance.now()-t0;
      const gcode=out.takeGcode(); const len=gcode.length;
      const hash=await crypto.subtle.digest('SHA-256', gcode);
      const sha=[...new Uint8Array(hash)].map(b=>b.toString(16).padStart(2,'0')).join('');
      out.free();
      self.postMessage({id, ok:true, value:{ms, gcode:len, sha, memory:self.__wm?self.__wm.buffer.byteLength:0}});
    } else if (kind === 'free') {
      if (session) { session.free(); session=null; }
      if (catalog) { catalog.free(); catalog=null; }
      self.postMessage({id, ok:true, value:{}});
    }
  } catch(e) { self.postMessage({id, ok:false, error:String(e)}); }
};
`;
const headers = {
  "Cross-Origin-Opener-Policy": "same-origin",
  "Cross-Origin-Embedder-Policy": "require-corp",
  "Cross-Origin-Resource-Policy": "same-origin",
};
const mime = { ".js": "text/javascript", ".mjs": "text/javascript", ".wasm": "application/wasm" };
const server = http.createServer((req, res) => {
  const u = new URL(req.url, "http://localhost");
  const p = decodeURIComponent(u.pathname);
  if (p === "/favicon.ico") {
    res.writeHead(204, headers);
    res.end();
    return;
  }
  if (p === "/") {
    res.writeHead(200, { ...headers, "Content-Type": "text/html", "Cache-Control": "no-store" });
    res.end(HTML);
    return;
  }
  if (p === "/proto-worker.mjs") {
    res.writeHead(200, { ...headers, "Content-Type": "text/javascript", "Cache-Control": "no-store" });
    res.end(WORKER);
    return;
  }
  if (p === "/catalog.json") {
    res.writeHead(200, { ...headers, "Content-Type": "application/json", "Cache-Control": "public, max-age=3600" });
    res.end(fs.readFileSync(CATALOG));
    return;
  }
  let f = null;
  if (p === "/wasm/") f = path.resolve(ENGINE, "ares_wasm.js");
  else if (p.startsWith("/wasm/")) {
    const cand = path.resolve(ENGINE, p.slice(6));
    if (cand.startsWith(path.resolve(ENGINE) + path.sep)) f = cand;
  } else if (p.startsWith("/files/")) {
    const cand = path.resolve(PLATES, path.basename(p));
    if (cand.startsWith(path.resolve(PLATES) + path.sep)) f = cand;
  }
  if (f && fs.existsSync(f) && fs.statSync(f).isFile()) {
    res.writeHead(200, {
      ...headers,
      "Content-Type": mime[path.extname(f)] || "application/octet-stream",
      "Cache-Control": "public, max-age=3600",
    });
    fs.createReadStream(f).pipe(res);
  } else {
    res.writeHead(404, headers);
    res.end("missing " + p);
  }
});
await new Promise((r) => server.listen(HTTP_PORT, "127.0.0.1", r));
const userDir = `/tmp/ares-epp-${process.pid}`;
fs.rmSync(userDir, { recursive: true, force: true });
const chrome = spawn(
  CHROME_WRAPPER,
  [
    "--headless=new",
    `--remote-debugging-port=${CDP_PORT}`,
    `--user-data-dir=${userDir}`,
    "--no-first-run",
    "--no-default-browser-check",
    "--disable-gpu",
    "--no-sandbox",
    "--use-angle=swiftshader",
    "--enable-unsafe-swiftshader",
    "--enable-precise-memory-info",
    "about:blank",
  ],
  { stdio: ["ignore", "ignore", "ignore"], env: process.env },
);
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
let wsUrl;
for (let i = 0; i < 100; i++) {
  try {
    const v = await (await fetch(`http://127.0.0.1:${CDP_PORT}/json/version`)).json();
    if (v.webSocketDebuggerUrl) {
      wsUrl = v.webSocketDebuggerUrl;
      break;
    }
  } catch {}
  await sleep(100);
}
if (!wsUrl) throw new Error("no CDP");
const ws = new WebSocket(wsUrl);
await new Promise((res, rej) => {
  ws.onopen = res;
  ws.onerror = rej;
});
let nextId = 0;
const pending = new Map();
const events = [];
ws.onmessage = (e) => {
  const m = JSON.parse(e.data);
  if (m.id) {
    const p = pending.get(m.id);
    pending.delete(m.id);
    if (m.error) p.reject(new Error(JSON.stringify(m.error)));
    else p.resolve(m.result);
  } else events.push(m);
};
const send = (method, params = {}, sessionId) =>
  new Promise((resolve, reject) => {
    const id = ++nextId;
    pending.set(id, { resolve, reject });
    ws.send(JSON.stringify({ id, method, params, ...(sessionId ? { sessionId } : {}) }));
  });
const evaluate = async (sessionId, expression, awaitPromise = true, timeoutMs = 300000) => {
  const p = send("Runtime.evaluate", { expression, awaitPromise, returnByValue: true }, sessionId);
  if (!timeoutMs) return (await p).result?.value;
  const t = new Promise((_, rej) => setTimeout(() => rej(new Error("evaluate timeout")), timeoutMs));
  const r = await Promise.race([p, t]);
  if (r.exceptionDetails) throw new Error(JSON.stringify(r.exceptionDetails));
  return r.result?.value;
};
const rssMb = () => {
  let total = 0;
  for (const d of fs.readdirSync("/proc")) {
    if (!/^\d+$/.test(d)) continue;
    try {
      const cwd = fs.readlinkSync(`/proc/${d}/cwd`);
      if (!cwd.includes("/todo791/run")) continue;
      const st = fs.readFileSync(`/proc/${d}/status`, "utf8");
      const m = st.match(/^VmRSS:\s+(\d+)\s+kB/m);
      if (m) total += Number(m[1]) / 1024;
    } catch {}
  }
  return Math.round(total);
};
const loadavg = () => fs.readFileSync("/proc/loadavg", "utf8").trim();
const { execFileSync } = await import("node:child_process");
const who = () => {
  if (process.env.ARES_WHO_ENABLE === "0") return { lines: [], foreign: [] };
  const out = execFileSync("bash", [`${HOME}/ares-coord/bin/who-cpu.sh`, "24", "27", "2"], { encoding: "utf8" });
  const lines = out.trim() ? out.trim().split("\n") : [];
  const foreign = lines.filter((l) => {
    const m = l.match(/^\s*(\d+)%/);
    return m && Number(m[1]) > 10 && !l.includes("todo791");
  });
  return { lines, foreign };
};
const result = { engine: ENGINE, runs: [] };
try {
  const { targetId: pageTarget } = await send("Target.createTarget", { url: "about:blank" });
  const { sessionId: pageSession } = await send("Target.attachToTarget", { targetId: pageTarget, flatten: true });
  await send("Page.enable", {}, pageSession);
  await send("Runtime.enable", {}, pageSession);
  await send("Page.navigate", { url: `http://127.0.0.1:${HTTP_PORT}/` }, pageSession);
  for (let i = 0; i < 200; i++) {
    try {
      if (await evaluate(pageSession, "document.readyState==='complete' && typeof window.run==='function'")) break;
    } catch {}
    await sleep(50);
  }
  const cases =
    process.env.CASES === "none"
      ? []
      : (
          process.env.CASES ||
          "four-equal:1,four-equal:2,four-equal:4,four-different:1,four-different:2,four-different:4"
        ).split(",");
  const runs = Number(process.env.RUNS || "3");
  result.discarded = {};
  for (const c of cases) {
    const [name, nstr] = c.split(":");
    const n = Number(nstr);
    let counted = 0,
      discarded = 0,
      attempts = 0;
    while (counted < runs && attempts < 20) {
      attempts++;
      const before = who();
      if (before.foreign.length) {
        discarded++;
        console.log(JSON.stringify({ case: c, discarded, foreignBefore: before.foreign.length }));
        continue;
      }
      const rssBefore = rssMb();
      const load = loadavg();
      const out = await evaluate(pageSession, `window.run(${JSON.stringify(name)}, ${n})`, true, 300000);
      const rssAfter = rssMb();
      const after = who();
      if (after.foreign.length) {
        discarded++;
        console.log(JSON.stringify({ case: c, discarded, foreignAfter: after.foreign.length }));
        await evaluate(pageSession, "window.terminateAll()");
        await sleep(1000);
        continue;
      }
      const row = { case: c, name, n, run: counted, load, rss_before: rssBefore, rss_after: rssAfter, ...out };
      result.runs.push(row);
      counted++;
      console.log(
        JSON.stringify({
          case: c,
          run: row.run,
          first_ms: out.first_ms && Math.round(out.first_ms),
          last_ms: out.last_ms && Math.round(out.last_ms),
          all_ready: out.all_workers_ready_ms && Math.round(out.all_workers_ready_ms),
          ready: out.worker_ready.map((x) => Math.round(x.ready_ms)),
          wasm: out.worker_ready.map((x) => x.memory),
          rss_before: rssBefore,
          rss_after: rssAfter,
          load: load.split(" ")[0],
          shas: Object.fromEntries(Object.entries(out.results).map(([k, v]) => [k, v.sha && v.sha.slice(0, 8)])),
          errors: out.events,
        }),
      );
      await evaluate(pageSession, "window.terminateAll()");
      await sleep(1000);
      result.runs[result.runs.length - 1].rss_after_terminate = rssMb();
    }
    result.discarded[c] = discarded;
  }
  // cancel behavior on four-different with 4 workers (clean check)
  for (let a = 0; a < 10; a++) {
    const before = who();
    if (before.foreign.length) continue;
    const rssBefore = rssMb();
    const out = await evaluate(pageSession, `window.run('four-different', 4, {cancelAfterMs: 1200})`, true, 60000);
    const rssAfter = rssMb();
    const after = who();
    if (after.foreign.length) {
      await evaluate(pageSession, "window.terminateAll()");
      await sleep(1000);
      continue;
    }
    await sleep(3000);
    const rssLater = rssMb();
    result.cancel = { rss_before: rssBefore, rss_after: rssAfter, rss_after_3s: rssLater, out };
    console.log(
      JSON.stringify({
        cancel: true,
        rss_before: rssBefore,
        rss_after: rssAfter,
        rss_after_3s: rssLater,
        results: out.results,
        events: out.events,
      }),
    );
    break;
  }
  fs.writeFileSync(OUT, JSON.stringify(result, null, 2));
} catch (e) {
  result.error = String(e);
  fs.writeFileSync(OUT, JSON.stringify(result, null, 2));
  console.error(e);
  process.exitCode = 1;
} finally {
  try {
    ws.close();
  } catch {}
  server.close();
  chrome.kill();
  await sleep(500);
  for (const d of fs.readdirSync("/proc")) {
    if (!/^\d+$/.test(d)) continue;
    try {
      if (fs.readlinkSync(`/proc/${d}/cwd`).includes("/todo791/run")) {
        try {
          process.kill(Number(d), "SIGKILL");
        } catch {}
      }
    } catch {}
  }
  fs.rmSync(userDir, { recursive: true, force: true });
}
process.exit(process.exitCode ?? 0);
