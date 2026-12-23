// Spatial index: aggregate points at low zoom and use exact geographic
// buckets for hover and high-zoom rendering; never scan all cities on hover.
export function buildSpatialIndex(entries) {
  const grids = new Map();
  function grid(step) {
    if (grids.has(step)) return grids.get(step);
    const buckets = new Map();
    for (const entry of entries) {
      const {city,mask}=entry;
      const x=Math.floor(city.longitude/step),y=Math.floor(city.latitude/step);
      const key=x+":"+y;
      let bucket=buckets.get(key);
      if (!bucket) {
        bucket={x,y,city,mask,count:0,populationSum:0,entries:step===0.25?[]:null};
        buckets.set(key,bucket);
      }
      if ((city.population||0)>(bucket.city.population||0)) bucket.city=city;
      bucket.mask|=mask;
      bucket.count++;bucket.populationSum+=Math.max(0,city.population||0);
      if (bucket.entries) bucket.entries.push(entry);
    }
    grids.set(step,buckets);
    return buckets;
  }
  function visit(bounds,step,fn) {
    const buckets=grid(step);
    const x0=Math.floor(bounds.west/step),x1=Math.floor(bounds.east/step);
    const y0=Math.floor(bounds.south/step),y1=Math.floor(bounds.north/step);
    if ((x1-x0+1)*(y1-y0+1)>buckets.size*2) {
      for(const b of buckets.values()) if(b.x>=x0&&b.x<=x1&&b.y>=y0&&b.y<=y1) fn(b);
    } else {
      for(let y=y0;y<=y1;y++) for(let x=x0;x<=x1;x++) {
        const b=buckets.get(x+":"+y);if(b)fn(b);
      }
    }
  }
  return {
    points(bounds,scale) {
      const step=scale<1.1?4:scale<4?1:0.25;
      const exact=scale>=14;
      const result=[];
      visit(bounds,step,b=>{
        if(exact) result.push(...b.entries);
        else result.push(b);
      });
      return result;
    },
    nearest(longitude,latitude,radius) {
      let best=null,distance=radius*radius;
      visit({west:longitude-radius,east:longitude+radius,south:latitude-radius,north:latitude+radius},0.25,b=>{
        for(const entry of b.entries) {
          const d=(entry.city.longitude-longitude)**2+(entry.city.latitude-latitude)**2;
          if(d<distance){distance=d;best=entry.city;}
        }
      });
      return best;
    },
  };
}
