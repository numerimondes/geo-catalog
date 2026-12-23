// Reproduce the branded Open Graph image from the catalogue's actual city data.
// Usage: node scripts/build-open-graph.mjs [--data-dir PATH] [--out PATH]
import { readFile, writeFile, mkdtemp, rm, mkdir } from "node:fs/promises";
import { resolve, dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { tmpdir } from "node:os";
import { spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
const root = resolve(dirname(fileURLToPath(import.meta.url)), "..");
let data = resolve(root, "dist"),
  output = resolve(root, "docs/assets/img/open-graph.png"),
  tag = "";
for (let i = 2; i < process.argv.length; i++) {
  if (process.argv[i] === "--data-dir" && process.argv[i + 1])
    data = resolve(root, process.argv[++i]);
  else if (process.argv[i] === "--out" && process.argv[i + 1])
    output = resolve(root, process.argv[++i]);
  else if (process.argv[i] === "--tag" && process.argv[i + 1])
    tag = process.argv[++i];
  else throw Error("Unknown or incomplete argument: " + process.argv[i]);
}
/*
 * Prefer an existing local export to avoid downloading city data for every
 * rebuild. When the input is absent, resolve an actual published GitHub release.
 * A requested tag pins the source independently of the working branch.
 * The download is accepted only if it matches the published SHA-256 digest.
 */
async function loadCities() {
  if (tag && !/^v\d+\.\d+\.\d+$/.test(tag))
    throw Error("Expected a semantic release tag");
  try {
    if (
      !tag ||
      (await readFile(resolve(data, "VERSION"), "utf8")).trim() === tag
    ) {
      const bytes = await readFile(resolve(data, "cities.json"));
      console.log(
        "[OK] Using local city data: " + resolve(data, "cities.json"),
      );
      return JSON.parse(bytes);
    }
  } catch (error) {
    if (error.code !== "ENOENT") throw error;
  }
  const repository = "numerimondes/geo-catalog";
  if (!tag) {
    const release = await fetch(
      "https://api.github.com/repos/" + repository + "/releases/latest",
      {
        headers: { Accept: "application/vnd.github+json" },
        signal: AbortSignal.timeout(30000),
      },
    );
    if (!release.ok)
      throw Error("Cannot resolve published release: HTTP " + release.status);
    tag = (await release.json()).tag_name;
    if (!/^v\d+\.\d+\.\d+$/.test(tag)) throw Error("Invalid published tag");
  }
  const base =
    "https://github.com/" +
    repository +
    "/releases/download/" +
    encodeURIComponent(tag);
  async function download(filename) {
    const response = await fetch(base + "/" + filename, {
      signal: AbortSignal.timeout(120000),
    });
    if (!response.ok)
      throw Error(filename + " download failed: HTTP " + response.status);
    return Buffer.from(await response.arrayBuffer());
  }
  console.log("[1/2] Downloading city records and checksums for " + tag);
  const [bytes, checksums] = await Promise.all([
    download("cities.json"),
    download("SHA256SUMS"),
  ]);
  const expected = checksums
    .toString("utf8")
    .split("\n")
    .map((line) => line.match(/^([a-f0-9]{64})\s+\*?cities\.json$/))
    .find(Boolean)?.[1];
  if (
    !expected ||
    createHash("sha256").update(bytes).digest("hex") !== expected
  )
    throw Error("City data failed release checksum validation");
  console.log("[2/2] Verified published city data");
  return JSON.parse(bytes);
}

/*
 * Equirectangular projection: turn actual longitude and latitude into image
 * coordinates. Restrict the preview to populated settlements to reduce visual
 * density; larger cities receive slightly larger points. The source is not
 * changed, and the drawing does not claim to represent territorial boundaries.
 */
const cities = (await loadCities()).filter(
  (c) =>
    c.population >= 12000 &&
    Number.isFinite(c.latitude) &&
    Number.isFinite(c.longitude) &&
    c.latitude >= -80 &&
    c.latitude <= 83,
);
const W = 600,
  H = 332,
  x = (lon) => ((lon + 180) / 360) * W,
  y = (lat) => ((83 - lat) / 166) * H;
let svg =
  '<svg xmlns="http://www.w3.org/2000/svg" width="' +
  W +
  '" height="' +
  H +
  '" viewBox="0 0 ' +
  W +
  " " +
  H +
  '"><g stroke="#454743" stroke-width=".55" opacity=".42">';
for (let lon = -150; lon <= 150; lon += 30)
  svg += '<path d="M' + x(lon) + " 0V" + H + '"/>';
for (let lat = -60; lat <= 60; lat += 30)
  svg += '<path d="M0 ' + y(lat) + "H" + W + '"/>';
svg += '</g><g fill="#b6c4b7">';
for (const c of cities) {
  const r = c.population >= 1e6 ? 1.7 : c.population >= 1e5 ? 1.05 : 0.62;
  svg +=
    '<circle cx="' +
    x(c.longitude).toFixed(2) +
    '" cy="' +
    y(c.latitude).toFixed(2) +
    '" r="' +
    r +
    '" opacity="' +
    (r >= 1.05 ? 0.85 : 0.55) +
    '"/>';
}
svg += "</g></svg>";
/*
 * Compose the real logo, map, and locally supplied fonts into the Open Graph
 * canvas. Temporary intermediate images live outside the source tree.
 * Measure the heading before resizing the subtitle to the same visual width.
 */
const work = await mkdtemp(join(tmpdir(), "geo-og-"));
function run(args) {
  const result = spawnSync("magick", args, { stdio: "inherit" });
  if (result.error) throw result.error;
  if (result.status !== 0) throw Error("ImageMagick failed: " + result.status);
}
try {
  await writeFile(join(work, "map.svg"), svg);
  const map = join(work, "map.png"),
    logo = join(work, "logo.png");
  run(["-background", "none", join(work, "map.svg"), map]);
  run([
    resolve(root, "docs/assets/img/numerimondes-logo-darkmode.png"),
    "-resize",
    "240x50",
    logo,
  ]);
  await mkdir(dirname(output), { recursive: true });
  const title = join(work, "title.png"),
    subtitle = join(work, "subtitle.png");
  run([
    "-background",
    "none",
    "-fill",
    "#f2f2ed",
    "-font",
    resolve(root, "docs/assets/fonts/Geist-SemiBold.woff2"),
    "-pointsize",
    "79",
    "label:Geo Catalog",
    "-trim",
    "+repage",
    title,
  ]);
  const measured = spawnSync("magick", ["identify", "-format", "%w", title], {
    encoding: "utf8",
  });
  if (measured.status !== 0 || !/^\d+$/.test(measured.stdout.trim()))
    throw Error("Could not measure heading");
  const titleWidth = measured.stdout.trim();
  run([
    "-background",
    "none",
    "-fill",
    "#d8dbd3",
    "-font",
    resolve(root, "docs/assets/fonts/Timeless-Sans.woff2"),
    "-pointsize",
    "48",
    "label:Geographic and Linguistic Reference Data",
    "-trim",
    "+repage",
    "-resize",
    titleWidth + "x",
    subtitle,
  ]);
  run([
    "-size",
    "1200x630",
    "xc:#171716",
    map,
    "-geometry",
    "+562+140",
    "-composite",
    logo,
    "-geometry",
    "+60+58",
    "-composite",
    title,
    "-geometry",
    "+60+207",
    "-composite",
    subtitle,
    "-geometry",
    "+60+298",
    "-composite",
    "-stroke",
    "#484a45",
    "-strokewidth",
    "1",
    "-draw",
    "line 61,517 1139,517",
    "+stroke",
    "-fill",
    "#b5b8ae",
    "-font",
    resolve(root, "docs/assets/fonts/Geist-Variable.woff2"),
    "-pointsize",
    "19",
    "-annotate",
    "+62+562",
    "JSON  /  SQL  /  Versioned releases",
    "-gravity",
    "SouthEast",
    "-annotate",
    "+61+62",
    "numerimondes",
    "-gravity",
    "NorthWest",
    "-strip",
    "-define",
    "png:compression-level=9",
    output,
  ]);
  console.log(
    "[OK] " +
      cities.length +
      " cities projected into " +
      output +
      " (1200 × 630)",
  );
} finally {
  await rm(work, { recursive: true, force: true });
}
