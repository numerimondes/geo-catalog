import {heatField,heatPixels} from "{{asset:assets/js/map-heatmap.mjs}}";
import {loadCartographyFallback,buildTerritoryIndex} from "{{asset:assets/js/map-boundaries.mjs}}";
import {buildSpatialIndex} from "{{asset:assets/js/map-index.mjs}}";
// Interactive geographic and dataset explorer. A deliberate preparation step
// fetches the release bundle only once; IndexedDB keeps it by version and digest.
const MAX_MAP_ZOOM = 16384;
const el = (tag, text, cls) => {
  const n = document.createElement(tag);
  if (text !== undefined) n.textContent = text;
  if (cls) n.className = cls;
  return n;
};
const label = (row, fallback = "") =>
  typeof row?.label === "object"
    ? row.label.en || row.label.und || Object.values(row.label)[0] || fallback
    : row?.label || fallback;
const number = (n) => new Intl.NumberFormat("en").format(n || 0);
const readable = (value) =>
  value == null
    ? "—"
    : typeof value === "object"
      ? JSON.stringify(value)
      : String(value);

function openDatabase() {
  return new Promise((resolve, reject) => {
    const request = indexedDB.open("geo-catalog-visualization", 1);
    request.onupgradeneeded = () => request.result.createObjectStore("bundles");
    request.onsuccess = () => resolve(request.result);
    request.onerror = () => reject(request.error);
  });
}
const CACHE_TTL = 24 * 60 * 60 * 1000;
function decodeBase64(value) {
  const binary = atob(value),
    bytes = new Uint8Array(binary.length);
  for (let i = 0; i < binary.length; i++) bytes[i] = binary.charCodeAt(i);
  return bytes;
}
async function getCache(key) {
  try {
    const db = await openDatabase();
    return await new Promise((resolve, reject) => {
      const tx = db.transaction("bundles", "readwrite"),
        store = tx.objectStore("bundles");
      let current = null;
      const cursor = store.openCursor();
      cursor.onsuccess = () => {
        const row = cursor.result;
        if (!row) return;
        if (row.key !== key || !(row.value.expiresAt > Date.now()))
          row.delete();
        else current = row.value;
        row.continue();
      };
      tx.oncomplete = () => {
        db.close();
        resolve(current);
      };
      tx.onerror = () => {
        db.close();
        reject(tx.error);
      };
    });
  } catch {
    return null;
  }
}
async function putCache(key, bundle) {
  try {
    const db = await openDatabase();
    await new Promise((resolve, reject) => {
      const tx = db.transaction("bundles", "readwrite"),
        store = tx.objectStore("bundles");
      // Keep a single version as compressed binary, not a duplicated JSON or base64 string.
      store.clear();
      store.put(
        {
          version: bundle.version,
          digest: bundle.digest,
          compressed: decodeBase64(bundle.encoded),
          expiresAt: Date.now() + CACHE_TTL,
        },
        key,
      );
      tx.oncomplete = () => {
        db.close();
        resolve();
      };
      tx.onerror = () => {
        db.close();
        reject(tx.error);
      };
    });
    return true;
  } catch {
    return false;
  }
}
async function unpack(bundle, descriptor, progress) {
  if (
    bundle.digest !== descriptor.digest ||
    bundle.version !== descriptor.version
  )
    throw Error("Bundle version or digest does not match this documentation.");
  const bytes =
    bundle.compressed instanceof Uint8Array
      ? bundle.compressed
      : decodeBase64(bundle.encoded);
  const actual = [
    ...new Uint8Array(await crypto.subtle.digest("SHA-256", bytes)),
  ]
    .map((x) => x.toString(16).padStart(2, "0"))
    .join("");
  if (actual !== descriptor.digest)
    throw Error("Visualization data failed SHA-256 verification.");
  progress("Decompressing verified datasets…");
  return new Response(
    new Blob([bytes]).stream().pipeThrough(new DecompressionStream("gzip")),
  ).json();
}
async function acquire(descriptor, rootURL, progress) {
  const key = descriptor.version + ":" + descriptor.digest;
  let bundle = await getCache(key);
  let cached = Boolean(bundle);
  if (!bundle) {
    progress("Downloading version " + descriptor.version + "…");
    if (descriptor.encoded) bundle = descriptor;
    else {
      const response = await fetch(new URL(descriptor.url, rootURL), {
        cache: "no-store",
        credentials: "omit",
      });
      if (!response.ok) throw Error("Download failed: HTTP " + response.status);
      bundle = await response.json();
    }
  } else progress("Loading stored datasets…");
  let data;
  try {
    data = await unpack(bundle, descriptor, progress);
  } catch (error) {
    if (!cached) throw error;
    // A corrupted browser cache is never trusted; use the current published bundle.
    progress("Stored bundle invalid; downloading again…");
    if (descriptor.encoded) bundle = descriptor;
    else {
      const response = await fetch(new URL(descriptor.url, rootURL), {
        cache: "no-store",
        credentials: "omit",
      });
      if (!response.ok) throw error;
      bundle = await response.json();
    }
    data = await unpack(bundle, descriptor, progress);
    cached = false;
  }
  const saved = cached || (await putCache(key, bundle));
  return { data, saved, cached };
}
function button(text, handler) {
  const b = el("button", text, "control");
  b.type = "button";
  b.addEventListener("click", handler);
  return b;
}
function select(
  root,
  id,
  labelText,
  options,
  onChange,
  createDropdown,
  value = "",
) {
  const wrapper = el("div", undefined, "viz-control"),
    labelNode = el("span", labelText, "viz-control-label"),
    target = el("div");
  target.id = id;
  wrapper.append(labelNode, target);
  root.append(wrapper);
  const picker = createDropdown(target, {
    label: labelText,
    placeholder: labelText,
    onChange,
  });
  picker.setOptions(options);
  picker.setValue(value);
  return { picker, wrapper };
}
function options(rows, value, labelFn) {
  return rows
    .map((row) => ({ value: String(value(row)), label: labelFn(row) }))
    .sort((a, b) => a.label.localeCompare(b.label));
}
function group(rows, key) {
  const map = new Map();
  for (const row of rows) {
    const code = row[key];
    if (code == null) continue;
    if (!map.has(code)) map.set(code, []);
    map.get(code).push(row);
  }
  return map;
}

