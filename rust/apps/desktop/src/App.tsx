import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

type CaptureTargetType = "window" | "display";

type MonitorInfo = {
  id: number;
  name: string;
  width: number;
  height: number;
  primary: boolean;
};

type WindowInfo = {
  id: number;
  title: string;
  appName: string;
  width: number;
  height: number;
};

type ScreenFrame = {
  dataUrl: string;
  width: number;
  height: number;
};

export default function App() {
  const [message, setMessage] = useState("The Rust backend is ready to be tested.");
  const [busy, setBusy] = useState(false);
  const [monitors, setMonitors] = useState<MonitorInfo[]>([]);
  const [windows, setWindows] = useState<WindowInfo[]>([]);
  const [targetType, setTargetType] = useState<CaptureTargetType>("window");
  const [monitorId, setMonitorId] = useState<number | null>(null);
  const [windowId, setWindowId] = useState<number | null>(null);
  const [frame, setFrame] = useState<ScreenFrame | null>(null);
  const [sharing, setSharing] = useState(false);
  const [captureBusy, setCaptureBusy] = useState(false);

  useEffect(() => {
    let unlistenFrame: (() => void) | undefined;
    let unlistenError: (() => void) | undefined;
    let unlistenStopped: (() => void) | undefined;
    let unlistenWarning: (() => void) | undefined;
    let mounted = true;

    async function initialize() {
      await Promise.all([refreshDisplays(true), refreshWindows(true)]);

      unlistenFrame = await listen<ScreenFrame>("screen-frame", (event) => {
        if (mounted) setFrame(event.payload);
      });
      unlistenError = await listen<string>("screen-capture-error", (event) => {
        if (mounted) {
          setMessage(event.payload);
          setSharing(false);
        }
      });
      unlistenStopped = await listen("screen-share-stopped", () => {
        if (mounted) setSharing(false);
      });
      unlistenWarning = await listen<string>("screen-capture-warning", (event) => {
        if (mounted) setMessage(event.payload);
      });
    }

    void initialize();
    return () => {
      mounted = false;
      unlistenFrame?.();
      unlistenError?.();
      unlistenStopped?.();
      unlistenWarning?.();
      void invoke("stop_screen_share").catch(() => undefined);
    };
  }, []);

  async function refreshDisplays(initial = false) {
    try {
      const available = await invoke<MonitorInfo[]>("list_monitors");
      setMonitors(available);
      if (monitorId === null || !available.some((monitor) => monitor.id === monitorId)) {
        setMonitorId(available.find((monitor) => monitor.primary)?.id ?? available[0]?.id ?? null);
      }
      if (!initial) setMessage(`Found ${available.length} display(s).`);
    } catch (error) {
      setMessage(`Could not list displays: ${String(error)}`);
    }
  }

  async function refreshWindows(initial = false) {
    try {
      const available = await invoke<WindowInfo[]>("list_windows");
      setWindows(available);
      if (windowId === null || !available.some((window) => window.id === windowId)) {
        setWindowId(available[0]?.id ?? null);
      }
      if (!initial) setMessage(`Found ${available.length} capturable window(s).`);
    } catch (error) {
      setMessage(`Could not list windows: ${String(error)}`);
    }
  }

  async function testBackend() {
    setBusy(true);
    try {
      setMessage(await invoke<string>("ping"));
    } catch (error) {
      setMessage(`Backend command failed: ${String(error)}`);
    } finally {
      setBusy(false);
    }
  }

  async function takeScreenshot() {
    setCaptureBusy(true);
    try {
      const captured = targetType === "window"
        ? windowId === null ? null : await invoke<ScreenFrame>("capture_window_screenshot", { windowId })
        : monitorId === null ? null : await invoke<ScreenFrame>("capture_screenshot", { monitorId });
      if (captured) {
        setFrame(captured);
        setMessage(targetType === "window" ? "Captured the selected application window." : "Captured the selected display.");
      }
    } catch (error) {
      setMessage(`Screenshot failed: ${String(error)}`);
    } finally {
      setCaptureBusy(false);
    }
  }

  async function toggleSharing() {
    try {
      if (sharing) {
        await invoke("stop_screen_share");
        setSharing(false);
        setMessage("Capture stopped.");
      } else if (targetType === "window" && windowId !== null) {
        await invoke("start_window_share", { windowId });
        setSharing(true);
        setMessage("Live application-window preview is running (Windows Graphics Capture).");
      } else if (targetType === "display" && monitorId !== null) {
        await invoke("start_screen_share", { monitorId });
        setSharing(true);
        setMessage("Live display preview is running (approximately 4 FPS).");
      }
    } catch (error) {
      setMessage(`Capture failed: ${String(error)}`);
      setSharing(false);
    }
  }

  const hasTarget = targetType === "window" ? windowId !== null : monitorId !== null;

  return (
    <main className="app-shell">
      <section className="panel">
        <div className="eyebrow">RUST REWRITE · WINDOWS FIRST</div>
        <h1>Game2Text</h1>
        <p className="intro">Capture an individual application window or an entire display. Window capture keeps other desktop windows out of the preview.</p>

        <div className="status" role="status" aria-live="polite">
          <span className="status-dot" />
          {message}
        </div>

        <div className="capture-controls">
          <label htmlFor="capture-type">Capture source</label>
          <div className="control-row">
            <select
              id="capture-type"
              value={targetType}
              onChange={(event) => setTargetType(event.target.value as CaptureTargetType)}
              disabled={sharing}
            >
              <option value="window">Application window</option>
              <option value="display">Entire display</option>
            </select>
          </div>

          <label htmlFor="target-select">{targetType === "window" ? "Application window" : "Display"}</label>
          <div className="control-row">
            {targetType === "window" ? (
              <select
                id="target-select"
                value={windowId ?? ""}
                onChange={(event) => setWindowId(event.target.value ? Number(event.target.value) : null)}
                disabled={sharing || windows.length === 0}
              >
                {windows.map((window) => (
                  <option key={window.id} value={window.id}>
                    {window.appName ? `${window.appName} — ` : ""}{window.title} ({window.width}×{window.height})
                  </option>
                ))}
              </select>
            ) : (
              <select
                id="target-select"
                value={monitorId ?? ""}
                onChange={(event) => setMonitorId(event.target.value ? Number(event.target.value) : null)}
                disabled={sharing || monitors.length === 0}
              >
                {monitors.map((monitor) => (
                  <option key={monitor.id} value={monitor.id}>
                    {monitor.name}{monitor.primary ? " (Primary)" : ""} — {monitor.width}×{monitor.height}
                  </option>
                ))}
              </select>
            )}
            <button
              type="button"
              className="secondary"
              onClick={() => targetType === "window" ? void refreshWindows() : void refreshDisplays()}
              disabled={sharing}
            >
              Refresh
            </button>
          </div>

          <div className="control-row actions">
            <button type="button" onClick={toggleSharing} disabled={!hasTarget}>
              {sharing ? "Stop capture" : "Start capture"}
            </button>
            <button type="button" className="secondary" onClick={takeScreenshot} disabled={!hasTarget || captureBusy}>
              {captureBusy ? "Capturing…" : "Capture still"}
            </button>
          </div>
        </div>

        <div className="preview" aria-label="Screen capture preview">
          {frame ? (
            <img src={frame.dataUrl} alt="Captured application or display preview" />
          ) : (
            <div className="preview-placeholder">Capture preview will appear here</div>
          )}
        </div>
        {frame && <p className="frame-info">{frame.width} × {frame.height} pixels</p>}

        <div className="backend-test">
          <button type="button" className="secondary" onClick={testBackend} disabled={busy}>
            {busy ? "Testing…" : "Test Rust backend"}
          </button>
        </div>
        <p className="footnote">Capture stays on this machine. Frames are captured locally and sent from Rust to the React window as JPEG previews; no screen data is uploaded. Windows application-window sharing uses event-driven Windows Graphics Capture, while display sharing still uses the polling prototype. Individual browser tabs are not separate native windows and are not selectable yet.</p>
      </section>
    </main>
  );
}
