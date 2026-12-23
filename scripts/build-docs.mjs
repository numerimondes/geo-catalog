// Build one portable documentation document from the numbered Markdown tree.
// All Markdown, fonts, logos and browser modules are embedded; only the optional
// artifacts browser talks to GitHub at runtime. The template remains the source.
import { readFile, readdir, mkdir, writeFile, rename } from 'node:fs/promises';
import { resolve, dirname, relative, sep } from 'node:path';
import { fileURLToPath } from 'node:url';
import { spawnSync } from 'node:child_process';

const root = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const docsRoot = resolve(root, 'docs/content');
const siteRoot = resolve(root, '.github/pages/src');
let out = null;
let version = '';
let site = true;
for (let i=2;i<process.argv.length;i++) {
  const arg=process.argv[i];
  if (arg==='--out' && process.argv[i+1]) {out=resolve(root,process.argv[++i]);site=false;}
  else if (arg==='--tag' && process.argv[i+1]) version=process.argv[++i];
  else throw Error(`Unknown or incomplete argument: ${arg}`);
}
if(version && !/^v(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)$/.test(version)) throw Error('Expected a semantic release tag');
if(!version){const tag=spawnSync('git',['describe','--tags','--exact-match','HEAD'],{cwd:root,encoding:'utf8'});if(tag.status===0&&/^v\d+\.\d+\.\d+$/.test(tag.stdout.trim()))version=tag.stdout.trim();}
function order(a,b){return a.name.localeCompare(b.name,'en',{numeric:true});}
function heading(text,fallback){return text.match(/^#\s+(.+)$/m)?.[1].trim()||fallback;}
function relativePath(path){return relative(root,path).split(sep).join('/');}
function title(name){return name.replace(/^\d+[-_. ]+/,'').replace(/[-_]/g,' ').replace(/\b\w/g,c=>c.toUpperCase());}
const documents=[];
const readme=await readFile(resolve(root,'README.md'),'utf8');
documents.push({id:'readme',route:'',path:'README.md',label:'Overview',group:'',markdown:readme});
const ids=new Set(['readme']);
async function walk(dir,group='',segments=[]){
  const entries=(await readdir(dir,{withFileTypes:true})).sort(order);
  for(const entry of entries){const path=resolve(dir,entry.name);if(entry.isDirectory()){if(!/^\d+-/.test(entry.name))throw Error(`Unnumbered documentation group: ${relativePath(path)}`);await walk(path,group?`${group} / ${title(entry.name)}`:title(entry.name),[...segments,entry.name.replace(/^\d+-/,'')]);continue;}
    if(!entry.isFile()||!entry.name.endsWith('.en.md'))continue;
    if(!/^\d+-/.test(entry.name))throw Error(`Unnumbered document: ${relativePath(path)}`);
    const id=entry.name.replace(/^\d+-/,'').replace(/\.en\.md$/,'');if(!/^[a-z0-9][a-z0-9-]*$/.test(id))throw Error(`Invalid document route: ${id}`);if(ids.has(id))throw Error(`Duplicate document id: ${id}`);ids.add(id);
    const markdown=await readFile(path,'utf8');const route=[...segments.filter(segment=>segment!=='references'),id].join('/');documents.push({id,route,path:relativePath(path),label:heading(markdown,title(id)),group,markdown});
  }
}
await walk(docsRoot);
const awesome=JSON.parse(await readFile(resolve(root,'docs/awesome.json'),'utf8'));
if(!Array.isArray(awesome)||awesome.some(entry=>!entry.name||!entry.type||!entry.description||!entry.url?.startsWith('https://')))throw Error('Invalid docs/awesome.json');
const payload={repository:'numerimondes/geo-catalog',version,documents,images:{},awesome};
// The template DSL deliberately has only three directives. Includes are text,
// assets are data URLs, and documents is the generated safe JSON payload.
const sourceRoot=resolve(root,'docs');
const mimeTypes={'.mjs':'text/javascript','.js':'text/javascript','.css':'text/css','.woff2':'font/woff2','.ttf':'font/ttf','.png':'image/png','.jpg':'image/jpeg','.jpeg':'image/jpeg','.webp':'image/webp','.svg':'image/svg+xml'};
async function dataUrl(file){const mime=mimeTypes[file.slice(file.lastIndexOf('.') )];if(!mime)throw Error(`Unsupported embedded asset: ${file}`);return `data:${mime};base64,${(await readFile(file)).toString('base64')}`;}
// Embed only images actually referenced by Markdown, keeping the source links relative.
for(const doc of documents){for(const m of doc.markdown.matchAll(/!\[[^\]]*\]\(([^)\s]+)\)|<img[^>]+src=["']([^"']+)["']/gi)){const src=m[1]||m[2];if(/^[a-z]+:|^\/\//i.test(src))continue;const path=resolve(root,dirname(doc.path),src);if(!path.startsWith(resolve(sourceRoot,'assets/img')+sep))continue;payload.images[relativePath(path)]=await dataUrl(path);}}
let serialized='';
function sourcePath(name){const file=resolve(sourceRoot,name);if(!file.startsWith(sourceRoot+sep))throw Error(`Include outside docs: ${name}`);return file;}
async function expand(text,stack=[]){
  const pattern=/\{\{(include|asset):([^{}]+)\}\}|\{\{documents\}\}/g;
  let output='',offset=0;
  for(const match of text.matchAll(pattern)){
    output+=text.slice(offset,match.index);offset=match.index+match[0].length;
    if(match[0]==='{{documents}}'){output+=serialized;continue;}
    const [,kind,name]=match,file=sourcePath(name);
    if(kind==='include'){if(stack.includes(file))throw Error(`Circular include: ${name}`);output+=await expand(await readFile(file,'utf8'),[...stack,file]);}
    else {output+=await dataUrl(file);}
  }
  return output+text.slice(offset);
}
const template=resolve(root,'docs/template/index.html');
const source=await readFile(template,'utf8');
const routes=[{id:'readme',route:''},...documents.filter(doc=>doc.route)];
// The website is generated only inside the dedicated GitHub Pages web root.
// Release builds can request a single portable file with --out.
const entries=site?routes.map(entry=>({...entry,target:resolve(siteRoot,entry.route,'index.html'),web:true})):[{...routes[0],target:out,web:false}];
for(const entry of entries){
  const target=entry.target;
  serialized=JSON.stringify({...payload,entry:entry.id,rootRelative:entry.web&&entry.route?'../'.repeat(entry.route.split('/').length):'./',site:entry.web}).replace(/[<>&]/g,ch=>`\\u${ch.charCodeAt(0).toString(16).padStart(4,'0')}`);
  const html=await expand(source,[template]);
  await mkdir(dirname(target),{recursive:true});const temp=`${target}.${process.pid}.tmp`;await writeFile(temp,html);await rename(temp,target);
  console.log(`[OK] ${entry.route||'/'} → ${relativePath(target)} (${Buffer.byteLength(html)} bytes)`);
}
// Publish the machine-readable guide beside the website, not at repository root.
if(site){
  const ref=version||'main';
  const releaseBase='https://github.com/'+payload.repository+'/releases/'+(version?'download/'+version:'latest/download');
  const rawBase='https://raw.githubusercontent.com/'+payload.repository+'/'+ref+'/';
  const links=documents.map(doc=>'- ['+doc.label+']('+rawBase+doc.path.split('/').map(encodeURIComponent).join('/')+'): '+(doc.group||'Overview and additional information')+'.').join('\n');
  const llms=(await readFile(resolve(docsRoot,'llms.txt'),'utf8'))
    .replaceAll('{{documentation_version}}',version||'development preview; use a published release for production')
    .replaceAll('{{release_base}}',releaseBase)
    .replace('{{document_links}}',links);
  await writeFile(resolve(siteRoot,'llms.txt'),llms);
  console.log('[OK] llms.txt → '+relativePath(resolve(siteRoot,'llms.txt')));
}
console.log(`[OK] Documentation: ${documents.length} Markdown pages and ${entries.length} standalone HTML files.`);
