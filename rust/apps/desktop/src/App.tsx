import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

type MonitorInfo = {
  id: number;
  name: string;
  width: number;
  height: number;
  primary: boolean;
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
  const [monitorId, setMonitorId] = useState<number | null>(null);
  const [frame, setFrame] = useState<ScreenFrame | null>(null);
  const [sharing, setSharing] = useState(false);
  const [captureBusy, setCaptureBusy] = useState(false);

  useEffect(() => {
    let unlistenFrame: (() => void) | undefined;
    let unlistenError: (() => void) | undefined;
    let unlistenStopped: (() => void) | undefined;
    let mounted = true;

    async function initialize() {
      try {
        const available = await invoke<MonitorInfo[]>("list_monitors");
        if (mounted) {
          setMonitors(available);
          setMonitorId(available.find((monitor) => monitor.primary)?.id ?? available[0]?.id ?? null);
          setMessage(available.length ? `Found ${available.length} display(s).` : "No displays found.");
        }
      } catch (error) {
        if (mounted) setMessage(`Could not list displays: ${String(error)}`);
      }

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
    }

    void initialize();
    return () => {
      mounted = false;
      unlistenFrame?.();
      unlistenError?.();
      unlistenStopped?.();
      void invoke("stop_screen_share").catch(() => undefined);
    };
  }, []);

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

  async function refreshDisplays() {
    try {
      const available = await invoke<MonitorInfo[]>("list_monitors");
      setMonitors(available);
      if (monitorId === null || !available.some((monitor) => monitor.id === monitorId)) {
        setMonitorId(available.find((monitor) => monitor.primary)?.id ?? available[0]?.id ?? null);
      }
      setMessage(`Found ${available.length} display(s).`);
    } catch (error) {
      setMessage(`Could not list displays: ${String(error)}`);
    }
  }

  async function takeScreenshot() {
    if (monitorId === null) return;
    setCaptureBusy(true);
    try {
      setFrame(await invoke<ScreenFrame>("capture_screenshot", { monitorId }));
      setMessage("Captured a still frame from the selected display.");
    } catch (error) {
      setMessage(`Screenshot failed: ${String(error)}`);
    } finally {
      setCaptureBusy(false);
    }
  }

  async function toggleSharing() {
    if (monitorId === null) return;
    try {
      if (sharing) {
        await invoke("stop_screen_share");
        setSharing(false);
        setMessage("Screen sharing stopped.");
      } else {
        await invoke("start_screen_share", { monitorId });
        setSharing(true);
        setMessage("Live screen preview is running (approximately 4 FPS).");
      }
    } catch (error) {
      setMessage(`Screen sharing failed: ${String(error)}`);
      setSharing(false);
    }
  }

  return (
    <main className="app-shell">
      <section className="panel">
        <div className="eyebrow">RUST REWRITE · WINDOWS FIRST</div>
        <h1>Game2Text</h1>
        <p className="intro">Windows display capture prototype. Select a monitor, preview it live, or capture a still frame.</p>

        <div className="status" role="status" aria-live="polite">
          <span className="status-dot" />
          {message}
        </div>

        <div className="capture-controls">
          <label htmlFor="display-select">Display</label>
          <div className="control-row">
            <select
              id="display-select"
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
            <button type="button" className="secondary" onClick={refreshDisplays} disabled={sharing}>
              Refresh
            </button>
          </div>
          <div className="control-row actions">
            <button type="button" onClick={toggleSharing} disabled={monitorId === null}>
              {sharing ? "Stop screen share" : "Start screen share"}
            </button>
            <button type="button" className="secondary" onClick={takeScreenshot} disabled={monitorId === null || captureBusy}>
              {captureBusy ? "Capturing…" : "Capture still"}
            </button>
          </div>
        </div>

        <div className="preview" aria-label="Screen capture preview">
          {frame ? (
            <img src={frame.dataUrl} alt="Captured display preview" />
          ) : (
            <div className="preview-placeholder">Screen preview will appear here</div>
          )}
        </div>
        {frame && <p className="frame-info">{frame.width} × {frame.height} pixels</p>}

        <div className="backend-test">
          <button type="button" className="secondary" onClick={testBackend} disabled={busy}>
            {busy ? "Testing…" : "Test Rust backend"}
          </button>
        </div>
        <p className="footnote">Capture is local to this machine. The preview is sent from Rust to the React window as JPEG frames; no screen data is uploaded. This is a prototype, not a remote streaming service.</p>
      </section>
    </main>
  );
}
