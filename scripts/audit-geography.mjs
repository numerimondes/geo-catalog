// Audit coordinates independently of SQL/schema validation. Keep original points
// unchanged; geometric mismatch is review evidence, not proof of a source error.
import {readFileSync,writeFileSync,mkdirSync} from "node:fs";
import {resolve} from "node:path";
import {createHash} from "node:crypto";
import {spawn} from "node:child_process";
import {createInterface} from "node:readline";
import {once} from "node:events";

const args=process.argv.slice(2);
const get=(key,fallback)=>{const i=args.indexOf(key);return i<0?fallback:args[i+1];};
const dataDir=resolve(get("--data-dir","dist"));
const sourceDir=resolve(get("--source-dir","tmp/sources"));
const out=resolve(get("--out","tmp/geographic-audit-"+new Date().toISOString().replace(/[:.]/g,"-")));
const sha=bytes=>createHash("sha256").update(bytes).digest("hex");
const rows=JSON.parse(readFileSync(resolve(dataDir,"cities.json"),"utf8"));
const raw=readFileSync(resolve(sourceDir,"ne_10m_admin_0_countries.geojson"));
const expected="239eec57ac17f100a11e2536cffc56752c318b50ae765b0918ff7aab4ce8f255";
if(sha(raw)!==expected)throw Error("Unexpected pinned country geometry digest");
const countryCodes=new Set(JSON.parse(readFileSync(resolve(dataDir,"countries.json"),"utf8")).map(r=>r.code));
const geometry=JSON.parse(raw);
const pointIndex=new Map();
const key=(x,y)=>x+":"+y;
function ringIndex(ring){
  const bins=new Map();
  for(let i=1;i<ring.length;i++){
    const [a,b]=ring[i-1],[c,d]=ring[i];
    if(b===d)continue;
    const edge=[a,b,c,d];
    for(let y=Math.floor(Math.min(b,d));y<=Math.floor(Math.max(b,d));y++){
      if(!bins.has(y))bins.set(y,[]);bins.get(y).push(edge);
    }
  }
  return bins;
}
function inside(x,y,bins){
  let yes=false;
  for(const [a,b,c,d] of bins.get(Math.floor(y))||[])
    if((b>y)!==(d>y)&&x<(c-a)*(y-b)/(d-b)+a)yes=!yes;
  return yes;
}
for(const feature of geometry.features){
  const p=feature.properties;
  const original=p.ISO_A2_EH||p.ISO_A2;
  const code=original==="EH"?"MA":countryCodes.has(original)?original:null;
  const polygons=feature.geometry.type==="Polygon"?[feature.geometry.coordinates]:feature.geometry.coordinates;
  for(const rings of polygons){
    let west=180,east=-180,south=90,north=-90;
    for(const [x,y] of rings[0]){west=Math.min(west,x);east=Math.max(east,x);south=Math.min(south,y);north=Math.max(north,y);}
    const entry={code,original,west,east,south,north,rings:rings.map(ringIndex)};
    for(let y=Math.floor(south/5);y<=Math.floor(north/5);y++)for(let x=Math.floor(west/5);x<=Math.floor(east/5);x++){
      const k=key(x,y);if(!pointIndex.has(k))pointIndex.set(k,[]);pointIndex.get(k).push(entry);
    }
  }
}
function locate(x,y){
  const matches=new Set();
  for(const p of pointIndex.get(key(Math.floor(x/5),Math.floor(y/5)))||[]){
    if(x<p.west||x>p.east||y<p.south||y>p.north)continue;
    if(inside(x,y,p.rings[0])&&!p.rings.slice(1).some(r=>inside(x,y,r)))matches.add(p.code||"unmapped:"+p.original);
  }
  return [...matches].sort();
}
const byId=new Map(rows.map(row=>[row.id,row]));
const sourceChecks=new Map();
const child=spawn("unzip",["-p",resolve(sourceDir,"cities500.zip"),"cities500.txt"],{stdio:["ignore","pipe","inherit"]});
const complete=once(child,"close");
for await(const line of createInterface({input:child.stdout,crlfDelay:Infinity})){
  const fields=line.split("\t"),id=Number(fields[0]),r=byId.get(id);
  if(!r)continue;
  const lat=Number(fields[4]),lon=Number(fields[5]);
  sourceChecks.set(id,{latitude:lat,longitude:lon,country_code:fields[8],population:Number(fields[14]),
    coordinates_match:lat===r.latitude&&lon===r.longitude});
}
const [code]=await complete;if(code!==0)throw Error("Cannot read GeoNames source");
const summary={total:rows.length,source_coordinates_match:0,source_coordinates_differ:0,source_record_missing:0,geometry_match:0,geometry_country_mismatch:0,outside_generalized_land:0,known_source_qa_issue:0};
const countries={},review=[];
for(const r of rows){
  const source=sourceChecks.get(r.id);
  const sourceStatus=!source?"source_record_missing":source.coordinates_match?"source_coordinates_match":"source_coordinates_differ";
  summary[sourceStatus]++;
  const located=locate(r.longitude,r.latitude);
  const geoStatus=located.includes(r.country_code)?"geometry_match":located.length?"geometry_country_mismatch":"outside_generalized_land";
  summary[geoStatus]++;
  const country=countries[r.country_code]||={total:0,geometry_match:0,geometry_country_mismatch:0,outside_generalized_land:0};
  country.total++;country[geoStatus]++;
  const knownQA=r.id===2262912;
  if(knownQA)summary.known_source_qa_issue++;
  if(sourceStatus!=="source_coordinates_match"||geoStatus!=="geometry_match"||knownQA){
    const exception={city_id:r.id,name:r.label?.en||r.label?.und||String(r.id),country_code:r.country_code,latitude:r.latitude,longitude:r.longitude,population:r.population,source_status:sourceStatus,geometry_status:geoStatus,polygon_codes:located,source};
    if(knownQA)exception.evidence=["https://qa.geonames.org/qa/2026-12-21/chkLocationCities.html","https://cm-sintra.pt/images/01-CMS2018/municipal/institucional/sobre_o_concelho/MapaFace1-2019-DTUR-PtGb.pdf"];
    review.push(exception);
  }
}
mkdirSync(out,{recursive:true});
writeFileSync(resolve(out,"summary.json"),JSON.stringify({scope:"Cross-check source coordinates against exported coordinates and generalized Natural Earth 1:10m territory polygons; not an authoritative location certification.",version:readFileSync(resolve(dataDir,"VERSION"),"utf8").trim(),geometry_sha256:expected,summary,countries},null,2)+"\n");
writeFileSync(resolve(out,"coordinate-review.json"),JSON.stringify(review,null,2)+"\n");
console.log(JSON.stringify(summary,null,2));console.log("Review directory:",out);