function createExplorer(root, data, createDropdown) {
  const section = el("details", undefined, "viz-explorer doc-collapsible");
  const summary=el("summary"); summary.append(el("h2","Explore datasets"));
  section.append(summary);
  const controls = el("div", undefined, "viz-toolbar");
  section.append(controls);
  const names = Object.keys(data),
    search = el("input");
  search.type = "search";
  search.placeholder = "Search records";
  search.className = "control viz-input";
  search.setAttribute("aria-label", "Search dataset records");
  const inputWrap = el("div", undefined, "viz-control");
  inputWrap.append(el("span", "Search", "viz-control-label"), search);
  let dataset = names.includes("countries") ? "countries" : names[0],
    page = 0,
    filtered = [],
    timer;
  const table = el("div", undefined, "viz-records"),
    detail = el("pre", undefined, "viz-record-detail");
  detail.hidden = true;
  const footer = el("div", undefined, "viz-toolbar"),
    info = el("span", undefined, "viz-count");
  const previous = button("Previous", () => {
    page--;
    render();
  });
  const next = button("Next", () => {
    page++;
    render();
  });
  const pages=el("div",undefined,"viz-pagination");
  footer.append(info,pages);
  section.append(table, footer, detail);
  root.append(section);
  select(
    controls,
    "viz-dataset",
    "Dataset",
    names.map((name) => ({ value: name, label: name.replaceAll("_", " ") })),
    (value) => {
      dataset = value;
      page = 0;
      filter();
    },
    createDropdown,
    dataset,
  );
  controls.append(inputWrap);
  search.addEventListener("input", () => {
    clearTimeout(timer);
    timer = setTimeout(() => {
      page = 0;
      filter();
    }, 180);
  });
  function filter() {
    const value = data[dataset];
    const rows = Array.isArray(value)
      ? value
      : Object.entries(value || {}).map(([key, record]) => ({ key, record }));
    const query = search.value.toLowerCase().trim();
    filtered = query
      ? rows.filter((row) => JSON.stringify(row).toLowerCase().includes(query))
      : rows;
    render();
  }
  function render() {
    detail.hidden = true;
    table.replaceChildren();
    const rows = filtered.slice(page * 25, page * 25 + 25);
    const t = el("table"),
      h = el("thead"),
      tr = el("tr");
    const keys = Object.keys(rows[0] || {}).slice(0, 5);
    for (const key of [...keys, "Record"]) tr.append(el("th", key));
    h.append(tr);
    t.append(h);
    const body = el("tbody");
    for (const row of rows) {
      const line = el("tr");
      for (const key of keys) {
        const value = readable(row[key]);
        line.append(
          el("td", value.length > 70 ? value.slice(0, 67) + "…" : value),
        );
      }
      const action = el("td");
      action.append(
        button("Inspect", () => {
          detail.textContent = JSON.stringify(row, null, 2);
          detail.hidden = false;
          detail.scrollIntoView({ block: "nearest" });
        }),
      );
      line.append(action);
      body.append(line);
    }
    t.append(body);
    table.append(t);
    info.textContent = filtered.length
      ? number(page * 25 + 1) +
        "–" +
        number(Math.min(filtered.length, (page + 1) * 25)) +
        " of " +
        number(filtered.length)
      : "No records";
    previous.disabled = page === 0;
    const total=Math.max(1,Math.ceil(filtered.length/25));
    pages.replaceChildren(previous);
    const indexes=[...new Set([0,page-1,page,page+1,total-1].filter(p=>p>=0&&p<total))].sort((a,b)=>a-b);
    let last=-1;
    for(const p of indexes){
      if(p-last>1)pages.append(el("span","…"));
      const b=button(String(p+1),()=>{page=p;render();});
      if(p===page)b.setAttribute("aria-current","page");
      pages.append(b);last=p;
    }
    pages.append(next);
    next.disabled=(page+1)*25>=filtered.length;
  }
  filter();
}

// A searchable multiselect renders only a small result window, including for
// the thousands of language identifiers in the catalogue.
function multiSelect(root, title, choices, selected, onChange, createDropdown) {
  const wrapper=el("div",undefined,"viz-control");
  const name=el("span",title,"viz-control-label");
  const target=el("div");
  target.id="viz-multi-"+title.toLowerCase();
  wrapper.append(name,target);root.append(wrapper);
  const picker=createDropdown(target,{
    label:title,placeholder:title==="Layers"?"Choose layers":"All "+title.toLowerCase(),
    multiple:true,searchable:title!=="Layers",
    onChange(values){selected.clear();for(const value of values)selected.add(value);onChange();}
  });
  picker.setOptions(choices);
  picker.setValue(selected);
}
function domainLabel(row) {
  return "."+(row.unicode_label||row.name)+(row.unicode_label?" (."+row.name+")":"");
}

