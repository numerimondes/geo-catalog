// Screen-space kernel smoothing of the observed city records. The values
// represent relative intensity at the current view, not census population/km².
export function heatField(points, mode, view, cellSize = 10) {
  const {w,h,k,panX,panY}=view;
  const width=Math.max(1,Math.ceil(w/cellSize)),height=Math.max(1,Math.ceil(h/cellSize));
  const raw=new Float32Array(width*height);
  for(const p of points){
    const x=Math.floor((w/2+panX+p.city.longitude*k)/cellSize);
    const y=Math.floor((h/2+panY-p.city.latitude*k)/cellSize);
    if(x<0||x>=width||y<0||y>=height)continue;
    raw[y*width+x]+=mode==="population-heat"?(p.populationSum??Math.max(0,p.city.population||0)):(p.count??1);
  }
  const kernel=[1,4,6,4,1],temp=new Float32Array(raw.length),values=new Float32Array(raw.length);
  for(let y=0;y<height;y++)for(let x=0;x<width;x++)for(let i=-2;i<=2;i++)if(x+i>=0&&x+i<width)temp[y*width+x]+=raw[y*width+x+i]*kernel[i+2]/16;
  let max=0;
  for(let y=0;y<height;y++)for(let x=0;x<width;x++){
    let sum=0;for(let i=-2;i<=2;i++)if(y+i>=0&&y+i<height)sum+=temp[(y+i)*width+x]*kernel[i+2]/16;
    values[y*width+x]=sum;max=Math.max(max,sum);
  }
  return {width,height,values,max};
}
// Perceptually ordered, warm sequential palette; transparent at zero.
export function heatPixels(field) {
  const palette=[[42,64,140],[39,141,186],[74,191,157],[249,213,79],[215,58,35]];
  const pixels=new Uint8ClampedArray(field.values.length*4);
  for(let i=0;i<field.values.length;i++){
    const t=field.max?Math.log1p(field.values[i])/Math.log1p(field.max):0;
    if(!t)continue;
    const n=t*(palette.length-1),a=Math.floor(n),b=Math.min(a+1,palette.length-1),f=n-a;
    for(let c=0;c<3;c++)pixels[i*4+c]=Math.round(palette[a][c]*(1-f)+palette[b][c]*f);
    pixels[i*4+3]=Math.round(245*Math.pow(t,.7));
  }
  return pixels;
}
