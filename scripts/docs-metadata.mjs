// Generate crawlable metadata for each static route. The site is hosted as a
// GitHub Pages project site; no JavaScript is necessary for social previews.
const escapeHtml = (value) =>
  String(value).replace(
    /[&<>"']/g,
    (c) =>
      ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" })[
        c
      ],
  );
export function buildMetadata(entry, documents, repository) {
  const [owner, name] = repository.split("/");
  const siteBase = "https://" + owner + ".github.io/" + name + "/";
  const doc = documents.find((item) => item.id === entry.id);
  const title =
    entry.id === "readme"
      ? "Geo Catalog"
      : (doc?.label || "Artifacts") + " · Geo Catalog";
  const paragraph = doc?.markdown
    .split("\n\n")
    .map((p) => p.trim())
    .find(
      (p) =>
        p &&
        !p.startsWith("#") &&
        !p.startsWith("<") &&
        !p.startsWith(">") &&
        !p.startsWith(":::"),
    );
  const description =
    paragraph
      ?.replace(/\[([^\]]+)\]\([^)]+\)/g, "$1")
      .replace(/[\x60*_]/g, "")
      .replace(/\s+/g, " ")
      .slice(0, 160) ||
    "Geographic and linguistic reference data, distributed as versioned JSON and SQL.";
  const url = new URL(entry.route ? entry.route + "/" : "", siteBase).href;
  const image = new URL("open-graph.png", siteBase).href;
  const tags = [
    ["description", description],
    ["og:type", "website"],
    ["og:site_name", "Geo Catalog"],
    ["og:title", title],
    ["og:description", description],
    ["og:url", url],
    ["og:image", image],
    ["og:image:width", "1200"],
    ["og:image:height", "630"],
    ["og:image:alt", "Geo Catalog by Numerimondes"],
    ["twitter:card", "summary_large_image"],
    ["twitter:title", title],
    ["twitter:description", description],
    ["twitter:image", image],
  ];
  return (
    "<title>" +
    escapeHtml(title) +
    '</title>\n  <link rel="canonical" href="' +
    escapeHtml(url) +
    '">\n  ' +
    tags
      .map(
        ([key, value]) =>
          "<meta " +
          (key.startsWith("og:") ? "property" : "name") +
          '="' +
          key +
          '" content="' +
          escapeHtml(value) +
          '">',
      )
      .join("\n  ")
  );
}
