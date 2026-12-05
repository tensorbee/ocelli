// The production cold seek to the last picture of a 30-picture closed group
// feeds the next key frame to drain reordered output. Decode order can differ
// from presentation order within the group.
export function coldSeekCounts() {
  const reordered = [0, 3, 1, 2, ...Array.from({ length: 27 }, (_, index) => index + 4)];
  return {
    configured: 2,
    decode_calls: reordered.map((timestamp, at) => ({
      type: timestamp === 0 || timestamp === 30 ? "key" : "delta",
      at,
      timestamp: timestamp * 1_000_000,
    })),
    closed_outputs: 30,
    close_calls: 30,
    output_timestamps: Array.from({ length: 30 }, (_, index) => index * 1_000_000),
  };
}
