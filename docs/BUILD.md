# Building from source

You need Rust 1.90 or newer, Node.js 22 or newer, and the Tauri prerequisites for your system. Run everything in the `monsterfx` folder.

```bash
npm ci
npm run ui
node scripts/prepare.mjs
```

`prepare.mjs` downloads the FFmpeg Windows build, collects licence texts and renders the sample project (this needs `ffmpeg` on the PATH).

On Windows, with the Visual Studio C++ build tools:

```bash
npx tauri build
```

On Linux, for Windows, with `mingw-w64` and `nsis` installed:

```bash
rustup target add x86_64-pc-windows-gnu
npx tauri build --target x86_64-pc-windows-gnu
```

The installer is written to `target/<target>/release/bundle/nsis`. `node scripts/package.mjs` copies it to `release/` and makes the portable ZIP.

## Tests

```bash
cargo test -p mfx-core -p mfx-app
npm run check
node tests/ui.mjs
```

`tests/ui.mjs` drives the interface in Chromium against the real engine and a mock AI server. `cargo run --release -p mfx-dev -- self-test out` runs the same end-to-end check as the installed program.

## Working on the interface

```bash
cargo run --release -p mfx-dev -- serve 4173
```

This serves `ui/dist` with the real engine at http://127.0.0.1:4173.
