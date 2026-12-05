# @ocelli/wasm

Ocelli's WebAssembly modules for browser workers. Install the same version
of `@ocelli/wasm` and `@ocelli/core`.

```sh
npm install @ocelli/wasm @ocelli/core
```

Before the registry release, build and install local tarballs using the
[JavaScript package guide](https://github.com/tensorbee/ocelli/tree/main/packages/core).

Use the default initializer from `@ocelli/wasm` in a module worker.
It fetches the WebAssembly binary next to its generated JavaScript glue.
Serve the binary with `application/wasm`. The worker can call
`ocelli_version()` after initialization to read the module version.
The [browser example](https://github.com/tensorbee/ocelli/tree/main/packages/core#load-the-imaging-core)
shows both operations.

The package root loads the rendering module. The public
`@ocelli/wasm/decode` entry loads the separate decoding module for decode
workers. It exposes its own initializer and version function.

## Licence

MIT or Apache-2.0, at your option.
