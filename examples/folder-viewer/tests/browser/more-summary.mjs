/* global DOMParser, Node */
export function moreSummary(page, html, feature, heading) {
  return page.evaluate(({ html, feature, heading }) => {
    const doc = new DOMParser().parseFromString(html, "text/html");
    const rows = [...doc.querySelectorAll("main tr[data-features]")]
      .filter(row => row.dataset.features.split(/\s+/u).includes(feature) &&
        row.cells[0]?.textContent.trim() === heading);
    if (rows.length !== 1) return null;
    const cells = rows[0].cells;
    const status = cells[3]?.firstElementChild;
    if (!status?.classList.contains("viewer-state")) return null;
    return {
      heading: cells[0].textContent.trim(),
      reference: cells[1].textContent.trim(),
      library: cells[2].textContent.trim(),
      label: status.textContent.trim(),
      status: status.classList.contains("part") ? "partial" : status.classList.contains("done") ? "done" : null,
      description: [...cells[3].childNodes].filter(node => node.nodeType === Node.TEXT_NODE)
        .map(node => node.textContent).join("").trim(),
    };
  }, { html, feature, heading });
}
