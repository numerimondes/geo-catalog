// Render Markdown admonitions as semantic callouts; normal quotations are untouched.
// Compatible with GitHub's [!NOTE], [!TIP], [!IMPORTANT], [!WARNING], [!CAUTION]
// as well as explicit INFO, SUCCESS and ERROR variants.
const types = {
  info: {
    tone: "info",
    title: "Information",
    icon: '<path d="M12 11v5M12 7h.01"/>',
  },
  success: {
    tone: "success",
    title: "Success",
    icon: '<path d="m8 12 3 3 5-6"/>',
  },
  warning: {
    tone: "warning",
    title: "Warning",
    icon: '<path d="M12 7v6m0 4h.01"/>',
  },
  error: {
    tone: "error",
    title: "Error",
    icon: '<path d="m9 9 6 6m0-6-6 6"/>',
  },
};
const aliases = {
  NOTE: "info",
  INFO: "info",
  INFORMATION: "info",
  TIP: "success",
  SUCCESS: "success",
  IMPORTANT: "warning",
  WARNING: "warning",
  CAUTION: "error",
  ERROR: "error",
};
export function formatCallouts(container) {
  for (const quote of container.querySelectorAll("blockquote")) {
    const marker = quote.firstElementChild;
    if (marker?.tagName !== "P") continue;
    const match = marker.textContent.match(/^\[!([A-Z]+)\](?:\s|$)/);
    const variant = match && types[aliases[match[1]]];
    if (!variant) continue;
    // Markdown usually places the marker and the first sentence in one paragraph.
    if (marker.textContent.trim() === match[0].trim()) marker.remove();
    else if (marker.firstChild?.nodeType === Node.TEXT_NODE)
      marker.firstChild.textContent = marker.firstChild.textContent.replace(
        /^\[![A-Z]+\]\s*/,
        "",
      );
    let title = variant.title;
    const candidate = quote.firstElementChild;
    if (
      candidate?.tagName === "P" &&
      candidate.children.length === 1 &&
      candidate.firstElementChild.tagName === "STRONG" &&
      candidate.textContent.trim() ===
        candidate.firstElementChild.textContent.trim()
    ) {
      title = candidate.textContent;
      candidate.remove();
    }
    const box = document.createElement("aside");
    box.className = "callout";
    box.dataset.tone = variant.tone;
    box.setAttribute("aria-label", title);
    const icon = document.createElement("span");
    icon.className = "callout-icon";
    icon.innerHTML =
      '<svg viewBox="0 0 24 24" aria-hidden="true"><circle cx="12" cy="12" r="9"/>' +
      variant.icon +
      "</svg>";
    const content = document.createElement("div");
    content.className = "callout-content";
    const heading = document.createElement("p");
    heading.className = "callout-title";
    heading.textContent = title;
    content.append(heading);
    while (quote.firstChild) content.append(quote.firstChild);
    box.append(icon, content);
    quote.replaceWith(box);
  }
}
