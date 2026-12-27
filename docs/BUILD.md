# Building from source

You need Rust 1.90 or newer, Node.js 22 or newer, and the Tauri prerequisites for your system. Run everything in the top folder of the repository.

## Run it

```bash
npm start
```

This installs the packages, downloads FFmpeg on Windows, builds what changed and opens the window. The first run compiles everything and takes a few minutes; later runs open in seconds. `npm run dev` does the same. On Windows, install the tools once with:

```bash
winget install Microsoft.VisualStudio.2022.BuildTools --override "--passive --wait --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended"
```

```bash
winget install Rustlang.Rustup
```

## Make the installer

On Windows:

```bash
npm ci
```

```bash
npm run installer
```

This puts the installer and the portable ZIP in `release/`. It first downloads the FFmpeg Windows build, collects licence texts and renders the sample project.

On Linux, for Windows, with `mingw-w64` and `nsis` installed (and `ffmpeg` on the PATH):

```bash
rustup target add x86_64-pc-windows-gnu
npm ci
node scripts/prepare.mjs
npx tauri build --target x86_64-pc-windows-gnu
```

That installer is written to `target/x86_64-pc-windows-gnu/release/bundle/nsis`; `node scripts/package.mjs` copies it to `release/` and makes the portable ZIP. The workflow `.github/workflows/monsterfx.yml` builds on a Windows machine, then installs and tests the result on a second one.

## Tests

```bash
cargo test -p mfx-core -p mfx-app
npm run check
node tests/ui.mjs
```

`tests/ui.mjs` needs Playwright with Chromium and a release build of `mfx-dev`. It drives the interface in Chromium against the real engine and a mock AI server. `cargo run --release -p mfx-dev -- self-test out` runs the same end-to-end check as the installed program.

## Working on the interface

```bash
cargo run --release -p mfx-dev -- serve 4173
```

This serves `ui/dist` with the real engine at http://127.0.0.1:4173.
