# How a release of this fork is made

The version is in `Cargo.toml` and `Cargo.lock`, and `smooth.exe --version` prints it. `0.7.1012` would be the twelfth build of 0.7.10.

Our numbers are above upstream's until it changes its middle number: its 0.8.0 is above our 0.7.101. So the address keeps upstream out, not the number. The updater asks our server only, and refuses a file from anywhere else.

The commands are in fleet and run on Proxima. The program is built there with `x86_64-pc-windows-gnu`.

- **Publish.** A clean sync sets its version, and publishes by itself once `auto` is gone from smooth's `release` in fleet's `adopted.json`. It builds and checks everything before it pushes `main`. For a change of ours, run `bun scripts/smooth-release.ts version` in this checkout, say what is new under that version in `docs/fork/CHANGELOG.md`, and push `main`. Then `bun scripts/adopt.ts release smooth` runs the checks, builds, uploads and reads back. It refuses when a check fails, a version is out already, or the commit is not public. The notes link that commit, which is the source the GPL asks for.
- **Try first.** `adopt.ts release smooth --to <branch>` puts another branch on the channel `test`, which no installed copy reads.
- **Read it back.** `bun scripts/smooth-release.ts feed` shows the version, size and SHA-256 that installed copies are offered.
- **Take a bad one back.** `bun scripts/smooth-release.ts take-back <version>` offers the one before it again. A copy that has updated already stays on the bad one, because it takes higher numbers only. Revert on `main` and publish the next number.

Upstream does not sign its releases. Its updater compares size and SHA-256 with what GitHub says, tries the file with `--version`, and goes back when it does not start. Ours does all of that with the SHA-256 our server keeps for the release. It also holds the new file, compares the sum of what is on the disk, and only then tries it. Nobody can change it until it is in its place. Whatever the trial started ends with it, after 20 seconds at most. The key goes to `releases.kayzel.com/smooth` only.

The server shows the app to an admin only, so the program needs a key that reads this one app: `bun scripts/smooth-release.ts key %LOCALAPPDATA%\Smooth` writes `release-token` there, once per computer. Settings, Releases on home.kayzel.com revokes it.
