import { constants, Database } from "bun:sqlite";
import { pathToFileURL } from "node:url";
import { join } from "node:path";
import { tmpdir } from "node:os";

const [source, smooth] = Bun.argv.slice(2);
if (!source || !smooth) {
  console.error("Usage: bun scripts/import-ditto.ts <Ditto.db> <smooth.exe>");
  process.exit(2);
}

const home = process.env.SMOOTH_HOME ?? join(process.env.LOCALAPPDATA ?? tmpdir(), "Smooth");
const config = Bun.file(join(home, "config.toml"));
const settings = (await config.exists() ? Bun.TOML.parse(await config.text()) : {}) as { feeds?: { remember?: number } };
const remember = settings.feeds?.remember ?? 150;
const limit = Number.isSafeInteger(remember) ? Math.min(1000, Math.max(10, remember)) : 150;

const decode = new TextDecoder("utf-16le", { fatal: true });
function clip(at: number | null, data: Uint8Array | null): [number, string] | null {
  if (at === null || !Number.isSafeInteger(at) || !(data instanceof Uint8Array)) return null;
  let end = 0;
  while (end + 1 < data.length && (data[end] || data[end + 1])) end += 2;
  if (end + 1 === data.length) return null;
  try {
    return [at, decode.decode(data.subarray(0, end))];
  } catch {
    return null;
  }
}

const db = new Database(pathToFileURL(source).href + "?immutable=1", constants.SQLITE_OPEN_READONLY | constants.SQLITE_OPEN_URI);
const clips: string[] = [];
let bytes = 2;
try {
  const columns = new Set(db.query<{ name: string }, []>("PRAGMA table_info(Main)").all().map(c => c.name.toLowerCase()));
  const order = ["stickyClipOrder", "clipOrder", "lID"].filter(c => columns.has(c.toLowerCase())).map(c => `m.${c} DESC`);
  const rows = db.query<{ at: number | null; data: Uint8Array | null }, [number]>(`
    SELECT m.lDate AS at, CASE WHEN length(d.ooData) <= 3000002 THEN d.ooData END AS data
    FROM Main m JOIN Data d ON d.lParentID = m.lID
    WHERE m.bIsGroup = 0 AND d.strClipBoardFormat = 'CF_UNICODETEXT'
    ORDER BY ${order.join(", ")}
    LIMIT ?
  `);
  const seen = new Set<string>();
  for (const { at, data } of rows.iterate(limit * 4)) {
    const item = clip(at, data);
    if (item && seen.has(item[1])) continue;
    const row = JSON.stringify(item);
    const size = Buffer.byteLength(row) + 1;
    if (bytes + size > 12 * 1024 * 1024) continue;
    bytes += size;
    clips.push(row);
    if (item && seen.add(item[1]).size >= limit * 2) break;
  }
} finally {
  db.close();
}

const result = Bun.spawnSync([smooth, "--import-ditto-stdin", source], {
  stdin: Buffer.from(`[${clips.join(",")}]`),
  stdout: "inherit",
  stderr: "inherit",
});
process.exit(result.exitCode);
