import { marked } from "{{asset:assets/js/marked.mjs}}";
import DOMPurify from "{{asset:assets/js/dompurify.mjs}}";
import hljs from "{{asset:assets/js/highlight.mjs}}";
import { createSearch } from "{{asset:assets/js/search.mjs}}";
import { createDropdown } from "{{asset:assets/js/dropdown.mjs}}";
import { formatCallouts } from "{{asset:assets/js/callout.mjs}}";
import {
  expandCollapsibles,
  formatCollapsibles,
  scrollToSection,
} from "{{asset:assets/js/collapsible.mjs}}";
import { configureMath, renderMath } from "{{asset:assets/js/math.mjs}}";
import { expandTabs, formatTabs } from "{{asset:assets/js/tabs.mjs}}";
import { resolveSiteRoot, routeFromAddress, pageAddress } from "{{asset:assets/js/router.mjs}}";

configureMath(marked);

const payload = JSON.parse(
  document.querySelector("#documentation-data").textContent,
);
const { repository, version, documents } = payload;
const repo = `https://github.com/${repository}`;
const $ = (id) => document.getElementById(id);
const article = $("article"),
  headings = $("headings"),
  nav = $("documents"),
  mobile = $("mobile");
const docs = new Map(documents.map((doc) => [doc.id, doc]));
const byPath = new Map(documents.filter(doc=>!doc.virtual).map((doc) => [doc.path, doc]));
const groups = new Map();
let currentRoute,
  sequence = 0,
  controller,
  releases = [],
  tocObserver,
  cleanupVisualization = () => {};
const store = {
  get(key, fallback = null) {
    try {
      return JSON.parse(localStorage.getItem(`geo-catalog:${key}`)) ?? fallback;
    } catch {
      return fallback;
    }
  },
  set(key, value) {
    try {
      localStorage.setItem(`geo-catalog:${key}`, JSON.stringify(value));
    } catch {}
  },
};
const node = (tag, text, className) => {
  const el = document.createElement(tag);
  if (text !== undefined) el.textContent = text;
  if (className) el.className = className;
  return el;
};
const copyIcon =
  '<svg viewBox="0 0 24 24" aria-hidden="true"><rect x="8" y="8" width="12" height="12" rx="1"/><path d="M16 8V4H4v12h4"/></svg>';
if (version) $("build-version").textContent = ` | ${version}`;

// Resolve the root once from the actual hosting location, never from an SPA route.
const cleanURL = new URL(location.href);
cleanURL.search = "";
cleanURL.hash = "";
const rootURL = resolveSiteRoot(cleanURL.href, {repository, documents, entry:payload.entry, site:payload.site});
const fileMode = location.protocol === "file:";
const physicalRoutes = Boolean(payload.site);
function href(page) {
  if (!physicalRoutes) return cleanURL.href;
  const route = docs.get(page)?.route || "";
  return pageAddress(rootURL, route, fileMode);
}
function readRoute() {
  let page = payload.entry || "readme";
  if(physicalRoutes) page=routeFromAddress(location.href,rootURL,documents,page);
  const state=history.state;
  if(state&&docs.has(state.page)&&(!physicalRoutes||state.page===page))
    return {page:state.page,section:state.section||""};
  if(fileMode&&physicalRoutes){try{const key='geo-target:'+href(page);const section=sessionStorage.getItem(key)||'';sessionStorage.removeItem(key);return {page,section};}catch{}}
  return {page,section:""};
}
function writeRoute(route, replace = false) {
  try {
    history[replace ? "replaceState" : "pushState"](
      route,
      "",
      href(route.page),
    );
  } catch {
    /* File URL navigation remains in this document. */
  }
}
function navigate(page, section = "", replace = false) {
  if (physicalRoutes && ((fileMode && page!==currentRoute?.page) || ((page==="visualization"||page==="visualization-map")&&!payload.visualization))) {
    if(currentRoute)saveScroll(currentRoute);
    try{if(section)sessionStorage.setItem('geo-target:'+href(page),section);}catch{}
    location.assign(href(page));
    return;
  }
  const route = { page, section };
  if (currentRoute) saveScroll(currentRoute);
  writeRoute(route, replace);
  render(route, false);
}
function routeLink(page, section, label) {
  const a = node("a", label);
  a.href = href(page, section);
  a.dataset.page = page;
  if (section) a.dataset.section = section;
  return a;
}
function scrollKey(route) {
  return `geo-scroll:${route.page}:${route.section}`;
}
function savedScroll(route) {
  try {
    return Number(sessionStorage.getItem(scrollKey(route))) || 0;
  } catch {
    return 0;
  }
}
function saveScroll(route) {
  try {
    sessionStorage.setItem(scrollKey(route), String(window.scrollY));
  } catch {}
}
window.addEventListener("pagehide", () => {
  if (currentRoute) saveScroll(currentRoute);
});
window.addEventListener("popstate", () => render(readRoute(), true));
document.addEventListener("contextmenu", (event) => {
  if (event.target.closest?.("img")) event.preventDefault();
});
document.addEventListener("dragstart", (event) => {
  if (event.target.closest?.("img")) event.preventDefault();
});
document.addEventListener("click", (event) => {
  const a = event.target.closest?.("a[data-page]");
  if (
    !a ||
    event.button !== 0 ||
    event.ctrlKey ||
    event.metaKey ||
    event.shiftKey ||
    event.altKey
  )
    return;
  event.preventDefault();
  navigate(a.dataset.page, a.dataset.section || "");
});

