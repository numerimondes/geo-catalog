// Markdown container syntax: ::: collapsible Title {open} (optional).
// The first paragraph is the description; the rest is the collapsible body.
// Fenced code is never interpreted as a container.
export function expandCollapsibles(markdown) {
  const result = [],
    stack = [];
  let codeFence = null, headingDepth = 2;
  for (const line of markdown.split("\n")) {
    const fence = line.match(/^ {0,3}([\x60~]{3,})/);
    if (fence) {
      const marker = fence[1];
      if (!codeFence) codeFence = marker;
      else if (
        marker[0] === codeFence[0] &&
        marker.length >= codeFence.length &&
        line.trim() === marker
      )
        codeFence = null;
      result.push(line);
      continue;
    }
    if (!codeFence) {
      const heading = line.match(/^ {0,3}(#{1,5})\s+/);
      if (heading && !stack.length) headingDepth = heading[1].length;
      const start = line.match(
        /^(:{3,})\s+(?:collapsible|details)\s+(.+?)\s*$/,
      );
      if (start) {
        const attrs = start[2].match(/\s+\{([^{}]*)\}$/),
          title = attrs ? start[2].slice(0, attrs.index) : start[2];
        const flags = attrs ? attrs[1].split(/\s+/) : [];
        const open = flags.includes("open"),
          icon =
            flags.find((flag) => /^icon=[a-z-]+$/.test(flag))?.slice(5) || "";
        stack.push(start[1].length);
        result.push(
          "",
          "#".repeat(Math.min(6, Math.max(3, headingDepth + 1))) + " " + title,
          "",
          "[!COLLAPSIBLE" +
            (open ? "-OPEN" : "") +
            (icon ? ":" + icon : "") +
            "]",
          "",
        );
        continue;
      }
      const end = line.match(/^(:{3,})\s*$/);
      if (end && stack.length && end[1].length >= stack.at(-1)) {
        stack.pop();
        result.push("", "[!ENDCOLLAPSIBLE]", "");
        continue;
      }
    }
    result.push(line);
  }
  if (stack.length) throw new Error("Unclosed Markdown collapsible");
  return result.join("\n");
}
const icons = {
  globe:
    '<circle cx="12" cy="12" r="9"/><path d="M3 12h18M12 3c5 5 5 13 0 18M12 3c-5 5-5 13 0 18"/>',
  map: '<path d="m3 6 6-3 6 3 6-3v15l-6 3-6-3-6 3zM9 3v15M15 6v15"/>',
  language:
    '<path d="M3 5h11M8 3v2M6 8c1 4 4 7 8 9M12 5C11 11 8 15 3 17M13 21l4-9h1l4 9M15 18h5"/>',
  currency:
    '<circle cx="12" cy="12" r="9"/><path d="M16 8H10a2 2 0 0 0 0 4h4a2 2 0 0 1 0 4H8M12 6v2m0 8v2"/>',
  network:
    '<circle cx="12" cy="5" r="3"/><circle cx="5" cy="18" r="3"/><circle cx="19" cy="18" r="3"/><path d="m10 8-4 7m8-7 4 7M8 18h8"/>',
  database:
    '<ellipse cx="12" cy="5" rx="8" ry="3"/><path d="M4 5v7c0 4 16 4 16 0V5M4 12v6c0 4 16 4 16 0v-6"/>',
  calendar:
    '<rect x="3" y="5" width="18" height="16" rx="2"/><path d="M7 3v4m10-4v4M3 10h18"/>',
};
export function formatCollapsibles(container) {
  for (const heading of [...container.querySelectorAll("h3,h4,h5,h6")].reverse()) {
    const marker = heading.nextElementSibling;
    if (
      marker?.tagName !== "P" ||
      !/^\[!COLLAPSIBLE(?:-OPEN)?(?::[a-z-]+)?\]$/.test(marker.textContent)
    )
      continue;
    const details = document.createElement("details");
    details.className = "doc-collapsible";
    details.setAttribute("name", "documentation-collapsibles");
    details.open = marker.textContent.includes("-OPEN");
    details.addEventListener("toggle", () => {
      if (details.open) {
        for (const other of container.querySelectorAll(
          "details.doc-collapsible[open]",
        ))
          if (
            other !== details &&
            !other.contains(details) &&
            !details.contains(other)
          )
            other.open = false;
      }
    });
    const summary = document.createElement("summary"),
      title = document.createElement("div"),
      body = document.createElement("div");
    title.className = "collapsible-heading";
    body.className = "collapsible-body";
    const description = marker.nextElementSibling;
    let end = description;
    while (
      end &&
      !(end.tagName === "P" && end.textContent === "[!ENDCOLLAPSIBLE]")
    )
      end = end.nextElementSibling;
    if (!end) continue;
    heading.before(details);
    details.append(summary, body);
    const iconName = marker.textContent.match(/:([a-z-]+)\]$/)?.[1];
    if (iconName && icons[iconName]) {
      const icon = document.createElement("span");
      icon.className = "collapsible-icon";
      icon.innerHTML =
        '<svg viewBox="0 0 24 24" aria-hidden="true">' +
        icons[iconName] +
        "</svg>";
      summary.append(icon);
    }
    summary.append(title);
    title.append(heading);
    marker.remove();
    if (description && description !== end && description.tagName === "P") {
      description.classList.add("collapsible-description");
      title.append(description);
    }
    const chevron = document.createElement("span");
    chevron.className = "collapsible-chevron";
    chevron.innerHTML =
      '<svg viewBox="0 0 24 24" aria-hidden="true"><path d="m6 9 6 6 6-6"/></svg>';
    summary.append(chevron);
    while (details.nextElementSibling && details.nextElementSibling !== end)
      body.append(details.nextElementSibling);
    end.remove();
  }
}
export function scrollToSection(id) {
  const target = document.getElementById(id);
  if (!target) return;
  // Search and section links must reveal their tab before opening an accordion.
  target.closest("[data-doc-tab-panel]")?.dispatchEvent(new Event("reveal-tab"));
  for (
    let parent = target.parentElement;
    parent;
    parent = parent.parentElement
  ) {
    if (parent.matches("details.doc-collapsible")) parent.open = true;
  }
  const destination = target.matches(".doc-tab-heading")
    ? target.closest(".doc-tabs") || target
    : target;
  destination.scrollIntoView({ block: "start" });
}
