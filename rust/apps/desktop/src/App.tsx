import { useState } from "react";
import { invoke } from "@tauri-apps/api/core";

export default function App() {
  const [message, setMessage] = useState("The Rust backend is ready to be tested.");
  const [busy, setBusy] = useState(false);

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

  return (
    <main className="app-shell">
      <section className="panel">
        <div className="eyebrow">RUST REWRITE · WINDOWS FIRST</div>
        <h1>Game2Text</h1>
        <p className="intro">The new desktop foundation is running. Existing Game2Text features will be migrated here incrementally.</p>
        <div className="status" role="status" aria-live="polite">
          <span className="status-dot" />
          {message}
        </div>
        <button type="button" onClick={testBackend} disabled={busy}>
          {busy ? "Testing…" : "Test Rust backend"}
        </button>
        <p className="footnote">Foundation milestone only — OCR, capture, Textractor and the original interface are not wired up yet.</p>
      </section>
    </main>
  );
}