// Store only the chosen appearance and public release metadata, never identity
// or authentication details. Theme selection is applied before the first paint.
const system = matchMedia("(prefers-color-scheme: dark)");
function applyTheme(appearance) {
  const theme =
    appearance === "system" ? (system.matches ? "dark" : "light") : appearance;
  const root = document.documentElement;
  root.dataset.appearance = appearance;
  root.dataset.theme = theme;
  const button = $("theme");
  button.title = `Appearance: ${appearance}`;
  button.setAttribute("aria-label", button.title);
  try {
    localStorage.setItem("geo-catalog:appearance", appearance);
  } catch {}
}
applyTheme(document.documentElement.dataset.appearance || "system");
$("theme").addEventListener("click", () => {
  const modes = ["system", "light", "dark"];
  applyTheme(
    modes[
      (modes.indexOf(document.documentElement.dataset.appearance) + 1) %
        modes.length
    ],
  );
});
system.addEventListener("change", () => {
  if (document.documentElement.dataset.appearance === "system")
    applyTheme("system");
});

function group(label, id = label) {
  const key = label || id;
  if (groups.has(key)) return groups.get(key);
  const container = node(
    label ? "details" : "section",
    undefined,
    label ? "nav-group" : "nav-group nav-standalone",
  );
  if (label) {
    container.append(node("summary", label));
    container.open = store.get(`group:${label}`, true);
    container.addEventListener("toggle", () =>
      store.set(`group:${label}`, container.open),
    );
  }
  const list = node("div", undefined, "links");
  container.append(list);
  nav.append(container);
  const result = { container, list };
  groups.set(key, result);
  return result;
}
const mobileOptions = [];
const mobilePicker = createDropdown(mobile, {
  label: "Documentation page",
  placeholder: "Select a page",
  onChange: navigate,
});
function addDoc(doc) {
  const label = doc.id === "visualization" ? "See the map" : doc.label;
  const a = routeLink(doc.id, "", label);
  group(doc.group, doc.id).list.append(a);
  mobileOptions.push({ value: doc.id, label, group: doc.group });
}
for (const doc of documents.filter(
  (doc) =>
    doc.id !== "awesome" &&
    doc.id !== "artifacts" &&
    doc.id !== "visualization" && !doc.virtual,
))
  addDoc(doc);
const artifacts = routeLink("artifacts", "", "Download");
group("", "artifacts").list.append(artifacts);
mobileOptions.push({ value: "artifacts", label: "Download", group: "" });
for (const doc of documents.filter((doc) => doc.id === "awesome")) addDoc(doc);
for (const doc of documents.filter((doc) => doc.id === "visualization"))
  addDoc(doc);
mobilePicker.setOptions(mobileOptions);
createSearch({
  documents:documents.filter(doc=>!doc.virtual),
  additionalItems: (payload.awesome || []).map((entry) => ({
    id: "awesome",
    section: slug(entry.name),
    page: "Products using Geo Catalog",
    title: entry.name,
    body: [entry.type, entry.description, entry.usage || ""].join(" "),
  })),
  lexer: (text) => marked.lexer(expandTabs(expandCollapsibles(text))),
  slug,
  navigate: (page, section) =>
    navigate(page, page === "artifacts" ? "guide:" + section : section),
});
document.querySelector(".brand").href = href("readme");

