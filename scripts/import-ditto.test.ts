import { afterEach, beforeEach, expect, test } from "bun:test";
import { Database } from "bun:sqlite";
import { mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";

const exe = resolve(process.env.SMOOTH_EXE ?? "target/x86_64-pc-windows-gnu/debug/smooth.exe");
const command = [exe, "--import-ditto-stdin"];
let home: string;
beforeEach(() => {
  home = mkdtempSync(resolve("target/ditto-test-"));
  writeFileSync(join(home, "config.toml"), "[feeds]\nremember = 10\n");
});
afterEach(() => rmSync(home, { recursive: true, force: true }));
const env = () => ({ ...process.env, SMOOTH_HOME: home });
const items = () => JSON.parse(readFileSync(join(home, "stash.json"), "utf8")).items;
const send = (input: string) => Bun.spawnSync(command, { env: env(), stdin: Buffer.from(input) });

test("import_filters_and_caps", () => {
  const clips = Array.from({ length: 15 }, (_, i) => [100 - i, `fixture ${i}`]);
  const result = send(JSON.stringify([[101, "password=fake123456"], ...clips]));
  expect(result.exitCode).toBe(0);
  expect(result.stdout.toString()).toContain("skipped as secret 1");
  expect(items()).toHaveLength(10);
  expect(items()[0].at).toBe(100);
});

function dib(color: number) {
  const b = Buffer.alloc(48);
  b[0] = 40;
  b[4] = 2;
  b[8] = 1;
  b[12] = 1;
  b[14] = 32;
  b[40] = color;
  return b;
}

function runImport(source: string, destination = home) {
  const result = Bun.spawnSync([process.execPath, "scripts/import-ditto.ts", source, exe], { env: { ...env(), SMOOTH_HOME: destination } });
  expect(result.exitCode).toBe(0);
  return result.stdout.toString();
}

for (const readOnly of [false, true]) {
  test(readOnly ? "wal_import_from_read_only_folder" : "wal_import_leaves_no_sidecars", () => {
    const dir = mkdtempSync(join(home, "backup-"));
    const source = join(dir, "Ditto #100%.db");
    const db = new Database(source, { create: true });
    db.exec(`PRAGMA encoding='UTF-16le';
      PRAGMA journal_mode=WAL;
      CREATE TABLE Main (lID INTEGER, lDate INTEGER, bIsGroup INTEGER, stickyClipOrder REAL, clipOrder REAL);
      CREATE TABLE Data (lParentID INTEGER, strClipBoardFormat TEXT, ooData BLOB);
      INSERT INTO Main VALUES (1, 100, 0, 0, 9), (2, 200, 0, 1, 1), (3, 300, 0, 0, 2);`);
    for (const id of [1, 2, 3]) {
      db.run("INSERT INTO Data VALUES (?, 'CF_DIB', ?)", [id, dib(id)]);
      db.run("INSERT INTO Data VALUES (?, 'CF_UNICODETEXT', ?)", [id, Buffer.from(`example ${id}`, "utf16le")]);
    }
    db.close();
    const files = () => expect(readdirSync(dir)).toEqual(["Ditto #100%.db"]);
    files();
    const acl = (...args: string[]) => expect(Bun.spawnSync(["icacls", dir, ...args]).exitCode).toBe(0);
    try {
      if (readOnly) {
        acl("/deny", "*S-1-1-0:(WD,AD)");
        expect(() => writeFileSync(join(dir, "probe"), "")).toThrow();
      }
      expect(runImport(source)).toContain("converted from DIB 3");
      expect(items().map((i: { at: number }) => i.at)).toEqual([200, 100, 300, 200, 100, 300]);
      files();
    } finally {
      if (readOnly) acl("/remove:d", "*S-1-1-0");
    }
  });
}

test("import_preserves_png_bytes", () => {
  const source = join(home, "fixture.db");
  const db = new Database(source, { create: true });
  db.exec(`CREATE TABLE Main (lID INTEGER, lDate INTEGER, bIsGroup INTEGER);
    CREATE TABLE Data (lParentID INTEGER, strClipBoardFormat TEXT, ooData BLOB);
    INSERT INTO Main VALUES (1, 10, 0);`);
  db.run("INSERT INTO Data VALUES (1, 'CF_DIB', ?)", [dib(1)]);
  expect(runImport(source)).toContain("converted from DIB 1");
  const original = readFileSync(items()[0].kind.Image);
  const note = Buffer.from("tEXtTitle\0fixture");
  const chunk = Buffer.alloc(note.length + 8);
  chunk.writeUInt32BE(note.length - 4);
  note.copy(chunk, 4);
  chunk.writeUInt32BE(Bun.hash.crc32(note), chunk.length - 4);
  const png = Buffer.concat([original.subarray(0, 33), chunk, original.subarray(33)]);
  db.run("INSERT INTO Data VALUES (1, 'PNG', ?)", [png]);
  db.close();
  const fresh = mkdtempSync(join(home, "fresh-"));
  expect(runImport(source, fresh)).toContain("converted from DIB 0");
  const imported = JSON.parse(readFileSync(join(fresh, "stash.json"), "utf8")).items;
  expect(readFileSync(imported[0].kind.Image)).toEqual(png);
});

test("pictures_prefer_png_fall_back_skip_corruption_and_repeat", () => {
  const source = join(home, "fixture.db");
  const db = new Database(source, { create: true });
  db.run("CREATE TABLE Main (lID INTEGER, lDate INTEGER, bIsGroup INTEGER)");
  db.run("CREATE TABLE Data (lParentID INTEGER, strClipBoardFormat TEXT, ooData BLOB)");
  const add = (id: number, format: string, data: Buffer) =>
    db.run("INSERT INTO Data VALUES (?, ?, ?)", [id, format, data]);
  const run = () => runImport(source);
  db.run("INSERT INTO Main VALUES (1, 10, 0)");
  add(1, "CF_DIB", dib(1));
  expect(run()).toContain("converted from DIB 1");
  const png = readFileSync(items()[0].kind.Image);
  expect(png.subarray(1, 4).toString()).toBe("PNG");
  for (let id = 2; id <= 7; id++) {
    db.run("INSERT INTO Main VALUES (?, ?, 0)", [id, id]);
    add(id, "CF_DIB", id === 7 ? Buffer.alloc(3) : dib(id));
  }
  add(6, "PNG", png);
  add(5, "PNG", png.subarray(0, 10));
  db.close();
  expect(run()).toContain("Pictures read 7, converted from DIB 3, skipped: 1 already there, 2 over the count, 0 over the size, 1 invalid, written 3");
  expect(items().map((i: { at: number }) => i.at)).toEqual([10, 5, 4, 3]);
  expect(run()).toContain("skipped: 0 already there, 7 over the count, 0 over the size, 0 invalid, written 0");
  const stash = JSON.parse(readFileSync(join(home, "stash.json"), "utf8"));
  stash.items = stash.items.slice(0, 1);
  stash.items[0].picture.bytes = 399_999_999;
  writeFileSync(join(home, "stash.json"), JSON.stringify(stash));
  const files = () => readdirSync(join(home, "stash"), { recursive: true }).sort();
  const before = files();
  expect(run()).toContain("skipped: 2 already there, 0 over the count, 4 over the size, 1 invalid, written 0");
  expect(files()).toEqual(before);
  stash.items[0].picture.bytes = 400_000_000;
  writeFileSync(join(home, "stash.json"), JSON.stringify(stash));
  expect(run()).toContain("skipped: 0 already there, 0 over the count, 7 over the size, 0 invalid, written 0");
});

test("import_refuses_busy_folder", async () => {
  const start = () => Bun.spawn(command, { env: env(), stdin: "pipe", stderr: "pipe", stdout: "pipe" });
  const children = [start(), start()];
  try {
    const refused = await Promise.race(children.map(async child => { await child.exited; return child; }));
    expect(refused.exitCode).toBe(1);
    expect(await new Response(refused.stderr).text()).toContain("Close Smooth");
  } finally {
    for (const child of children) if (child.exitCode === null) child.stdin.end();
    await Promise.all(children.map(child => child.exited));
  }
});

test("import_rejects_bad_json_and_oversize_input", () => {
  expect(send("[bad").stderr.toString()).toContain("Invalid Ditto input");
  expect(send("[]".padEnd(12 * 1024 * 1024 + 1)).stderr.toString()).toContain("exceeds 12 MiB");
});

test("old_ditto_skips_bad_rows", () => {
  const source = join(home, "fixture.db");
  const db = new Database(source, { create: true });
  db.run("CREATE TABLE Main (lID INTEGER, lDate INTEGER, bIsGroup INTEGER, clipOrder REAL)");
  db.run("CREATE TABLE Data (lParentID INTEGER, strClipBoardFormat TEXT, ooData BLOB)");
  const text = (s: string) => Buffer.from(s, "utf16le");
  const data = [text("first\\Ā"), Buffer.from([1]), null, text("no date"), text("\ud800"), text("last\0\ud800"), ...Array(6).fill(text("extra"))];
  data.forEach((value, i) => {
    db.run("INSERT INTO Main VALUES (?, ?, 0, ?)", [i, i === 3 ? null : i, 20 - i]);
    db.run("INSERT INTO Data VALUES (?, 'CF_UNICODETEXT', ?)", [i, value]);
  });
  db.close();
  const result = Bun.spawnSync([process.execPath, "scripts/import-ditto.ts", source, exe], { env: env() });
  expect(result.exitCode).toBe(0);
  expect(result.stdout.toString()).toContain("Read 7, skipped as secret 0, skipped invalid 4, written 3");
  expect(items().map((i: { at: number }) => i.at)).toEqual([0, 5, 6]);
  expect(items()[1].kind.Text).toBe("last");
});

test("import_fills_past_duplicates_and_stops_at_the_byte_budget", () => {
  const source = join(home, "fixture.db");
  const db = new Database(source, { create: true });
  db.run("CREATE TABLE Main (lID INTEGER, lDate INTEGER, bIsGroup INTEGER, clipOrder REAL)");
  db.run("CREATE TABLE Data (lParentID INTEGER, strClipBoardFormat TEXT, ooData BLOB)");
  const rows = [...Array(10).fill("same"), ...Array.from({ length: 10 }, (_, i) => `older ${i}`), "x".repeat(1_400_000)];
  rows.forEach((value, i) => {
    db.run("INSERT INTO Main VALUES (?, ?, 0, ?)", [i, 1000 - i, 100 - i]);
    db.run("INSERT INTO Data VALUES (?, 'CF_UNICODETEXT', ?)", [i, Buffer.from(value, "utf16le")]);
  });
  for (let i = 0; i < 9; i++) {
    db.run("INSERT INTO Main VALUES (?, ?, 0, ?)", [100 + i, 2000 - i, 200 - i]);
    db.run("INSERT INTO Data VALUES (?, 'CF_UNICODETEXT', ?)", [100 + i, Buffer.from("y".repeat(1_400_000), "utf16le")]);
  }
  db.close();
  const result = Bun.spawnSync([process.execPath, "scripts/import-ditto.ts", source, exe], { env: env() });
  expect(result.exitCode).toBe(0);
  expect(items().length).toBe(10);
});
