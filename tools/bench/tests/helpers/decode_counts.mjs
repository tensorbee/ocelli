/** The decoder counts of a fresh producer that proved one whole group of
 * pictures, shared by the labelled runner and comparison controls. This is
 * test fixture data, never an acquisition result. */
export function counts30() {
  return {
    configured: 1,
    decode_calls: Array.from({ length: 30 }, (_, n) => ({ type: n === 0 ? "key" : "delta", at: n })),
    closed_outputs: 30,
    close_calls: 30,
  };
}
