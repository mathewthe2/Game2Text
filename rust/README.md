# Game2Text Rust rewrite (Windows-first)

This folder contains the new Rust + Tauri + React implementation. It is intentionally separate from the existing Python application while the rewrite is underway. The legacy application remains unchanged.

## Current status

The desktop shell now includes a Windows-first capture prototype:

- Enumerate connected monitors and select one.
- Enumerate visible, non-minimized top-level application windows and select one by app name/title.
- Capture a still screenshot or start/stop a live preview for either source (about 4 frames per second).
- Capture is performed locally by Rust and JPEG frames are emitted to the React UI. No screen data is uploaded.

Window capture currently uses XCap's Windows window-capture backend. It captures a top-level window, not an individual Chrome tab. Browser tab capture requires a separate browser-mediated flow (such as `getDisplayMedia`) and is not included in this native-window prototype. Some hardware-accelerated or protected windows may require a Windows Graphics Capture backend; the OBS Windows capture plugin is the reference for a later WGC/BitBlt fallback.

OCR, region selection, Textractor, dictionaries, translation, Anki, and legacy configuration migration are not implemented yet.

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
cd rust/apps/desktop
npm install
npm run tauri dev
```

Choose **Application window** to select a visible app window (for example, a game or Chrome window), or choose **Entire display** to capture a monitor. **Capture still** takes one screenshot. **Start capture** continuously updates the preview; click **Stop capture** to stop. The initial preview is capped at approximately 4 FPS to keep CPU and event traffic modest. Use **Refresh** after opening or closing windows.

The first run downloads and compiles Rust dependencies, so it can take a few minutes. Stop the app with `Ctrl+C`.

## Build a Windows application bundle

From `rust/apps/desktop`:

```powershell
npm run tauri build
```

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
      icons/icon.ico
      capabilities/
      src/               # Rust desktop entry point, capture and commands
```

## Design direction

- Keep shared application logic in Rust crates as the rewrite grows.
- Keep Windows-specific implementation behind platform-specific modules/crates as platform support expands.
- Keep React responsible for presentation and interaction, with typed Tauri commands/events as the boundary.
- Do not add Python as a runtime dependency to the new application.
