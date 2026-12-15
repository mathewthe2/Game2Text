# Game2Text Rust rewrite (Windows-first)

This folder contains the new Rust + Tauri + React implementation. It is intentionally separate from the existing Python application while the rewrite is underway. The legacy application remains unchanged and is still the production implementation.

## Current status

Foundation only: Tauri 2 desktop shell, React + TypeScript + Vite frontend, a Rust backend command invoked from the UI, and a Cargo workspace. OCR, screen capture, Textractor, dictionaries, translation, Anki, and legacy configuration migration are not implemented yet.

## Windows development prerequisites

On Windows 10/11, install:

1. **Rust (MSVC toolchain):** https://rustup.rs/ . Choose the `x86_64-pc-windows-msvc` default toolchain.
2. **Visual Studio Build Tools 2022:** https://visualstudio.microsoft.com/visual-cpp-build-tools/ . Select **Desktop development with C++**, including the MSVC v143 toolset and a Windows 10 or 11 SDK.
3. **WebView2 Runtime:** https://developer.microsoft.com/microsoft-edge/webview2/ . It is normally already installed on current Windows 10/11 systems.
4. **Node.js LTS (20 or newer):** https://nodejs.org/ .
5. **Git:** https://git-scm.com/ .

Open a new PowerShell window after installing prerequisites.

## Run the desktop app

From the repository root:

```powershell
cd rust
rustup show
rustc --version
node --version
npm --version

cd apps/desktop
npm install
npm run tauri dev
```

The first run downloads and compiles Rust dependencies, so it can take a few minutes. A Game2Text desktop window should open. It displays a status panel and a **Test Rust backend** button. Clicking the button calls the Rust `ping` Tauri command and displays its response.

Leave PowerShell open while developing. Stop the app with `Ctrl+C`.

## Build a Windows application bundle

From `rust/apps/desktop`:

```powershell
npm run tauri build
```

Generated bundles are placed under `src-tauri/target/release/bundle` (the installer format depends on the available Windows tooling).

## Useful checks

From `rust`:

```powershell
cargo fmt --all -- --check
cargo test --workspace
```

From `rust/apps/desktop`:

```powershell
npm run typecheck
npm run build
```

## Project layout

```text
rust/
  Cargo.toml
  README.md
  apps/desktop/
    package.json
    index.html
    src/                 # React + TypeScript
    src-tauri/
      Cargo.toml
      build.rs
      tauri.conf.json
      icons/icon.ico     # Windows executable/resource icon
      capabilities/
      src/               # Rust desktop entry point and commands
```

## Design direction

- Keep shared application logic in Rust crates as the rewrite grows.
- Put Windows APIs and Windows-only dependencies behind platform-specific modules/crates.
- Keep React responsible for presentation and interaction, with typed Tauri commands/events as the boundary.
- Preserve the existing UI's appearance and behavior; this starter does not replace or modify the legacy UI yet.
- Do not add Python as a runtime dependency to the new application. External tools such as Textractor or Tesseract may remain managed dependencies where appropriate.
