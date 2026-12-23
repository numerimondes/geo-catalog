// Natural Earth v5.1.1 compressed fallback for snapshots predating the cartographic datasets.
export async function loadCartographyFallback(){
  const response=await fetch("{{asset:assets/geo/natural-earth-v5.1.1.json.gz}}");
  const stream=response.body.pipeThrough(new DecompressionStream("gzip"));
  return new Response(stream).json();
}
export function buildTerritoryIndex(features) {
  const entries=[];
  for (const feature of features) {
    const code=feature.country_code;
    if(!code)continue;
    const geometry=feature.geometry;
    const polygons=geometry.type==="Polygon"?[geometry.coordinates]:geometry.coordinates;
    for(const rings of polygons){
      if(!rings.length)continue;
      let west=180,east=-180,south=90,north=-90;
      for(const [x,y] of rings[0]){west=Math.min(west,x);east=Math.max(east,x);south=Math.min(south,y);north=Math.max(north,y);}
      entries.push({code,rings,west,east,south,north});
    }
  }
  // Prefer the most specific overlapping marine polygon over its parent ocean.
  entries.sort((a,b)=>(a.east-a.west)*(a.north-a.south)-(b.east-b.west)*(b.north-b.south));
  function inRing(x,y,ring){
    let inside=false;
    for(let i=0,j=ring.length-1;i<ring.length;j=i++){
      const [a,b]=ring[i],[c,d]=ring[j];
      if((b>y)!==(d>y)&&x<(c-a)*(y-b)/(d-b)+a)inside=!inside;
    }
    return inside;
  }
  return {
    at(x,y){
      for(const p of entries)if(x>=p.west&&x<=p.east&&y>=p.south&&y<=p.north&&inRing(x,y,p.rings[0])&&!p.rings.slice(1).some(r=>inRing(x,y,r)))return p.code;
      return "";
    },
    rings(code){return entries.filter(p=>p.code===code).flatMap(p=>p.rings);}
  };
}

