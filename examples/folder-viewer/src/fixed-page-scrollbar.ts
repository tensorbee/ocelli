// The viewer page has a fixed-height layout with no body scrollbar.
// Keep Radix's wheel and touch handling and omit body scrollbar compensation.
export function RemoveScrollBar(): null {
  return null;
}
