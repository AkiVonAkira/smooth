// bun scripts/fork-pictures.ts <smooth.exe> [name ...]   paints the pictures of .github/README.md, or only those named
// bun scripts/fork-pictures.ts check                     says which pictures the README lacks, and which it has too many
// Everything in them is made up by `--render`. Never put a capture of a real desktop here.
import { readdirSync } from "node:fs";
import { join } from "node:path";

const root = join(import.meta.dir, "..");
const dir = join(root, "docs/fork/images");
const shots: Record<string, string[]> = {
  bar: ["bar", "set=status.devices=true", "screen=1800x1080"],
  "start-emoji": ["start-emoji"],
  "start-units": ["start-units"],
  "start-currency": ["start-currency"],
  "start-windows": ["start-windows"],
  "start-clips": ["start-clips"],
  "start-sources": ["start-sources"],
  "start-code": ["start-code"],
  "start-confirm": ["start-confirm"],
  clips: ["clips"],
  shortcuts: ["settings-keys"],
  batteries: ["island-status", "set=status.devices=true"],
  bluetooth: ["bluetooth", "set=status.devices=true"],
  memory: ["memory"],
  "memory-open": ["memory-open"],
  cpu: ["cpu"],
  gpu: ["widget-gpu"],
  network: ["widget-network"],
  "menu-program": ["menu-program"],
  tasks: ["tasks"],
  "tasks-performance": ["tasks-performance"],
  "tasks-gpu": ["tasks-gpu"],
  "tasks-startup": ["tasks-startup"],
  "tasks-search": ["tasks-search"],
  "tasks-locked": ["tasks-locked"],
  "tasks-guarded": ["tasks-guarded"],
  "tasks-admin": ["tasks-admin"],
  "tasks-ask": ["tasks-ask"],
  steam: ["steam"],
  "steam-island": ["island-steam"],
  "steam-game": ["menu-game"],
  "steam-status": ["menu-steam-status"],
  "music-lyrics": ["pill-music-lyrics"],
  lyrics: ["player-lyrics"],
  "cover-thumbnail": ["pill-music", "set=pill.cover='thumbnail'"],
  "cover-fade": ["pill-music", "set=pill.cover='fade'"],
  "cover-blur": ["pill-music", "set=pill.cover='background'"],
  "music-keys": ["pill-music-keys", "set=pill.keys=true"],
  "quick-player": ["quick", "set=quick.player=true"],
  loading: ["pill-loading"],
  note: ["note", "set=alerts.card='top'"],
  "note-square": ["note", "set=alerts.card='top'", "set=look.corners=30"],
  notifications: ["settings-alerts"],
  "ai-limits": ["widget-ai", "t3", "many"],
  wallpaper: ["widget-wallpaper"],
  "windows-wide": ["windows-wide"],
  "corners-0": ["quick", "set=look.corners=0"],
  "corners-40": ["quick", "set=look.corners=40"],
  "corners-100": ["quick", "set=look.corners=100"],
  "one-screen": ["settings-islands-screen", "set=status.devices=true", "scroll=400"],
  keyboard: ["pill-keyboard"],
  vpn: ["vpn"],
  "win-x": ["menu-system"],
  repair: ["menu-tools"],
};
/** From the test machine, which has nothing of anybody on it. */
const captured = ["digits", "strip"];

const [exe, ...only] = process.argv.slice(2);
if (exe === "check") {
  const readme = await Bun.file(join(root, ".github/README.md")).text();
  const named = new Set([...readme.matchAll(/docs\/fork\/images\/([\w-]+)\.png/g)].map((m) => m[1]));
  const there = new Set(readdirSync(dir).map((f) => f.replace(/\.png$/, "")));
  const all = [...Object.keys(shots), ...captured];
  const wrong = [
    ...all.filter((n) => !named.has(n)).map((n) => `${n}: not in the README`),
    ...[...named].filter((n) => !there.has(n)).map((n) => `${n}: named in the README, but there is no picture`),
    ...[...there].filter((n) => !all.includes(n)).map((n) => `${n}: nothing here paints it`),
  ];
  console.log(wrong.join("\n") || `${named.size} pictures, all in the README`);
  process.exit(wrong.length ? 1 : 0);
}
if (!exe) throw new Error("which smooth.exe?");
const todo = Object.entries(shots).filter(([n]) => !only.length || only.includes(n));
let failed = 0;
const paint = async () => {
  for (let next = todo.shift(); next; next = todo.shift()) {
    const [name, args] = next;
    const p = Bun.spawn([exe, "--render", args[0], join(dir, `${name}.png`), ...args.slice(1)], { stdout: "ignore", stderr: "pipe" });
    const says = (await new Response(p.stderr).text()).trim();
    if (says) console.log(`${name}: ${says.split("\n")[0]}`);
    if (await p.exited) failed++;
  }
};
await Promise.all([paint(), paint(), paint(), paint()]);
process.exit(failed ? 1 : 0);
