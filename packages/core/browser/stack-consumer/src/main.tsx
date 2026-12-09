// F-304. An app outside the workspace that shows two stacks through the
// installed @ocelli/core and @ocelli/react, in the migration target's Split
// pattern: one decode pool for the page, one view per pane, one display
// shared by both panes. The page's query names each pane's file as the
// target names it, `v1` and `v2`, and a trailing `frame=N` is that file's
// 0-based frame. Every result is written to the pane's `data-` attributes
// for the runner, which never reads a pixel through the library.

import { StrictMode, useState } from "react";
import { createRoot } from "react-dom/client";
import { openStackDecodePool } from "@ocelli/core";
import type { ShowResult, StackDisplay, StackEntry, StackView } from "@ocelli/core";
import { OcelliStackView } from "@ocelli/react";

/** The page background, which a cleared canvas shows through. */
const BACKGROUND = "rgb(17, 34, 51)";
const WIDTH = 200;
const HEIGHT = 240;

/**
 * The target's `imageIdFor` split: the part before a trailing `frame=N` is
 * the file's URL, fetched as it stands, and N is the 0-based frame.
 */
function entryFor(url: string): StackEntry {
  const frame = /[?&]frame=(\d+)$/.exec(url);
  const file = frame ? url.slice(0, frame.index) : url;
  return { url: file, frame: frame ? Number(frame[1]) : 0 };
}

// The library is vendored same-origin under /vendor/, beside the app under
// /app/, and the host names both module URLs once, to the pool.
const vendor = new URL("/vendor/ocelli-wasm/", location.href);
const pool = openStackDecodePool(globalThis, {
  modules: {
    render: new URL("ocelli_wasm.js", vendor).href,
    decode: new URL("decode/ocelli_wasm.js", vendor).href,
  },
  decodeWorkers: 2,
});

const views = new Map<number, StackView>();
const setters = new Map<number, (url: string) => void>();

/** The runner's handle on the page. Test scaffolding, not an app pattern. */
const consumer = {
  setFile(pane: number, url: string): void {
    setters.get(pane)?.(url);
  },
  view(pane: number): StackView | undefined {
    return views.get(pane);
  },
};
declare global {
  interface Window {
    ocelliConsumer: typeof consumer;
  }
}
window.ocelliConsumer = consumer;

interface PaneProps {
  readonly pane: number;
  readonly initial: string;
  readonly display: StackDisplay;
}

function Pane({ pane, initial, display }: PaneProps) {
  const [url, setUrl] = useState(initial);
  const [result, setResult] = useState<{ count: number; shown: ShowResult | null }>({ count: 0, shown: null });
  setters.set(pane, setUrl);
  const shown = result.shown;
  return (
    <div
      data-pane={pane}
      data-count={result.count}
      data-status={shown?.status ?? ""}
      data-code={shown?.status === "refused" ? shown.code : ""}
      data-kind={shown?.status === "shown" ? shown.facts.kind : ""}
      style={{ display: "grid", width: WIDTH, height: HEIGHT }}
    >
      <OcelliStackView
        pool={pool}
        entries={[entryFor(url)]}
        index={0}
        display={display}
        onShown={(next) => setResult((previous) => ({ count: previous.count + 1, shown: next }))}
        viewRef={(view) => {
          if (view === null) views.delete(pane);
          else views.set(pane, view);
        }}
      />
    </div>
  );
}

function App() {
  const query = new URLSearchParams(location.search);
  // One display for both panes, held by the app as the target holds it.
  const [display] = useState<StackDisplay>({ window: null, invert: false, zoom: 1, pan: { x: 0, y: 0 } });
  return (
    <div style={{ display: "flex", gap: 8 }}>
      <Pane pane={1} initial={query.get("v1") ?? ""} display={display} />
      <Pane pane={2} initial={query.get("v2") ?? ""} display={display} />
    </div>
  );
}

document.body.style.margin = "0";
document.body.style.background = BACKGROUND;
const root = document.getElementById("root");
if (root === null) throw new Error("the page has no #root");
// StrictMode as the target's entry has it, so dev mounts, unmounts and
// remounts each view on the same host.
createRoot(root).render(
  <StrictMode>
    <App />
  </StrictMode>,
);
