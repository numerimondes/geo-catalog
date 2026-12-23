// Markdown tabs use a four-colon container. Its first heading level defines
// the tabs; subsequent deeper headings and collapsibles form their content.
// Optional {no-toc} hides all headings from the table of contents.
// {titles-only} retains only tab titles; search indexes both modes fully.
export function expandTabs(markdown) {
  let fence = null;
  let active = false;
  return markdown.split("\n").map((line) => {
    const code = line.match(/^ {0,3}([`~]{3,})/);
    if (code) {
      const marker = code[1];
      if (!fence) fence = marker;
      else if (marker[0] === fence[0] && marker.length >= fence.length && line.trim() === marker)
        fence = null;
      return line;
    }
    if (fence) return line;
    const start = line.match(/^:::: tabs(?:\s+\{(no-toc|titles-only)\})?\s*$/);
    if (start) {
      active = true;
      return "\n[!TABS" + (start[1] ? ":" + start[1].toUpperCase() : "") + "]\n";
    }
    if (active && /^::::\s*$/.test(line)) {
      active = false;
      return "\n[!ENDTABS]\n";
    }
    return line;
  }).join("\n");
}

export function formatTabs(container) {
  const markers = [...container.querySelectorAll("p")].filter((p) =>
    /^\[!TABS(?::NO-TOC|:TITLES-ONLY)?\]$/.test(p.textContent),
  );
  for (const [groupIndex, marker] of markers.entries()) {
    let end = marker.nextElementSibling;
    const content = [];
    while (end && !(end.tagName === "P" && end.textContent === "[!ENDTABS]")) {
      content.push(end);
      end = end.nextElementSibling;
    }
    if (!end || !/^H[2-6]$/.test(content[0]?.tagName)) continue;
    const headingTag = content[0].tagName;
    const wrapper = document.createElement("div");
    wrapper.className = "doc-tabs";
    if (marker.textContent.includes("NO-TOC")) wrapper.dataset.omitToc = "";
    if (marker.textContent.includes("TITLES-ONLY")) wrapper.dataset.tocTitlesOnly = "";
    const list = document.createElement("div");
    list.className = "artifact-tabs doc-tab-list";
    list.setAttribute("role", "tablist");
    list.setAttribute("aria-label", "Categories");
    wrapper.append(list);
    const tabs = [], panels = [];
    for (const element of content) {
      if (element.tagName === headingTag) {
        const key = "doc-tab-" + groupIndex + "-" + tabs.length;
        const tab = document.createElement("button");
        tab.type = "button";
        tab.id = key;
        tab.className = "artifact-tab";
        tab.textContent = element.textContent;
        tab.setAttribute("role", "tab");
        tab.setAttribute("aria-controls", key + "-panel");
        const panel = document.createElement("div");
        panel.id = key + "-panel";
        panel.dataset.docTabPanel = "";
        panel.setAttribute("role", "tabpanel");
        panel.setAttribute("aria-labelledby", key);
        // Preserve the actual heading and its search/section identifier.
        element.classList.add("doc-tab-heading");
        const index = tabs.length;
        tab.addEventListener("click", () => activate(index));
        panel.addEventListener("reveal-tab", () => activate(index));
        tabs.push(tab);
        panels.push(panel);
        list.append(tab);
        wrapper.append(panel);
      }
      panels.at(-1).append(element);
    }
    function activate(index, focus = false) {
      tabs.forEach((tab, i) => {
        tab.setAttribute("aria-selected", String(i === index));
        tab.tabIndex = i === index ? 0 : -1;
        panels[i].hidden = i !== index;
      });
      const tab = tabs[index];
      if (focus) tab.focus();
      // Scroll horizontally within the tab strip, never the document.
      const strip = list.getBoundingClientRect(), bounds = tab.getBoundingClientRect();
      if (bounds.left < strip.left || bounds.right > strip.right)
        list.scrollLeft += bounds.left < strip.left ? bounds.left - strip.left : bounds.right - strip.right;
    }
    list.addEventListener("keydown", (event) => {
      const index = tabs.indexOf(event.target);
      if (index < 0) return;
      let next;
      if (event.key === "Home") next = 0;
      else if (event.key === "End") next = tabs.length - 1;
      else if (event.key === "ArrowRight") next = (index + 1) % tabs.length;
      else if (event.key === "ArrowLeft") next = (index + tabs.length - 1) % tabs.length;
      else return;
      event.preventDefault();
      activate(next, true);
    });
    marker.replaceWith(wrapper);
    end.remove();
    activate(0);
  }
}
