// Pack the exact published datasets for the optional offline visualization.
// Dataset inventory comes from the release manifest, not a hard-coded list.
import { readFile } from "node:fs/promises";
import { resolve } from "node:path";
import { createHash } from "node:crypto";
import { gzipSync } from "node:zlib";
const sha = (bytes) => createHash("sha256").update(bytes).digest("hex");
export async function buildVisualization(directory, expectedTag = "") {
  let rawManifest;
  try {
    rawManifest = await readFile(resolve(directory, "manifest.json"));
  } catch (error) {
    if (!expectedTag && error.code === "ENOENT") return null;
    throw error;
  }
  const manifest = JSON.parse(rawManifest),
    version = (await readFile(resolve(directory, "VERSION"), "utf8")).trim();
  if (expectedTag && version !== expectedTag)
    throw Error(
      "Visualization data version " +
        version +
        " differs from documentation " +
        expectedTag,
    );
  let checksums = null;
  try {
    checksums = new Map(
      (await readFile(resolve(directory, "SHA256SUMS"), "utf8"))
        .trim()
        .split("\n")
        .map((line) => {
          const match = line.match(/^([a-f0-9]{64})\s+\*?(.+)$/);
          if (!match) throw Error("Invalid SHA256SUMS entry");
          return [match[2], match[1]];
        }),
    );
  } catch (error) {
    if (expectedTag || error.code !== "ENOENT") throw error;
  }
  if (checksums && checksums.get("manifest.json") !== sha(rawManifest))
    throw Error("Visualization manifest checksum is invalid");
  const datasets = {};
  for (const entry of manifest.datasets) {
    const name = entry.key,
      file = entry.file.path;
    if (!/^[a-z_][a-z0-9_]*$/.test(name) || file !== name + ".json")
      throw Error("Unexpected dataset path: " + file);
    const bytes = await readFile(resolve(directory, file));
    if (
      sha(bytes) !== entry.file.sha256 ||
      (checksums && sha(bytes) !== checksums.get(file))
    )
      throw Error("Visualization data checksum failed: " + file);
    const rows = JSON.parse(bytes);
    if (!Array.isArray(rows) || rows.length !== entry.rows)
      throw Error("Dataset row count mismatch: " + name);
    datasets[name] = rows;
  }
  for (const name of ["census-countries", "providers"]) {
    try {
      const bytes = await readFile(resolve(directory, name + ".json"));
      if (checksums && sha(bytes) !== checksums.get(name + ".json"))
        throw Error("Checksum failed: " + name);
      datasets[name] = JSON.parse(bytes);
    } catch (error) {
      if (expectedTag || error.code !== "ENOENT") throw error;
    }
  }
  const count = Object.keys(datasets).length;
  const compressed = gzipSync(Buffer.from(JSON.stringify(datasets)), {
    level: 9,
  });
  return {
    version,
    verified: Boolean(checksums),
    count,
    digest: sha(compressed),
    bytes: compressed.length,
    encoded: compressed.toString("base64"),
  };
}
