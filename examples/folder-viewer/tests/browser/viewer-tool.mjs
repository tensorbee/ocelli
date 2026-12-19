// Use the same visible tab control a viewer operator uses before operating
// a tool. This never changes a contextual refusal or enables a hidden tool.
export async function viewerTool(locator) {
  const tabId = await locator.evaluate((element) => {
    const panel = element.closest('[role="tabpanel"]');
    return panel?.hidden ? panel.getAttribute("aria-labelledby") : null;
  });
  if (tabId !== null) await locator.page().locator('#' + tabId).click();
  return locator;
}

export async function viewerAction(locator, action, ...options) {
  await viewerTool(locator);
  return locator[action](...options);
}
