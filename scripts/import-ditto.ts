import { Database } from "bun:sqlite";

const [source, smooth] = Bun.argv.slice(2);
if (!source || !smooth) {
  console.error("Usage: bun scripts/import-ditto.ts <Ditto.db> <smooth.exe>");
  process.exit(2);
}

const db = new Database(source, { readonly: true });
const clips: [number, string][] = [];
try {
  const rows = db.query<{ at: number; data: Uint8Array }, []>(`
    SELECT m.lDate AS at, d.ooData AS data
    FROM Main m JOIN Data d ON d.lParentID = m.lID
    WHERE m.bIsGroup = 0 AND d.strClipBoardFormat = 'CF_UNICODETEXT'
    ORDER BY m.stickyClipOrder DESC, m.clipOrder DESC, m.lID DESC
  `);
  const decode = new TextDecoder("utf-16le", { fatal: true });
  for (const { at, data } of rows.iterate()) {
    const text = decode.decode(data).split("\0", 1)[0];
    clips.push([at, text]);
  }
} finally {
  db.close();
}

const result = Bun.spawnSync([smooth, "--import-ditto-stdin"], {
  stdin: Buffer.from(JSON.stringify(clips)),
  stdout: "inherit",
  stderr: "inherit",
});
process.exit(result.exitCode);
