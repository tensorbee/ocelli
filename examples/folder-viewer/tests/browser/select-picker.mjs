import { viewerTool } from "./viewer-tool.mjs";

// Drive the visible Radix control while the page's native backing field
// continues to expose the value to the existing state assertions.
export async function choosePicker(page, source, choice) {
  const trigger = source.locator("..").locator('button[role="combobox"]');
  await viewerTool(trigger);
  await trigger.click();
  const list = page.getByRole("listbox");
  const option = typeof choice === "string"
    ? list.locator(`[role="option"][data-option-value=${JSON.stringify(choice)}]`)
    : "label" in choice
      ? list.getByRole("option", { name: choice.label, exact: true })
      : list.locator(`[role="option"][data-option-value=${JSON.stringify(choice.value)}]`);
  await option.click();
  await list.waitFor({ state: "hidden" });
}