async function copy(text) {
  try {
    if (navigator.clipboard?.writeText) {
      await navigator.clipboard.writeText(text);
      return true;
    }
  } catch {}
  const field = node("textarea");
  field.value = text;
  field.setAttribute("readonly", "");
  field.style.cssText = "position:fixed;left:-9999px;top:0";
  document.body.append(field);
  field.select();
  let ok = false;
  try {
    ok = document.execCommand("copy");
  } catch {}
  field.remove();
  return ok;
}
function copyFeedback(button, text) {
  copy(text).then((ok) => {
    const label = button.querySelector("span");
    if (!label) return;
    const original = label.textContent;
    label.textContent = ok ? "Copied" : "Unable to copy";
    setTimeout(() => (label.textContent = original), 1200);
  });
}
const copyButtons = [...document.querySelectorAll("[data-copy-markdown]")];
for (const button of copyButtons)
  button.addEventListener("click", () => {
    const doc = docs.get(currentRoute?.page);
    if (doc) copyFeedback(button, doc.markdown);
  });
function slug(text) {
  return (
    text
      .toLowerCase()
      .normalize("NFKD")
      .replace(/[^\p{L}\p{N}\s-]/gu, "")
      .trim()
      .replace(/\s+/g, "-") || "section"
  );
}
function wrapTables() {
  for (const table of article.querySelectorAll("table")) {
    // Digests must wrap without changing the behaviour of ordinary inline code.
    for (const code of table.querySelectorAll("td code")) {
      if (/^[a-f0-9]{64}$/i.test(code.textContent.trim())) code.classList.add("table-digest");
    }
    const box = node("div", undefined, "table-scroll");
    table.before(box);
    box.append(table);
  }
}
function formatCode() {
  for (const pre of article.querySelectorAll("pre")) {
    const code = pre.querySelector("code");
    if (!code) continue;
    const text = code.textContent;
    const language =
      [...code.classList].find((c) => c.startsWith("language-"))?.slice(9) ||
      "";
    if (language && hljs.getLanguage(language))
      code.innerHTML = DOMPurify.sanitize(
        hljs.highlight(text, { language, ignoreIllegals: true }).value,
      );
    else if (!language) {
      const guess = hljs.highlightAuto(text, [
        "bash",
        "json",
        "sql",
        "rust",
        "javascript",
        "typescript",
        "xml",
        "yaml",
      ]);
      if (guess.relevance > 2) code.innerHTML = DOMPurify.sanitize(guess.value);
    }
    code.classList.add("hljs");
    const frame = node("div", undefined, "code-frame"),
      toolbar = node("div", undefined, "code-toolbar"),
      body = node("div", undefined, "code-body");
    toolbar.append(node("span", language || "Text"));
    const button = node("button", undefined, "code-copy");
    button.type = "button";
    button.innerHTML = copyIcon + "<span>Copy</span>";
    button.addEventListener("click", () => copyFeedback(button, text));
    toolbar.append(button);
    const lines = node(
      "span",
      text
        .replace(/\n$/, "")
        .split("\n")
        .map((_, i) => i + 1)
        .join("\n"),
      "line-numbers",
    );
    lines.setAttribute("aria-hidden", "true");
    pre.before(frame);
    frame.append(toolbar, body);
    body.append(lines, pre);
  }
}
function showAwesome() {
  const entries = Array.isArray(payload.awesome) ? payload.awesome : [];
  const list = node("div", undefined, "awesome-products");
  const cards = [];
  if (entries.length > 1) {
    const search = node("input", undefined, "project-search viz-input");
    search.type = "search";
    search.placeholder = "Search products";
    search.setAttribute("aria-label", "Search products using Geo Catalog");
    search.addEventListener("input", () => {
      const query = search.value.toLowerCase().trim();
      for (const card of cards)
        card.hidden = !card.dataset.search.includes(query);
    });
    article.append(search);
  }
  for (const entry of entries) {
    const url = new URL(entry.url);
    if (url.protocol !== "https:") continue;
    const card = node("details", undefined, "doc-collapsible awesome-product");
    card.setAttribute("name", "awesome-products");
    card.dataset.search = [
      entry.name,
      entry.type,
      entry.description,
      entry.usage || "",
    ]
      .join(" ")
      .toLowerCase();
    const summary = node("summary"),
      header = node("div", undefined, "collapsible-heading"),
      nameLine = node("div", undefined, "awesome-title-line");
    const title = node("h3", entry.name),
      type = node("span", entry.type, "awesome-type");
    nameLine.append(title, type);
    header.append(
      nameLine,
      node("p", entry.description, "collapsible-description"),
    );
    if (entry.logo && payload.images[entry.logo]) {
      const logo = node("img", undefined, "awesome-logo");
      logo.src = payload.images[entry.logo];
      logo.alt = "";
      logo.draggable = false;
      summary.append(logo);
    }
    const chevron = node("span", undefined, "collapsible-chevron");
    chevron.innerHTML =
      '<svg viewBox="0 0 24 24" aria-hidden="true"><path d="m6 9 6 6 6-6"/></svg>';
    summary.append(header, chevron);
    const body = node("div", undefined, "collapsible-body");
    if (entry.usage) body.append(node("p", entry.usage));
    const link = node("a", "Visit project ↗");
    link.href = url.href;
    body.append(link);
    card.append(summary, body);
    list.append(card);
    cards.push(card);
  }
  article.append(list);
}
function buildToc(page) {
  const seen = new Set();
  headings.replaceChildren();
  tocObserver?.disconnect();
  const anchors = new Map();
  for (const h of article.querySelectorAll("h2,h3,h4,h5,h6")) {
    const base = slug(h.textContent);
    let id = base,
      n = 2;
    while (seen.has(id)) id = `${base}-${n++}`;
    seen.add(id);
    h.id = id;
    const tabTitle = h.matches(".doc-tab-heading");
    if (h.closest("[data-omit-toc]")) continue;
    if (h.closest("[data-toc-titles-only]") && !tabTitle) continue;
    if (!tabTitle && !h.closest(".doc-tabs") && Number(h.tagName[1]) > 3) continue;
    const a =
      page === "artifacts"
        ? node("a", h.textContent)
        : routeLink(page, id, h.textContent);
    if (page === "artifacts") {
      // The release selector owns the route state; section navigation must not change its selected tag.
      a.href = href(page);
      a.addEventListener("click", (event) => {
        event.preventDefault();
        scrollToSection(h.id);
      });
    }
    if (Number(h.tagName[1]) > 2) a.className = "sub";
    if (Number(h.tagName[1]) > 3) a.style.paddingInlineStart = (14 + (Number(h.tagName[1])-2)*8) + "px";
    headings.append(a);
    anchors.set(h, a);
  }
  tocObserver = new IntersectionObserver(
    (entries) => {
      for (const e of entries)
        if (e.isIntersecting) {
          for (const a of anchors.values()) a.classList.remove("current");
          anchors.get(e.target)?.classList.add("current");
        }
    },
    { rootMargin: "-80px 0px -65% 0px" },
  );
  for (const h of anchors.keys()) tocObserver.observe(h);
}
function decorate(doc) {
  for (const frame of article.querySelectorAll(".founder-portrait")) {
    const image = frame.querySelector("img");
    if (!image) continue;
    // Keep the point beneath the pointer fixed while magnifying the photograph.
    function track(event) {
      const rect = frame.getBoundingClientRect();
      const x = Math.max(
        0,
        Math.min(100, ((event.clientX - rect.left) / rect.width) * 100),
      );
      const y = Math.max(
        0,
        Math.min(100, ((event.clientY - rect.top) / rect.height) * 100),
      );
      image.style.transformOrigin = x + "% " + y + "%";
    }
    frame.addEventListener("pointerenter", (event) => {
      if (event.pointerType !== "touch") track(event);
    });
    frame.addEventListener("pointermove", (event) => {
      if (event.pointerType !== "touch") track(event);
    });
    frame.tabIndex = 0;
    frame.setAttribute("role", "button");
    frame.setAttribute("aria-label", "Zoom portrait");
    frame.setAttribute("aria-pressed", "false");
    function toggleZoom() {
      const zoomed = frame.classList.toggle("is-zoomed");
      frame.setAttribute("aria-pressed", String(zoomed));
    }
    frame.addEventListener("click", (event) => {
      if (event.pointerType === "touch" || matchMedia("(hover:none)").matches) {
        track(event);
        toggleZoom();
      }
    });
    frame.addEventListener("keydown", (event) => {
      if (event.key === "Enter" || event.key === " ") {
        event.preventDefault();
        image.style.transformOrigin = "50% 50%";
        toggleZoom();
      }
    });
  }
  formatCollapsibles(article);
  formatTabs(article);
  formatCallouts(article);
  void renderMath(article).catch(error=>console.warn("Math rendering:",error.message));
  if (doc.id === "awesome") showAwesome();
  buildToc(doc.id);
  wrapTables();
  formatCode();
  for (const img of article.querySelectorAll("img[src]")) {
    img.draggable = false;
    const raw = img.getAttribute("src");
    if (/^[a-z]+:|^\/\//i.test(raw)) continue;
    const path = decodeURIComponent(
      new URL(raw, `https://repository.invalid/${doc.path}`).pathname.slice(1),
    );
    if (payload.images[path]) img.src = payload.images[path];
  }
  // Resolve relative references from the source file, not the HTML destination.
  for (const a of article.querySelectorAll("a[href]")) {
    const link = a.getAttribute("href");
    if (link.startsWith("#")) {
      a.href = href(doc.id, link.slice(1));
      a.dataset.page = doc.id;
      a.dataset.section = link.slice(1);
      continue;
    }
    if (/^[a-z]+:|^\/\//i.test(link)) continue;
    const target = new URL(link, `https://repository.invalid/${doc.path}`);
    const path = decodeURIComponent(target.pathname.slice(1));
    const linked = byPath.get(path);
    if (linked) {
      a.href = href(linked.id, target.hash.slice(1));
      a.dataset.page = linked.id;
      if (target.hash) a.dataset.section = target.hash.slice(1);
      continue;
    }
    a.href = `${repo}/blob/${version || "main"}/${path.split("/").map(encodeURIComponent).join("/")}${target.hash}`;
  }
}
function bytes(n) {
  if (!Number.isFinite(n)) return "—";
  const units = ["B", "KB", "MB", "GB"];
  let i = 0;
  while (n >= 1024 && i < units.length - 1) {
    n /= 1024;
    i++;
  }
  return `${i ? n.toFixed(n >= 10 ? 1 : 2) : n} ${units[i]}`;
}
function validReleaseURL(value) {
  try {
    const url = new URL(value);
    return url.protocol === "https:" &&
      url.hostname === "github.com" &&
      url.pathname.startsWith(`/${repository}/releases/`)
      ? url.href
      : null;
  } catch {
    return null;
  }
}
function assetList(output, selected) {
  output.replaceChildren();
  const release = releases.find((r) => r.tag_name === selected);
  if (!release) return;
  const assets = Array.isArray(release.assets) ? release.assets : [];
  const meta = node(
    "p",
    `Published ${release.published_at?.slice(0, 10) || "—"} · ${assets.length} assets`,
    "release-meta",
  );
  const url = validReleaseURL(release.html_url);
  if (url) {
    const a = node("a", "View release ↗");
    a.href = url;
    meta.append(" · ", a);
  }
  output.append(meta);
  if (!assets.length) {
    output.append(node("p", "No files for this release.", "message"));
    return;
  }
  const table = node("table"),
    head = node("thead"),
    row = node("tr");
  for (const name of ["Artifact", "Size", ""]) row.append(node("th", name));
  head.append(row);
  table.append(head);
  const tbody = node("tbody");
  for (const asset of assets) {
    const tr = node("tr"),
      name = node("td"),
      size = node("td", bytes(asset.size), "asset-size"),
      download = node("td", undefined, "asset-download");
    name.append(node("span", asset.name, "asset-name"));
    if (asset.digest) name.append(node("code", asset.digest, "asset-digest"));
    const url = validReleaseURL(asset.browser_download_url);
    if (url) {
      const a = node("a", "Download");
      a.href = url;
      download.append(a);
    }
    tr.append(name, size, download);
    tbody.append(tr);
  }
  table.append(tbody);
  const box = node("div", undefined, "table-scroll");
  box.append(table);
  output.append(box);
}
function artifactTabs(guide) {
  const tabs = node("div", undefined, "artifact-tabs");
  tabs.setAttribute("role", "tablist");
  tabs.setAttribute("aria-label", "Download");
  for (const [id, label, isGuide] of [
    ["release-assets", "Release assets", false],
    ["how-it-works", "How it works", true],
  ]) {
    const tab = node("button", label, "artifact-tab");
    tab.type = "button";
    tab.id = id + "-tab";
    tab.setAttribute("role", "tab");
    tab.setAttribute("aria-selected", String(guide === isGuide));
    tab.setAttribute("aria-controls", "artifact-panel");
    tab.addEventListener("click", () =>
      navigate(
        "artifacts",
        isGuide ? "guide:" : store.get("release-version", ""),
      ),
    );
    tabs.append(tab);
  }
  tabs.addEventListener("keydown", (event) => {
    if (event.key === "ArrowLeft" || event.key === "ArrowRight") {
      event.preventDefault();
      const next = [...tabs.children].find(
        (tab) => tab.getAttribute("aria-selected") === "false",
      );
      next?.click();
      document.getElementById(next?.id)?.focus();
    }
  });
  return tabs;
}
async function showArtifacts(request, requestedTag) {
  const doc = docs.get("artifacts"),
    guide = requestedTag?.startsWith("guide:") || false;
  const panel = node("div", undefined, "artifact-panel");
  panel.id = "artifact-panel";
  panel.setAttribute("role", "tabpanel");
  panel.setAttribute(
    "aria-labelledby",
    guide ? "how-it-works-tab" : "release-assets-tab",
  );
  article.replaceChildren(node("h1", "Download"), artifactTabs(guide), panel);
  if (guide) {
    panel.innerHTML = DOMPurify.sanitize(
      marked.parse(expandTabs(expandCollapsibles(doc.markdown))),
      { USE_PROFILES: { html: true } },
    );
    panel.querySelector("h1")?.remove();
    decorate(doc);
    return;
  }
  panel.append(
    node(
      "p",
      "Browse and download verified files from published Geo Catalog releases.",
    ),
  );
  const toolbar = node("div", undefined, "release-bar"),
    select = node("div", undefined, "release-picker");
  select.id = "release-picker";
  const refresh = node("button", "Refresh", "button");
  refresh.type = "button";
  const status = node("p", "Fetching live from GitHub…", "release-meta"),
    output = node("div");
  toolbar.append(select, refresh);
  panel.append(
    node("h2", "Available releases"),
    toolbar,
    status,
    node("h2", "Release assets"),
    output,
  );
  buildToc("artifacts");
  let choice = requestedTag || store.get("release-version", "");
  const picker = createDropdown(select, {
    label: "Release version",
    placeholder: "Loading releases…",
    onChange: (value) => {
      choice = value;
      store.set("release-version", choice);
      currentRoute = { page: "artifacts", section: choice };
      writeRoute(currentRoute, true);
      assetList(output, choice);
    },
  });
  picker.setDisabled(true);
  function apply(list) {
    releases = list;
    picker.setOptions(
      releases.map((r) => ({
        value: r.tag_name,
        label: r.tag_name + (r.prerelease ? " (prerelease)" : ""),
      })),
    );
    if (!releases.length) {
      picker.setDisabled(true);
      output.replaceChildren(node("p", "No published releases.", "message"));
      return;
    }
    picker.setDisabled(false);
    choice = releases.some((r) => r.tag_name === choice)
      ? choice
      : releases[0].tag_name;
    picker.setValue(choice);
    assetList(output, choice);
  }
  const cached = store.get("releases");
  if (cached && Array.isArray(cached.items)) {
    apply(cached.items);
    status.textContent = `Cached release list · ${new Date(cached.checkedAt).toLocaleString()} · refreshing…`;
  }
  refresh.addEventListener("click", () =>
    render({ page: "artifacts", section: choice }, false, true),
  );
  try {
    controller = new AbortController();
    const result = [];
    for (let page = 1; ; page++) {
      const response = await fetch(
        `https://api.github.com/repos/${repository}/releases?per_page=100&page=${page}`,
        {
          credentials: "omit",
          cache: "no-store",
          signal: controller.signal,
          headers: { Accept: "application/vnd.github+json" },
        },
      );
      if (!response.ok) throw Error(`GitHub HTTP ${response.status}`);
      const batch = await response.json();
      if (!Array.isArray(batch)) throw Error("Invalid response");
      result.push(
        ...batch.filter((r) => !r.draft && typeof r.tag_name === "string"),
      );
      if (batch.length < 100) break;
    }
    if (request !== sequence) return;
    store.set("releases", { items: result, checkedAt: Date.now() });
    apply(result);
    status.textContent = "Live release data · refreshed just now";
  } catch (error) {
    if (request !== sequence || error.name === "AbortError") return;
    status.textContent = cached
      ? "GitHub unavailable · cached results shown."
      : `GitHub unavailable (${error.message}).`;
    if (!cached) {
      const a = node("a", "Open GitHub releases ↗");
      a.href = `${repo}/releases`;
      output.append(a);
    }
  }
}
async function render(route, restore = false, refresh = false) {
  const { page, section } = route,
    request = ++sequence;
  const previous = currentRoute;
  currentRoute = route;
  document.documentElement.classList.toggle("map-page",page==="visualization-map");
  for(const item of document.querySelectorAll(".map-brand"))item.hidden=page!=="visualization-map";
  controller?.abort();
  const doc = docs.get(page);
  for (const a of nav.querySelectorAll("a")) {
    if (a.dataset.page === page) {
      a.setAttribute("aria-current", "page");
      const details = a.closest("details");
      if (details) details.open = true;
    } else a.removeAttribute("aria-current");
  }
  mobilePicker.setValue(page);
  mobilePicker.close();
  $("current").textContent = doc?.label || "Download";
  document.title = `${$("current").textContent} · Geo Catalog`;
  for (const button of copyButtons)
    button.hidden =
      !doc || (page === "artifacts" && !section?.startsWith("guide:"));
  if (page === previous?.page && doc && page !== "artifacts" && !refresh) {
    if (section) scrollToSection(section);
    else if (!restore) window.scrollTo(0, 0);
    return;
  }
  cleanupVisualization();
  cleanupVisualization = () => {};
  headings.replaceChildren();
  article.setAttribute("aria-busy", "true");
  if (page === "artifacts") void showArtifacts(request, section);
  else {
    article.innerHTML = DOMPurify.sanitize(
      marked.parse(expandTabs(expandCollapsibles(doc.markdown))),
      { USE_PROFILES: { html: true } },
    );
    decorate(doc);
    if (page === "visualization" || page === "visualization-map") {
      const mapRoot = document.getElementById("geo-visualization");
      if (mapRoot) {
        const pending = node("div", undefined, "viz-loading");
        pending.setAttribute("role", "status");
        pending.append(node("p", "Loading interactive map…"));
        mapRoot.append(pending);
        // Let the document paint before downloading or initializing the map.
        requestAnimationFrame(() => setTimeout(async () => {
          if (request !== sequence || !mapRoot.isConnected) return;
          try {
            const {mountVisualization} = await import(new URL(payload.visualizationModule, rootURL).href);
            if (request !== sequence || !mapRoot.isConnected) return;
            pending.remove();
            cleanupVisualization = mountVisualization(
              mapRoot, payload.visualization, rootURL, createDropdown,
              () => buildToc(page),
              {
                expanded: page === "visualization-map",
                openUrl: physicalRoutes ? href("visualization-map") : "",
                exitUrl: physicalRoutes ? href("visualization") : "",
                fallbackURL: new URL(payload.visualizationFallback.url, rootURL).href,
                fallbackDigest: payload.visualizationFallback.digest,
              },
            );
          } catch (error) {
            if (request === sequence) pending.textContent = "Interactive map unavailable: " + error.message;
          }
        }, 0));
      }
    }
  }
  article.setAttribute("aria-busy", "false");
  if (document.documentElement.classList.contains("booting")) {
    try {
      await document.fonts.ready;
    } catch {}
    await new Promise(requestAnimationFrame);
  }
  if (request !== sequence) return;
  if (section && page !== "artifacts") scrollToSection(section);
  else if (
    page === "artifacts" &&
    section?.startsWith("guide:") &&
    section.length > 6
  )
    scrollToSection(section.slice(6));
  else window.scrollTo(0, restore ? savedScroll(route) : 0);
  document.documentElement.classList.remove("booting");
}
const initial = readRoute();
writeRoute(initial, true);
render(initial, true);
function updateMetrics() {
  const t = performance.getEntriesByType("navigation")[0];
  if (!t) return;
  $("metrics").textContent =
    `TTFB: ${Math.round(t.responseStart)} ms | DOM: ${Math.round(t.domContentLoadedEventEnd)} ms | Load: ${Math.round(t.loadEventEnd)} ms`;
}
if (document.readyState === "complete") updateMetrics();
else
  window.addEventListener("load", () => setTimeout(updateMetrics, 0), {
    once: true,
  });
