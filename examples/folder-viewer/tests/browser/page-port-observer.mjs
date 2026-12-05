/* global MessagePort */

// A page-local scheduler may post a bare null. A page must never post
// payloads or transfers on any port, or post on a port given to a worker.
export function installPagePortObserver() {
  const workerPorts = new WeakSet();
  const localWakeups = new WeakMap();
  let unexpectedPosts = 0;
  window.__ocelliPagePortPosts = () => unexpectedPosts;

  const workerPost = window.Worker.prototype.postMessage;
  window.Worker.prototype.postMessage = function (...args) {
    const transfer = Array.isArray(args[1]) ? args[1] : args[1]?.transfer ?? [];
    for (const item of transfer) {
      if (!(item instanceof MessagePort)) continue;
      workerPorts.add(item);
      unexpectedPosts += localWakeups.get(item) ?? 0;
      localWakeups.delete(item);
    }
    return Reflect.apply(workerPost, this, args);
  };

  const portPost = MessagePort.prototype.postMessage;
  MessagePort.prototype.postMessage = function (...args) {
    if (args.length === 1 && args[0] === null && !workerPorts.has(this)) {
      localWakeups.set(this, (localWakeups.get(this) ?? 0) + 1);
    } else {
      unexpectedPosts += 1;
    }
    return Reflect.apply(portPost, this, args);
  };
}
