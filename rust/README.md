# Game2Text Rust rewrite (Windows-first)

This folder contains the new Rust + Tauri + React implementation. It is intentionally separate from the existing Python application while the rewrite is underway. The legacy application remains unchanged.

## Current status

The desktop shell now includes a Windows-first capture prototype:

- Enumerate connected monitors and select one.
- Enumerate visible, non-minimized top-level application windows and select one by app name/title.
- Capture a still screenshot for either source.
- Live application-window sharing uses Windows Graphics Capture (WGC), receiving frames from Windows when the source updates rather than polling GDI. The preview is downscaled to a maximum width of 960 pixels before JPEG encoding to reduce UI/event overhead.
- Live display sharing still uses the original approximately 4 FPS XCap polling prototype.
- Capture is performed locally by Rust and JPEG frames are emitted to the React UI. No screen data is uploaded.

Live application-window capture now uses the Windows Graphics Capture API through the `windows-capture` crate. XCap remains responsible for enumerating windows and taking still screenshots. The WGC session is created once per selected window and delivers frames through an event callback; there is no per-frame window enumeration or fixed 250 ms sleep. The preview is resized to at most 960 pixels wide and encoded as JPEG before being sent to React. WGC requests a minimum 100 ms interval (roughly 10 FPS maximum) to keep JPEG/base64 event delivery from building up a queue of stale frames; the actual rate follows source/OS updates. If WGC cannot initialize, the app falls back to the slower XCap polling path.

This remains a preview pipeline, not a zero-copy OCR pipeline: WGC frames are read back from the GPU, JPEG-encoded, and sent through Tauri events. If profiling still shows lag, the next optimization is a native shared-memory/texture handoff or a low-latency video stream rather than sending base64 JPEG data URLs. The current implementation captures top-level native windows, not individual Chrome tabs. Tab capture requires a separate browser-mediated flow (such as `getDisplayMedia`).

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

Choose **Application window** to select a visible app window (for example, a game or Chrome window), or choose **Entire display** to capture a monitor. **Capture still** takes one screenshot. **Start capture** continuously updates the preview; click **Stop capture** to stop. Window previews use event-driven WGC updates (requested at roughly 10 FPS maximum; the OS/source determines the actual frame rate); if WGC cannot initialize, window sharing falls back to XCap polling. Display previews remain capped at approximately 4 FPS. Use **Refresh** after opening or closing windows.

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
