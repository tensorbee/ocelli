# @ocelli/react

React bindings for Ocelli. `OcelliViewport` attaches a plain host element
to an Ocelli session and forwards viewport events to your app.

Install it in a React app with matching versions of `@ocelli/core` and
`@ocelli/wasm`:

```sh
npm install @ocelli/react @ocelli/core @ocelli/wasm
```

Before the registry release, build the core and WebAssembly tarballs from
the [JavaScript package guide](https://github.com/tensorbee/ocelli/tree/main/packages/core).
From the same checkout, run `npm run build --workspace @ocelli/react` and
`npm pack --workspace @ocelli/react`. Install all three tarballs together
in your app.

```jsx
import { viewportId } from "@ocelli/core";
import { OcelliViewport } from "@ocelli/react";

export function Viewer({ session }) {
  return <OcelliViewport id="stack-1" viewport={viewportId(1)} session={session} />;
}
```

Create and retain a live, compatible `OcelliSession` in your app before
passing it to `Viewer`. The binding calls the session methods synchronously,
so its methods and WebAssembly memory must be accessible to the React host.
Use `session={null}` while the app initializes. Give each viewport a unique
ID in its session. The app owns the canvas, rendering target and session
lifetime.

The [Core initialization example](https://github.com/tensorbee/ocelli/tree/main/packages/core#load-the-imaging-core)
demonstrates version and readiness reporting in a separate worker. That
worker terminates after reporting its result.

## Stack view

`OcelliStackView` draws a stack of Part 10 files by URL through
`@ocelli/core`'s `createStackView`. Pass the page's decode pool, the
entries, the index and the display you want:

```jsx
import { OcelliStackView } from "@ocelli/react";

export function Stack({ pool, entries, index, display }) {
  return <OcelliStackView pool={pool} entries={entries} index={index} display={display} />;
}
```

The component creates one view when it mounts and destroys it when it
unmounts. It calls the view only when `entries` or `display` change by
value, or `index` changes. Use `viewRef` to reach the view for `prefetch`
and `useFileVoiLut`, or call `useStackView(ref, { pool })` in your own
component.

Pass `overlay` to draw above the image. It receives the view's pixel map,
or `null` before the first frame and after `clear()`, and the layer it
renders into ignores the pointer unless a child sets `pointer-events:
auto`:

```jsx
import { imageToElement } from "@ocelli/core";

<OcelliStackView
  pool={pool}
  entries={entries}
  index={index}
  display={display}
  overlay={(map) => {
    if (map === null) return null;
    const from = imageToElement(map, 0, 0);
    const to = imageToElement(map, map.columns, map.rows);
    return (
      <svg style={{ position: "absolute", inset: 0, width: "100%", height: "100%" }}>
        <rect x={from.x} y={from.y} width={to.x - from.x} height={to.y - from.y} fill="none" stroke="yellow" />
      </svg>
    );
  }}
/>
```

`useStackPixelMap(view)` returns the same map as state in your own
component.

## Licence

MIT or Apache-2.0, at your option.