function createMap(root, data, createDropdown, mapOptions = {}) {
  const stateKey="geo-map-view:"+mapOptions.version;
  let saved={};try{saved=JSON.parse(sessionStorage.getItem(stateKey)||"{}")||{};}catch{}
  const cities = data.cities || [],
    countries = data.countries || [],
    languages = data.languages || [],
    territoryLanguages = data.territory_languages || [],
    territoryCurrencies = data.territory_currencies || [],
    extensions = data.domain_extensions || [];
  const countriesByCode = new Map(countries.map((row) => [row.code, row])),
    langsByCode = new Map(languages.map((row) => [row.code, row]));
  // Prefer the verified versioned release data. Older snapshots retain the pinned fallback.
  const cartography=data.geographic_boundaries;
  const fallback=mapOptions.fallback||{};
  const lines=kind=>cartography.filter(r=>r.kind===kind).flatMap(r=>r.geometry.type==="MultiLineString"?r.geometry.coordinates:[r.geometry.coordinates]);
  const coastlines=cartography?lines("coastline"):fallback.coastlines;
  const boundaries=cartography?lines("boundary"):fallback.boundaries;
  const disputedBoundaries=cartography?lines("disputed_boundary"):fallback.disputedBoundaries;
  const territoryPolygons=cartography?cartography.filter(r=>r.kind==="territory"):fallback.territories;
  const waters=data.marine_areas||fallback.marineAreas;
  const marineById=new Map(waters.map(r=>[r.id,r]));
  const islandRows=data.islands||fallback.islands||[];
  const islandById=new Map(islandRows.map(r=>[r.id,r]));
  const islandIndex=buildTerritoryIndex(islandRows.map(r=>({country_code:r.id,geometry:r.geometry})));
  const marineIndex=buildTerritoryIndex(waters.map(r=>({country_code:r.id,geometry:r.geometry})));
  const territoryIndex=buildTerritoryIndex(territoryPolygons);
  const citiesByCountry = group(cities, "country_code"),
    languagesByCountry = group(territoryLanguages, "country_code"),
    currenciesByCountry = group(territoryCurrencies, "country_code"),
    domainsByCountry = group(extensions, "country_code");
  const langCountries = group(territoryLanguages, "language_code"),
    currencyCountries = group(territoryCurrencies, "currency_code");
  const regionCounts = group(data.regions || [], "country_code");
  let mode=["points","city-heat","population-heat"].includes(saved.mode)?saved.mode:"points",
    threshold = Number.isFinite(saved.threshold)?saved.threshold:12000,
    zoom = Number.isFinite(saved.zoom)?saved.zoom:1,
    panX = 0,
    panY = 0,
    visible = [],
    spatial = buildSpatialIndex([]),
    territoryMasks=new Map(),
    selectedCity = null,
    selectedTerritory = saved.territory||"",
    selectedMarine=saved.marine||"",
    frame = 0,
    disposed = false;
  const section = el("section", undefined, "viz-map");
  const heading = el("h2", "Interactive map");
  heading.id = "viz-map-title";
  section.append(heading);
  const toolbar = el("div", undefined, "viz-toolbar");
  section.append(toolbar);
  const layers = new Set(saved.layers||["cities"]);
  const continentCodes = new Set(saved.continents||[]), countryCodes = new Set(saved.countries||[]);
  const filters = { languages: new Set(saved.languages||[]), currencies: new Set(saved.currencies||[]), domains: new Set(saved.domains||[]) };
  select(toolbar,"viz-display","Visualization",[{value:"points",label:"Population circles"},{value:"city-heat",label:"City density heat map"},{value:"population-heat",label:"Population-weighted heat map"}],value=>{mode=value;populationLegendKey="";schedule();},createDropdown,mode);
  multiSelect(toolbar, "Layers", [
    { value: "cities", label: "Cities" },
    { value: "languages", label: "Language territories" },
    { value: "currencies", label: "Currency territories" },
    { value: "domains", label: "Domain territories" },
  ], layers, update, createDropdown);
  multiSelect(toolbar, "Continents", options(data.continents || [], r => r.code, r => label(r, r.code)), continentCodes, () => { update(); fit(); }, createDropdown);
  multiSelect(toolbar, "Territories", options(countries, r => r.code, r => label(r, r.code)), countryCodes, () => { selectedCity = null; update(); fit(); }, createDropdown);
  select(toolbar, "viz-population", "Min. population", [
    { value: "0", label: "All cities" },
    { value: "12000", label: "12,000+" },
    { value: "100000", label: "100,000+" },
    { value: "1000000", label: "1 million+" },
  ], value => { threshold = Number(value); update(); }, createDropdown, String(threshold));
  multiSelect(toolbar, "Languages", [...langCountries.keys()].filter(Boolean).map(code => ({ value: code, label: label(langsByCode.get(code), code) + " (" + code + ")" })).sort((a,b) => a.label.localeCompare(b.label)), filters.languages, update, createDropdown);
  multiSelect(toolbar, "Currencies", options((data.currencies || []).filter(r => currencyCountries.has(r.code)), r => r.code, r => label(r, r.code) + " (" + r.code + ")"), filters.currencies, update, createDropdown);
  multiSelect(toolbar, "Domains", options(extensions.filter(r => r.country_code), r => r.name, domainLabel), filters.domains, update, createDropdown);
  const date = el("input");
  date.type = "date";
  date.value = saved.date || new Date().toISOString().slice(0, 10);
  date.className = "control viz-date";
  date.setAttribute("aria-label", "Currency usage date");
  date.addEventListener("change", update);
  const dateWrap = el("div", undefined, "viz-control");
  dateWrap.append(el("span", "Currency usage date", "viz-control-label"), date);
  toolbar.append(dateWrap);
  const controls = el("div", undefined, "viz-map-actions"),
    stats = el("div", undefined, "viz-count");
  controls.append(
    button("−", () => changeZoom(1 / 1.4)),
    button("+", () => changeZoom(1.4)),
    button("Reset", reset),
    button("Fit", fit),
    stats,
  );
  const canvas = el("canvas", undefined, "viz-canvas");
  canvas.tabIndex = 0;
  canvas.setAttribute("aria-label", "Interactive city coordinate map");
  const legend = el("p", undefined, "viz-legend"),
    inspector = el("div", undefined, "viz-inspector");
  const populationLegend=el("div",undefined,"viz-population-legend");
  let populationLegendKey="";
  const heatCanvas=document.createElement("canvas");
  section.append(controls, canvas, legend, inspector);
  root.append(section);

  // A viewport-sized dialog is intentionally not the Fullscreen API.
  // Move the live map instead of cloning it, preserving selection and filters.
  const viewport = el("dialog", undefined, "viz-viewport");
  viewport.setAttribute("aria-labelledby", heading.id);
  const expand = button("Expand map", toggleViewport);
  expand.setAttribute("aria-expanded", "false");
  controls.append(expand,button("PNG",()=>captureMap(false)),button("PNG + details",()=>captureMap(true)));

  // Render the current map into a new PNG, with optional full readable details.
  // No screen permissions, external service, or third-party screenshot library.
  function captureMap(includeDetails) {
    if(frame) cancelAnimationFrame(frame);
    draw();
    const d=dimensions();
    if(!d.w||!d.h)return;
    const style=getComputedStyle(document.documentElement);
    const colors={surface:style.getPropertyValue("--surface").trim(),paper:style.getPropertyValue("--paper").trim(),ink:style.getPropertyValue("--ink").trim(),muted:style.getPropertyValue("--muted").trim(),line:style.getPropertyValue("--line").trim()};
    const pad=24, header=82, footer=48, panelWidth=360, mapWidth=Math.round(d.w),mapHeight=Math.round(d.h);
    const output=document.createElement("canvas"), measure=output.getContext("2d");
    const content=[];
    const font=(size,bold=false)=>(bold?"600 ":"400 ")+size+"px Geist, sans-serif";
    function addText(text,size,bold=false,color=colors.ink) {
      measure.font=font(size,bold);
      const limit=panelWidth-32;let line="";
      for(const word of text.trim().split(/\s+/)){
        if(line&&measure.measureText(line+" "+word).width>limit){content.push({text:line,size,bold,color});line=word;}
        else line+=(line?" ":"")+word;
      }
      if(line)content.push({text:line,size,bold,color});
    }
    if(includeDetails) {
      for(const item of inspector.querySelectorAll("h3,h4,h5,dt,dd,.viz-language-name,.viz-language-source,p")) {
        const text=item.textContent.trim();if(!text)continue;
        const isHeading=/^H[3-5]$/.test(item.tagName);
        const isLabel=item.tagName==="DT";
        addText(text,isHeading?16:isLabel?11:13,isHeading||isLabel,isLabel?colors.muted:colors.ink);
      }
    }
    const panelHeight=content.reduce((h,l)=>h+l.size+7,32);
    const width=mapWidth+pad*2+(includeDetails?panelWidth+pad:0);
    const height=header+Math.max(mapHeight,includeDetails?panelHeight:0)+footer;
    const scale=Math.min(2,4096/Math.max(width,height));
    output.width=Math.round(width*scale);output.height=Math.round(height*scale);
    const pen=output.getContext("2d");pen.scale(scale,scale);
    pen.fillStyle=colors.surface;pen.fillRect(0,0,width,height);
    pen.fillStyle=colors.ink;pen.font=font(25,true);pen.fillText("Geo Catalog · Interactive map",pad,35);
    pen.font=font(13);pen.fillStyle=colors.muted;
    pen.fillText(stats.textContent+" · Dataset "+String(mapOptions.version||"").split(":")[0],pad,58);
    pen.fillStyle=colors.paper;pen.fillRect(pad,header,mapWidth,mapHeight);
    pen.drawImage(canvas,pad,header,mapWidth,mapHeight);
    pen.strokeStyle=colors.line;pen.strokeRect(pad,header,mapWidth,mapHeight);
    if(includeDetails){
      const x=pad*2+mapWidth;pen.fillStyle=colors.paper;pen.fillRect(x,header,panelWidth,Math.max(mapHeight,panelHeight));
      let y=header+25;
      for(const line of content){pen.font=font(line.size,line.bold);pen.fillStyle=line.color;pen.fillText(line.text,x+16,y);y+=line.size+7;}
    }
    pen.font=font(11);pen.fillStyle=colors.muted;
    pen.fillText("Geo Catalog by Numerimondes · Natural Earth v5.1.1 (public domain) · Territory associations, not individual language use",pad,height-18);
    output.toBlob(blob=>{if(!blob)return;const url=URL.createObjectURL(blob);const a=el("a");a.href=url;const stamp=new Date().toISOString().replace(/[:.]/g,"-");a.download="geo-catalog-map"+(includeDetails?"-details":"")+"-"+stamp+".png";a.click();setTimeout(()=>URL.revokeObjectURL(url),1000);},"image/png");
  }

  function saveView(){
    const k=dimensions().k||1;
    try{sessionStorage.setItem(stateKey,JSON.stringify({mode,threshold,zoom,longitude:-panX/k,latitude:panY/k,layers:[...layers],continents:[...continentCodes],countries:[...countryCodes],languages:[...filters.languages],currencies:[...filters.currencies],domains:[...filters.domains],date:date.value,city:selectedCity?.id,territory:selectedTerritory,marine:selectedMarine}));}catch{}
  }
  window.addEventListener("pagehide",saveView);
  function restoreViewport(focus = true) {
    if (!viewport.contains(section)) return;
    viewport.before(section);
    viewport.remove();
    section.classList.remove("viz-expanded");
    expand.textContent = "Expand map";
    expand.setAttribute("aria-expanded", "false");
    if (focus) expand.focus({ preventScroll: true });
    schedule();
  }

  function toggleViewport() {
    if(mapOptions.expanded&&mapOptions.exitUrl){saveView();location.assign(mapOptions.exitUrl);return;}
    if(!mapOptions.expanded&&mapOptions.openUrl){saveView();location.assign(mapOptions.openUrl);return;}
    if (viewport.open) {
      viewport.close();
      restoreViewport();
      return;
    }
    showViewport();
  }
  function showViewport(){
    section.before(viewport);
    viewport.append(section);
    section.classList.add("viz-expanded");
    expand.textContent = "Exit expanded map";
    expand.setAttribute("aria-expanded", "true");
    viewport.showModal();
    expand.focus({ preventScroll: true });
    schedule();
  }

  viewport.addEventListener("cancel",event=>{if(mapOptions.expanded&&mapOptions.exitUrl){event.preventDefault();saveView();location.assign(mapOptions.exitUrl);}});
  viewport.addEventListener("close", () => {
    if (!viewport.open) restoreViewport();
  });
  const ctx = canvas.getContext("2d");
  function currentCurrency(row) {
    return row.tender && row.valid_from && row.valid_from <= date.value &&
      (!row.valid_through || row.valid_through >= date.value);
  }

  function update() {
    const masks = new Map();
    for (const record of countries) {
      const code = record.code;
      if (continentCodes.size && !continentCodes.has(record.continent_code)) continue;
      if (countryCodes.size && !countryCodes.has(code)) continue;
      const lang = languagesByCountry.get(code) || [];
      const currency = (currenciesByCountry.get(code) || []).filter(currentCurrency);
      const domain = domainsByCountry.get(code) || [];
      if (filters.languages.size && !lang.some(r => filters.languages.has(r.language_code))) continue;
      if (filters.currencies.size && !currency.some(r => filters.currencies.has(r.currency_code))) continue;
      if (filters.domains.size && !domain.some(r => filters.domains.has(r.name))) continue;
      let mask = layers.has("cities") ? 1 : 0;
      if (layers.has("languages") && lang.length) mask |= 2;
      if (layers.has("currencies") && currency.length) mask |= 4;
      if (layers.has("domains") && domain.length) mask |= 8;
      if (mask) masks.set(code, mask);
    }
    territoryMasks=masks;
    visible = [];
    for (const c of cities) {
      const mask = masks.get(c.country_code);
      if (!mask || !Number.isFinite(c.latitude) || !Number.isFinite(c.longitude) ||
          (threshold > 0 && !(c.population >= threshold))) continue;
      visible.push({ city: c, mask });
    }
    spatial = buildSpatialIndex(visible);
    if (selectedCity && !masks.has(selectedCity.country_code)) selectedCity = null;
    const layerNames = [...layers].map(key => ({cities:"Cities",languages:"Languages",currencies:"Currencies",domains:"Domains"})[key]);
    legend.replaceChildren();
    if(layers.has("cities"))legend.append(populationLegend);
    for (const [key, bit, color] of [["Cities",1,"var(--brand)"],["Languages",2,"#22c55e"],["Currencies",4,"#eab308"],["Domains",8,"#a78bfa"]]) {
      if (!layerNames.includes(key)||key==="Cities") continue;
      const item = el("span", key, "viz-layer-key");
      const swatch = el("i"); swatch.style.background = color; item.prepend(swatch); legend.append(item);
    }
    legend.append(el("span", " Low-zoom points are grouped; symbol sizes are relative to the visible cities. Language, currency and domain overlays indicate territory-level associations only, not city-level usage. Basemap: Natural Earth v5.1.1; land 1:10m, marine areas 1:50m (public domain; dashed disputed boundaries)."));
    stats.textContent = number(visible.length) + " cities · " + number(new Set(visible.map(e=>e.city.country_code)).size) + " territories";
    inspect();
    schedule();
  }

  function fit() {
    if (!visible.length) { reset(); return; }
    let west=180,east=-180,south=90,north=-90;
    for (const {city} of visible) {
      west=Math.min(west,city.longitude); east=Math.max(east,city.longitude);
      south=Math.min(south,city.latitude); north=Math.max(north,city.latitude);
    }
    const d=dimensions();
    const k=Math.min(d.w/Math.max(east-west,0.15),d.h/Math.max(north-south,0.15))*0.85;
    zoom=Math.max(1,Math.min(MAX_MAP_ZOOM,k/Math.min(d.w/360,d.h/180)));
    const scale=dimensions().k;
    panX=-(west+east)/2*scale; panY=(south+north)/2*scale;
    schedule();
  }
  function dimensions() {
    const r = canvas.getBoundingClientRect();
    return {
      w: r.width,
      h: r.height,
      k: Math.min(r.width / 360, r.height / 180) * zoom,
    };
  }
  function project(c, d) {
    return [
      d.w / 2 + panX + c.longitude * d.k,
      d.h / 2 + panY - c.latitude * d.k,
    ];
  }
  function draw() {
    frame = 0;
    if (disposed || !canvas.isConnected) return;
    const d = dimensions(),
      ratio = Math.min(devicePixelRatio || 1, 2);
    if (!d.w || !d.h) return;
    if (
      canvas.width !== Math.round(d.w * ratio) ||
      canvas.height !== Math.round(d.h * ratio)
    ) {
      canvas.width = Math.round(d.w * ratio);
      canvas.height = Math.round(d.h * ratio);
    }
    ctx.setTransform(ratio, 0, 0, ratio, 0, 0);
    ctx.clearRect(0, 0, d.w, d.h);
    const style = getComputedStyle(document.documentElement);
    // Ocean background and land polygons make the geographical surface explicit.
    ctx.fillStyle=style.getPropertyValue("--map-ocean");ctx.fillRect(0,0,d.w,d.h);
    ctx.fillStyle=style.getPropertyValue("--map-land");const landPath=new Path2D();
    for(const feature of territoryPolygons){const polygons=feature.geometry.type==="Polygon"?[feature.geometry.coordinates]:feature.geometry.coordinates;for(const rings of polygons)for(const ring of rings){let first=true;for(const [lon,lat] of ring){const x=d.w/2+panX+lon*d.k,y=d.h/2+panY-lat*d.k;if(first)landPath.moveTo(x,y);else landPath.lineTo(x,y);first=false;}landPath.closePath();}}
    ctx.fill(landPath,"evenodd");
    ctx.strokeStyle = style.getPropertyValue("--line");
    ctx.lineWidth = 0.7;
    ctx.beginPath();
    for (let x = -180; x <= 180; x += 30) {
      const p = project({ longitude: x, latitude: 85 }, d),
        q = project({ longitude: x, latitude: -85 }, d);
      ctx.moveTo(...p);
      ctx.lineTo(...q);
    }
    for (let y = -60; y <= 60; y += 30) {
      const p = project({ longitude: -180, latitude: y }, d),
        q = project({ longitude: 180, latitude: y }, d);
      ctx.moveTo(...p);
      ctx.lineTo(...q);
    }
    ctx.stroke();
    // Natural Earth vector geometry is a separate versioned cartographic backdrop.
    function drawLines(lines,dashed){
      ctx.beginPath();ctx.setLineDash(dashed?[3,3]:[]);
      for(const line of lines){let last=null;for(const [lon,lat] of line){const x=d.w/2+panX+lon*d.k,y=d.h/2+panY-lat*d.k;if(last==null||Math.abs(lon-last)>180)ctx.moveTo(x,y);else ctx.lineTo(x,y);last=lon;}}
      ctx.stroke();ctx.setLineDash([]);
    }
    ctx.strokeStyle=style.getPropertyValue("--muted");ctx.globalAlpha=.42;ctx.lineWidth=.8;
    // Territory-level evidence belongs to territory polygons, not city symbols.
    const overlayColors=[[2,"#22c55e"],[4,"#eab308"],[8,"#a78bfa"]];
    for(const [bit,color] of overlayColors){
      ctx.fillStyle=color;ctx.globalAlpha=.14;ctx.beginPath();
      for(const [code,mask] of territoryMasks){
        if(!(mask&bit))continue;
        for(const ring of territoryIndex.rings(code)){
          let first=true;for(const [lon,lat] of ring){const x=d.w/2+panX+lon*d.k,y=d.h/2+panY-lat*d.k;if(first)ctx.moveTo(x,y);else ctx.lineTo(x,y);first=false;}ctx.closePath();
        }
      }
      ctx.fill("evenodd");
    }
    ctx.globalAlpha=.42;
    drawLines(coastlines,false);drawLines(boundaries,false);drawLines(disputedBoundaries,true);ctx.globalAlpha=1;
    if(selectedTerritory||selectedMarine){ctx.strokeStyle=style.getPropertyValue("--brand");ctx.lineWidth=1.7;drawLines(selectedTerritory?territoryIndex.rings(selectedTerritory):marineIndex.rings(selectedMarine),false);}
    const colors = [style.getPropertyValue("--brand"), "#22c55e", "#eab308", "#a78bfa"];
    const west = (-d.w / 2 - panX) / d.k, east = (d.w / 2 - panX) / d.k;
    const south = (-d.h / 2 + panY) / d.k, north = (d.h / 2 + panY) / d.k;
    const points = spatial.points({west,east,south,north}, d.k).filter(({city})=>city.longitude>=west&&city.longitude<=east&&city.latitude>=south&&city.latitude<=north);
    // Rescale symbols against the current viewport rather than global population.
    // Dense views use compact marks; a sparse zoomed view makes local cities legible.
    const maxPopulation=points.reduce((max,{city})=>Math.max(max,city.population||0),1);
    const populationBounds=[threshold,...[1000,10000,100000,1000000,10000000].filter(n=>n>threshold&&n<=maxPopulation)];
    const dark=document.documentElement.dataset.theme==="dark";
    const palette=dark?["#4077b0","#5a9bd3","#83bbe8","#a9d6f6","#d2edff","#f0f9ff"]:["#8fc4e8","#65a5d8","#4087c5","#2168ac","#164987","#0c2d59"];
    const populationColors=populationBounds.map((_,i)=>palette[Math.round(i*(palette.length-1)/Math.max(1,populationBounds.length-1))]);
    const key=mode+":"+populationBounds.join(",")+":"+dark;
    if(key!==populationLegendKey){
      populationLegendKey=key;populationLegend.replaceChildren();
      if(mode==="points"){
        populationLegend.append(el("strong","City population:"));
        for(let i=0;i<populationBounds.length;i++){const from=populationBounds[i],to=populationBounds[i+1];const text=to?number(from)+"–<"+number(to):number(from)+"+";const item=el("span",text,"viz-layer-key");const swatch=el("i");swatch.style.background=populationColors[i];item.prepend(swatch);populationLegend.append(item);}
      }else{
        populationLegend.append(el("strong",mode==="city-heat"?"City record density:":"Recorded city population intensity:"),el("span","Low"),el("span",undefined,"viz-heat-gradient "+(mode==="population-heat"?"heat-population":"heat-density")),el("span","High"),el("small","Relative to current viewport; clipped to generalized land. Not a population-per-area estimate."));
      }
    }
    function populationColor(pop){let i=populationBounds.length-1;while(i>0&&pop<populationBounds[i])i--;return populationColors[i];}
    const maxRadius=Math.max(2,Math.min(20,Math.sqrt(d.w*d.h/Math.max(1,points.length))*0.32));
    const minRadius=Math.max(0.65,maxRadius*0.18);
    // Batch proportional population circles by palette class. Large marks
    // are painted first so small local cities remain visible above them.
    if(layers.has("cities")&&mode!=="points"){
      const field=heatField(points,mode,{...d,panX,panY});
      heatCanvas.width=field.width;heatCanvas.height=field.height;
      const heat=heatCanvas.getContext("2d");heat.putImageData(new ImageData(heatPixels(field,mode),field.width,field.height),0,0);
      // The land path is the actual Natural Earth geometry. Never smear
      // a land-based city intensity surface into the surrounding ocean.
      ctx.save();ctx.clip(landPath,"evenodd");ctx.imageSmoothingEnabled=true;ctx.drawImage(heatCanvas,0,0,d.w,d.h);ctx.restore();
      ctx.strokeStyle=style.getPropertyValue("--muted");ctx.globalAlpha=.65;ctx.lineWidth=.8;drawLines(coastlines,false);drawLines(boundaries,false);drawLines(disputedBoundaries,true);ctx.globalAlpha=1;
    }else if(layers.has("cities")){
      const groups=populationColors.map(()=>[]);
      for(const point of points){
        if(!(point.mask&1))continue;
        const city=point.city,color=populationColor(city.population||0);
        const radius=minRadius+(maxRadius-minRadius)*Math.sqrt(Math.max(0,city.population||0)/maxPopulation);
        groups[populationColors.indexOf(color)].push({city,radius});
      }
      ctx.globalAlpha=.82;
      for(let i=groups.length-1;i>=0;i--){
        ctx.fillStyle=populationColors[i];ctx.beginPath();
        for(const {city,radius} of groups[i]){
          const x=d.w/2+panX+city.longitude*d.k,y=d.h/2+panY-city.latitude*d.k;
          ctx.moveTo(x+radius,y);ctx.arc(x,y,radius,0,Math.PI*2);
        }
        ctx.fill();
      }
      ctx.globalAlpha=1;
    }
    if (selectedCity) {
      const [x, y] = project(selectedCity, d);
      ctx.strokeStyle = style.getPropertyValue("--ink");
      ctx.lineWidth = 2;
      ctx.beginPath();
      ctx.arc(x, y, 5, 0, Math.PI * 2);
      ctx.stroke();
    }
  }
  function schedule() {
    if (!frame) frame = requestAnimationFrame(draw);
  }
  function reset() {
    zoom = 1;
    panX = panY = 0;
    schedule();
  }
  function changeZoom(multiplier, x = null, y = null) {
    const d = dimensions(),
      next = Math.max(1, Math.min(MAX_MAP_ZOOM, zoom * multiplier)),
      factor = next / zoom;
    const px = (x ?? d.w / 2) - d.w / 2,
      py = (y ?? d.h / 2) - d.h / 2;
    panX = px - (px - panX) * factor;
    panY = py - (py - panY) * factor;
    zoom = next;
    schedule();
  }
  const tooltip=el("div",undefined,"viz-map-tooltip");
  tooltip.hidden=true;
  section.append(tooltip);
  function hit(event) {
    const d=dimensions(),r=canvas.getBoundingClientRect();
    const longitude=(event.clientX-r.left-d.w/2-panX)/d.k;
    const latitude=-(event.clientY-r.top-d.h/2-panY)/d.k;
    const territory=territoryIndex.at(longitude,latitude);return {city:layers.has("cities")?spatial.nearest(longitude,latitude,6/d.k):null,territory,marine:territory?"":marineIndex.at(longitude,latitude)};
  }
  let drag = null;
  canvas.addEventListener("pointerdown", (event) => {
    if (!event.isPrimary) return;
    canvas.setPointerCapture(event.pointerId);
    drag = {
      x: event.clientX,
      y: event.clientY,
      startX: event.clientX,
      startY: event.clientY,
      moved: false,
    };
  });
  canvas.addEventListener("pointermove", (event) => {
    if (!event.isPrimary) return;
    if (!drag) { const result=hit(event),city=result.city; tooltip.hidden=!city&&!result.territory&&!result.marine; if(city||result.territory||result.marine){tooltip.textContent=city?label(city, String(city.id))+" · "+(city.population==null?"Population unavailable":number(city.population)+" residents")+" · "+label(countriesByCode.get(city.country_code),city.country_code):result.territory?label(countriesByCode.get(result.territory),result.territory):marineById.get(result.marine)?.name||""; tooltip.style.left=Math.min(event.clientX+12,innerWidth-220)+"px"; tooltip.style.top=Math.max(0,event.clientY-38)+"px";} return; }
    tooltip.hidden=true;
    const dx = event.clientX - drag.x,
      dy = event.clientY - drag.y;
    panX += dx;
    panY += dy;
    drag.x = event.clientX;
    drag.y = event.clientY;
    drag.moved ||= Math.hypot(drag.x - drag.startX, drag.y - drag.startY) > 5;
    schedule();
  });
  canvas.addEventListener("pointerup", (event) => {
    if (!drag || !event.isPrimary) return;
    if (!drag.moved) {
      const result=hit(event),best=result.city;
      if (best) {
        selectedCity = best;selectedTerritory=best.country_code;selectedMarine="";

        inspect(best.country_code);
        schedule();
      }else if(result.territory && countriesByCode.has(result.territory)){selectedCity=null;selectedTerritory=result.territory;selectedMarine="";inspect(selectedTerritory);schedule();}else if(result.marine){selectedCity=null;selectedTerritory="";selectedMarine=result.marine;inspect("");schedule();}
    }
    drag = null;
  });
  canvas.addEventListener("pointerleave",()=>{tooltip.hidden=true;});
  canvas.addEventListener("dblclick",event=>{const r=canvas.getBoundingClientRect();changeZoom(2,event.clientX-r.left,event.clientY-r.top);});
  canvas.addEventListener("pointercancel", () => {
    drag = null;
  });
  canvas.addEventListener(
    "wheel",
    (event) => {
      if (!event.ctrlKey && !viewport.open && !mapOptions.expanded) return;
      event.preventDefault();
      const r = canvas.getBoundingClientRect();
      changeZoom(
        Math.exp(-event.deltaY * 0.004),
        event.clientX - r.left,
        event.clientY - r.top,
      );
    },
    { passive: false },
  );
  canvas.addEventListener("keydown", (event) => {
    if (event.key === "+" || event.key === "=") {
      event.preventDefault();
      changeZoom(1.4);
    } else if (event.key === "-") {
      event.preventDefault();
      changeZoom(1 / 1.4);
    }
  });
  const sourceTooltip=el("div",undefined,"viz-source-tooltip");
  sourceTooltip.id="geo-source-tooltip";sourceTooltip.setAttribute("role","tooltip");sourceTooltip.hidden=true;section.append(sourceTooltip);
  function sourceInfo(records){
    const wrapper=el("span",undefined,"viz-source-info");
    const sourceNames=[...new Set(records.map(r=>r.source==="cldr"?"CLDR":r.source==="glottolog"?"Glottolog":r.source))].filter(Boolean);
    wrapper.append(el("span","Data source: "+sourceNames.join(" · ")));
    const info=el("button",undefined,"viz-info-icon");info.type="button";
    info.setAttribute("aria-label","About the source dataset");info.setAttribute("aria-describedby",sourceTooltip.id);
    info.innerHTML='<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" aria-hidden="true"><circle cx="12" cy="12" r="9"/><path d="M12 11v5M12 7v1"/></svg>';
    const details=sourceNames.map(name=>name==="CLDR"?"This information comes from Unicode CLDR, the Common Locale Data Repository. Population and official-status values are source observations.":name==="Glottolog"?"This information comes from Glottolog, a catalogue of languages and their documented geographic associations. It does not establish population estimates or official status.":"This information comes from the "+name+" source dataset.").join(" ");
    function show(){sourceTooltip.textContent=details;sourceTooltip.hidden=false;const box=info.getBoundingClientRect();const left=Math.max(8,Math.min(innerWidth-sourceTooltip.offsetWidth-8,box.left));const top=box.bottom+sourceTooltip.offsetHeight+8<innerHeight?box.bottom+6:Math.max(8,box.top-sourceTooltip.offsetHeight-6);sourceTooltip.style.left=left+"px";sourceTooltip.style.top=top+"px";}
    function hide(){sourceTooltip.hidden=true;}
    info.addEventListener("pointerenter",show);info.addEventListener("pointerleave",hide);
    info.addEventListener("focus",show);info.addEventListener("blur",hide);info.addEventListener("click",show);
    info.addEventListener("keydown",event=>{if(event.key==="Escape"){event.stopPropagation();hide();}});
    wrapper.append(info);return wrapper;
  }
  function inspect(code = selectedCity?.country_code || selectedTerritory || (countryCodes.size===1?[...countryCodes][0]:"")) {
    inspector.replaceChildren();
    sourceTooltip.hidden=true;
    const water=marineById.get(selectedMarine);
    if(!code&&water){inspector.append(el("h3",water.name),el("p",water.kind+" · Natural Earth v5.1.1 · 1:50m"),el("p","Named marine geographic area, not an authoritative maritime jurisdiction.","viz-legend"));return;}
    const record = countriesByCode.get(code);
    if (!record) {
      inspector.append(
        el(
          "p",
          "Select a city on the map or choose a territory to see its associated data.",
          "viz-legend",
        ),
      );
      return;
    }
    const hasCity=selectedCity?.country_code===code;
    if(hasCity){
      inspector.append(el("h3",label(selectedCity,String(selectedCity.id))));
      const cityData=el("dl",undefined,"viz-details viz-city-details");
      for(const [key,value] of [["Population (source city)",selectedCity.population==null?"Unavailable":number(selectedCity.population)],["Coordinates",selectedCity.latitude+", "+selectedCity.longitude]])cityData.append(el("dt",key),el("dd",value));
      const island=islandById.get(islandIndex.at(selectedCity.longitude,selectedCity.latitude));
      if(island)cityData.append(el("dt",island.kind==="island_group"?"Island group":"Island"),el("dd",island.name));
      inspector.append(cityData);
    }
    const territory=el("section",undefined,"viz-territory-card");
    territory.append(el("h4",label(record,code)+" ("+code+")"));
    const rows = [
      ["Country code", code],
      ["Calling code", record.calling_code ? "+" + record.calling_code : "—"],
      ["Regions", number(regionCounts.get(code)?.length)],
      ["Catalogue city records", number(citiesByCountry.get(code)?.length)],
    ];
    const money = [
      ...new Set(
        (currenciesByCountry.get(code) || [])
          .filter(currentCurrency)
          .map((row) => row.currency_code),
      ),
    ];
    const dl = el("dl", undefined, "viz-details");
    for (const [key, value] of rows) dl.append(el("dt", key), el("dd", value));
    territory.append(dl);
    // Keep territory associations separate from the compact geographic fields.
    // Source estimates may overlap; a missing percentage is never treated as zero.
    const languageSection=el("section",undefined,"viz-language-section");
    languageSection.append(el("h5","Documented territory languages"));
    const entries=new Map();
    for(const row of languagesByCountry.get(code)||[]){
      const key=row.language_code||row.source_language_name||row.id;
      if(!entries.has(key))entries.set(key,[]);
      entries.get(key).push(row);
    }
    const languageRows=[...entries.entries()].map(([id,records])=>{
      const primary=records.find(r=>r.official_status==="official")||records.find(r=>r.population_percent!=null)||records[0];
      return {id,records,primary,name:label(langsByCode.get(id),primary.source_language_name||id)};
    }).sort((a,b)=>(b.primary.official_status==="official")-(a.primary.official_status==="official")||(b.primary.population_percent??-1)-(a.primary.population_percent??-1)||a.name.localeCompare(b.name));
    const list=el("div",undefined,"viz-language-list");
    for(const {id,records,primary,name} of languageRows){
      const item=el("div",undefined,"viz-language-item");
      item.append(el("strong",name+(primary.language_code?" ("+id+")":""),"viz-language-name"));
      const sources=[...new Set(records.map(r=>r.source==="cldr"?"CLDR":r.source==="glottolog"?"Glottolog":r.source))].filter(Boolean);
      const metadata=[];
      if(primary.official_status)metadata.push(primary.official_status.replaceAll("_"," "));
      if(primary.population_percent!=null)metadata.push(primary.population_percent+"% (source estimate)");
      const provenance=el("small",undefined,"viz-language-source");provenance.append(sourceInfo(records));if(metadata.length)provenance.append(el("span",metadata.join(" · ")));item.append(provenance);
      list.append(item);
    }
    if(!languageRows.length)list.append(el("p","No associated language records."));
    languageSection.append(list);
    territory.append(languageSection);
    const currencySection=el("section",undefined,"viz-language-section");
    currencySection.append(el("h5","Recorded currencies · "+date.value),el("p",money.join(", ")||"—"));
    territory.append(currencySection);
    const domainsSection=el("section",undefined,"viz-language-section");
    domainsSection.append(el("h5","Domain extensions"),el("p",(domainsByCountry.get(code)||[]).map(domainLabel).join(", ")||"—"));
    territory.append(domainsSection);
    inspector.append(territory);

  }
  const observer = new ResizeObserver(schedule);
  observer.observe(canvas);
  const theme = new MutationObserver(schedule);
  theme.observe(document.documentElement, {
    attributes: true,
    attributeFilter: ["data-theme"],
  });
  if(mapOptions.expanded){
    if(mapOptions.exitUrl){section.classList.add("viz-expanded");expand.textContent="Back to visualization";expand.setAttribute("aria-expanded","true");}
    else showViewport();
  }
  const scale=dimensions().k;
  if(Number.isFinite(saved.longitude))panX=-saved.longitude*scale;
  if(Number.isFinite(saved.latitude))panY=saved.latitude*scale;
  if(saved.city!=null)selectedCity=cities.find(c=>c.id===saved.city)||null;
  update();
  return () => {
    window.removeEventListener("pagehide",saveView);
    if (viewport.open) viewport.close();
    restoreViewport(false);
    disposed = true;
    observer.disconnect();
    theme.disconnect();
    if (frame) cancelAnimationFrame(frame);
  };
}
export function mountVisualization(
  root,
  descriptor,
  rootURL,
  createDropdown,
  onReady = () => {},
  mapOptions = {},
) {
  if (!root) return () => {};
  let disposed = false,
    cleanup = () => {};
  const title = el(
    "p",
    descriptor
      ? "Dataset snapshot: " +
          descriptor.version +
          " · " +
          descriptor.count +
          " reference datasets · " +
          (descriptor.bytes / 1048576).toFixed(1) +
          " MiB compressed"
      : "Visualization data is not available for this build.",
    "viz-legend",
  );
  if (!descriptor) {root.append(title);return () => {};}
  const loader=el("div",undefined,"viz-loading");
  loader.setAttribute("role","status");loader.setAttribute("aria-live","polite");
  const loadingCard=el("div",undefined,"viz-loading-card");
  const spinner=el("span",undefined,"viz-spinner");spinner.setAttribute("aria-hidden","true");
  const loadingTitle=el("h2","Preparing interactive map");
  loadingCard.append(spinner,loadingTitle,title);loader.append(loadingCard);root.append(loader);
  void getCache(descriptor.version + ":" + descriptor.digest);
  const status = el(
    "p",
    "Loading and verifying the versioned dataset bundle. The compressed bundle remains in this browser for 24 hours.",
    "viz-legend",
  );
  const prepare = button("Prepare visualization", async () => {
    prepare.disabled = true;prepare.hidden=true;spinner.hidden=false;loadingTitle.textContent="Preparing interactive map";
    try {
      const { data, saved, cached } = await acquire(
        descriptor,
        rootURL,
        (message) => {
          if (!disposed) status.textContent = message;
        },
      );
      if (disposed) return;
      status.textContent = cached
        ? "Loaded from browser storage."
        : saved
          ? "Verified data saved in browser storage."
          : "Verified data loaded; browser storage unavailable.";
      const needsFallback = !(data.geographic_boundaries && data.marine_areas && data.islands);
      if (needsFallback) status.textContent = "Loading verified cartography…";
      const fallback = needsFallback ? await loadCartographyFallback(mapOptions.fallbackURL, mapOptions.fallbackDigest) : null;
      if(disposed)return;
      status.textContent = "Initializing interactive map…";
      await new Promise(resolve => requestAnimationFrame(() => setTimeout(resolve, 0)));
      if(disposed)return;
      loader.replaceWith(title,status);
      cleanup = createMap(root, data, createDropdown,{...mapOptions,fallback,version:descriptor.version+":"+descriptor.digest});
      onReady();
      if (!mapOptions.expanded) requestAnimationFrame(() => setTimeout(() => {
        if (!disposed) {
          try { createExplorer(root, data, createDropdown); onReady(); }
          catch (error) { root.append(el("p", "Dataset explorer unavailable: " + error.message, "viz-legend")); }
        }
      }, 0));
    } catch (error) {
      if (!disposed) {
        if(!loader.isConnected){root.replaceChildren(loader);loadingCard.append(title,status,prepare);}
        spinner.hidden=true;loadingTitle.textContent="Unable to prepare map";
        status.textContent=error.message;prepare.textContent="Retry";prepare.hidden=false;prepare.disabled=false;
      }
    }
  });
  prepare.classList.add("viz-prepare");
  prepare.hidden=true;
  loadingCard.append(status,prepare);
  prepare.click();
  return () => {
    disposed = true;
    cleanup();
  };
}
