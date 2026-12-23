// All navigation is resolved against one site root. Never append a route
// to the currently displayed documentation page, including fallback URLs.
function segments(pathname) {
  return pathname.split("/").filter(Boolean).filter((part) => part !== "index.html");
}

export function resolveSiteRoot(address, { repository, documents, entry, site }) {
  const url = new URL(address);
  url.search = "";
  url.hash = "";
  if (!site) return new URL("./", url);

  const [owner, project] = repository.split("/");
  const parts = segments(url.pathname);
  // GitHub Pages project hosting has a stable project prefix.
  if (url.hostname === owner + ".github.io")
    return new URL("/" + project + "/", url);

  // Local servers may expose the checked-out project or the generated folder.
  // The generated root is an unambiguous boundary even for file:// URLs.
  const marker = parts.findIndex(
    (part, i) =>
      part === ".github" && parts[i + 1] === "pages" && parts[i + 2] === "src",
  );
  if (marker >= 0) {
    url.pathname = "/" + parts.slice(0, marker + 3).join("/") + "/";
    return url;
  }

  // Use the first route component, not the last, to recover from a previously
  // duplicated path. Preserve any legitimate hosting prefix preceding it.
  const firstComponents = new Set(
    documents.flatMap((doc) => (doc.route ? [doc.route.split("/")[0]] : [])),
  );
  for (const old of ["catalogue", "dataset", "releases", "cli"])
    firstComponents.add(old);
  const firstRoute = parts.findIndex((part) => firstComponents.has(part));
  if (firstRoute >= 0) {
    const base = parts.slice(0, firstRoute);
    url.pathname = "/" + (base.length ? base.join("/") + "/" : "");
    return url;
  }

  // A normal root index has no page suffix. The file's own parent is its root.
  return new URL("./", url);
}

export function routeFromAddress(address, root, documents, fallback = "readme") {
  const url = new URL(address);
  if (!url.pathname.startsWith(root.pathname)) return fallback;
  const relative = segments(url.pathname.slice(root.pathname.length)).join("/");
  const exact = documents.find((doc) => doc.route === relative);
  if (exact) return exact.id;
  // Recover the intended terminal page if an obsolete URL has duplicate routes.
  const candidates = documents.filter(
    (doc) => doc.route && relative.endsWith("/" + doc.route),
  );
  candidates.sort((a, b) => b.route.length - a.route.length);
  return candidates[0]?.id || fallback;
}

export function pageAddress(root, route, fileMode = false) {
  const suffix = route ? route + "/" : "";
  return new URL(suffix + (fileMode ? "index.html" : ""), root).href;
}
