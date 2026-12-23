import { marked } from '{{asset:assets/js/marked.mjs}}';
import DOMPurify from '{{asset:assets/js/dompurify.mjs}}';
import hljs from '{{asset:assets/js/highlight.mjs}}';
import { createSearch } from '{{asset:assets/js/search.mjs}}';
import { createDropdown } from '{{asset:assets/js/dropdown.mjs}}';
import { formatCallouts } from '{{asset:assets/js/callout.mjs}}';

const payload = JSON.parse(document.querySelector('#documentation-data').textContent);
const { repository, version, documents } = payload;
const repo = `https://github.com/${repository}`;
const $ = id => document.getElementById(id);
const article = $('article'), headings = $('headings'), nav = $('documents'), mobile = $('mobile');
const docs = new Map(documents.map(doc => [doc.id, doc]));
const byPath = new Map(documents.map(doc => [doc.path, doc]));
const groups = new Map();
let currentRoute, sequence = 0, controller, releases = [], tocObserver;
const store = {
  get(key, fallback = null) { try { return JSON.parse(localStorage.getItem(`geo-catalog:${key}`)) ?? fallback; } catch { return fallback; } },
  set(key, value) { try { localStorage.setItem(`geo-catalog:${key}`, JSON.stringify(value)); } catch {} },
};
const node = (tag, text, className) => { const el = document.createElement(tag); if (text !== undefined) el.textContent = text; if (className) el.className = className; return el; };
const copyIcon = '<svg viewBox="0 0 24 24" aria-hidden="true"><rect x="8" y="8" width="12" height="12" rx="1"/><path d="M16 8V4H4v12h4"/></svg>';
if (version) $('build-version').textContent = ` | ${version}`;

// True paths are backed by generated index.html files. The standalone file
// can also switch documents without navigating away from its own file URL.
const entryRoute=documents.find(doc=>doc.id===payload.entry)?.route||(payload.entry==='artifacts'?'artifacts':'');
const cleanURL=new URL(location.href);cleanURL.search='';cleanURL.hash='';
const rootURL=new URL(payload.rootRelative,cleanURL);
const physicalRoutes=payload.site && location.protocol!=='file:';
const routes=new Map(documents.map(doc=>[doc.route,doc.id]));routes.set('artifacts','artifacts');
function href(page) {
  if(!physicalRoutes)return cleanURL.href;
  const path=page==='artifacts'?'artifacts':(docs.get(page)?.route||'');
  return new URL(path?`${path}/`:'./',rootURL).href;
}
function readRoute() {
  let page=payload.entry||'readme';
  if(physicalRoutes){const path=location.pathname.slice(rootURL.pathname.length).replace(/index\.html$/,'').replace(/^\/+|\/+$/g,'');page=routes.get(path)||page;}
  const state=history.state;
  if(state&&(docs.has(state.page)||state.page==='artifacts')&&(!physicalRoutes||state.page===page))return {page:state.page,section:state.section||''};
  return {page,section:''};
}
function writeRoute(route,replace=false){
  try{history[replace?'replaceState':'pushState'](route,'',href(route.page));}catch{/* File URL navigation remains in this document. */}
}
function navigate(page, section = '', replace = false) {
  const route = {page, section};
  if (currentRoute) saveScroll(currentRoute);
  writeRoute(route, replace); render(route, false);
}
function routeLink(page, section, label) {
  const a = node('a', label); a.href = href(page, section); a.dataset.page = page; if(section) a.dataset.section = section; return a;
}
function scrollKey(route) { return `geo-scroll:${route.page}:${route.section}`; }
function savedScroll(route) { try { return Number(sessionStorage.getItem(scrollKey(route))) || 0; } catch { return 0; } }
function saveScroll(route) { try { sessionStorage.setItem(scrollKey(route), String(window.scrollY)); } catch {} }
window.addEventListener('pagehide', () => { if (currentRoute) saveScroll(currentRoute); });
window.addEventListener('popstate', () => render(readRoute(), true));
document.addEventListener('contextmenu',event=>{if(event.target.closest?.('img'))event.preventDefault();});
document.addEventListener('dragstart',event=>{if(event.target.closest?.('img'))event.preventDefault();});
document.addEventListener('click', event => {
  const a = event.target.closest?.('a[data-page]');
  if (!a || event.button !== 0 || event.ctrlKey || event.metaKey || event.shiftKey || event.altKey) return;
  event.preventDefault(); navigate(a.dataset.page, a.dataset.section || '');
});

// Store only the chosen appearance and public release metadata, never identity
// or authentication details. Theme selection is applied before the first paint.
const system = matchMedia('(prefers-color-scheme: dark)');
function applyTheme(appearance) {
  const theme = appearance === 'system' ? (system.matches ? 'dark':'light') : appearance;
  const root = document.documentElement; root.dataset.appearance = appearance; root.dataset.theme = theme;
  const button = $('theme'); button.title = `Appearance: ${appearance}`; button.setAttribute('aria-label',button.title);
  try { localStorage.setItem('geo-catalog:appearance', appearance); } catch {}
}
applyTheme(document.documentElement.dataset.appearance || 'system');
$('theme').addEventListener('click', () => {const modes=['system','light','dark'];applyTheme(modes[(modes.indexOf(document.documentElement.dataset.appearance)+1)%modes.length]);});
system.addEventListener('change', () => {if(document.documentElement.dataset.appearance==='system')applyTheme('system');});

function group(label, id = label) {
  const key = label || id;
  if (groups.has(key)) return groups.get(key);
  const container = node(label ? 'details' : 'section', undefined, label ? 'nav-group' : 'nav-group nav-standalone');
  if (label) {
    container.append(node('summary',label)); container.open = store.get(`group:${label}`,true);
    container.addEventListener('toggle',()=>store.set(`group:${label}`,container.open));
  }
  const list = node('div',undefined,'links'); container.append(list); nav.append(container);
  const result={container,list};groups.set(key,result);return result;
}
const mobileOptions=[];
const mobilePicker=createDropdown(mobile,{label:'Documentation page',placeholder:'Select a page',onChange:navigate});
function addDoc(doc) {
  const a=routeLink(doc.id,'',doc.label);group(doc.group,doc.id).list.append(a);mobileOptions.push({value:doc.id,label:doc.label,group:doc.group});
}
for (const doc of documents.filter(doc=>doc.id!=='awesome'&&doc.id!=='artifacts')) addDoc(doc);
const artifacts=routeLink('artifacts','','Artifacts');group('','artifacts').list.append(artifacts);mobileOptions.push({value:'artifacts',label:'Artifacts',group:''});
for (const doc of documents.filter(doc=>doc.id==='awesome')) addDoc(doc);
mobilePicker.setOptions(mobileOptions);
createSearch({documents,lexer:marked.lexer.bind(marked),slug,navigate:(page,section)=>navigate(page,page==='artifacts'?'guide:'+section:section)});
document.querySelector('.brand').href=href('readme');

async function copy(text) {
  try { if(navigator.clipboard?.writeText){await navigator.clipboard.writeText(text);return true;} }catch{}
  const field=node('textarea');field.value=text;field.setAttribute('readonly','');field.style.cssText='position:fixed;left:-9999px;top:0';document.body.append(field);field.select();
  let ok=false;try{ok=document.execCommand('copy');}catch{}field.remove();return ok;
}
function copyFeedback(button,text){copy(text).then(ok=>{const label=button.querySelector('span');if(!label)return;const original=label.textContent;label.textContent=ok?'Copied':'Unable to copy';setTimeout(()=>label.textContent=original,1200);});}
const copyButtons=[...document.querySelectorAll('[data-copy-markdown]')];
for(const button of copyButtons)button.addEventListener('click',()=>{const doc=docs.get(currentRoute?.page);if(doc)copyFeedback(button,doc.markdown);});
function slug(text){return text.toLowerCase().normalize('NFKD').replace(/[^\p{L}\p{N}\s-]/gu,'').trim().replace(/\s+/g,'-')||'section';}
function wrapTables(){for(const table of article.querySelectorAll('table')){const box=node('div',undefined,'table-scroll');table.before(box);box.append(table);}}
function formatCode(){
  for(const pre of article.querySelectorAll('pre')){
    const code=pre.querySelector('code');if(!code)continue;const text=code.textContent;
    const language=[...code.classList].find(c=>c.startsWith('language-'))?.slice(9)||'';
    if(language&&hljs.getLanguage(language))code.innerHTML=DOMPurify.sanitize(hljs.highlight(text,{language,ignoreIllegals:true}).value);
    else if(!language){const guess=hljs.highlightAuto(text,['bash','json','sql','rust','javascript','typescript','xml','yaml']);if(guess.relevance>2)code.innerHTML=DOMPurify.sanitize(guess.value);}
    code.classList.add('hljs');const frame=node('div',undefined,'code-frame'),toolbar=node('div',undefined,'code-toolbar'),body=node('div',undefined,'code-body');
    toolbar.append(node('span',language||'Text'));const button=node('button',undefined,'code-copy');button.type='button';button.innerHTML=copyIcon+'<span>Copy</span>';button.addEventListener('click',()=>copyFeedback(button,text));toolbar.append(button);
    const lines=node('span',text.replace(/\n$/,'').split('\n').map((_,i)=>i+1).join('\n'),'line-numbers');lines.setAttribute('aria-hidden','true');pre.before(frame);frame.append(toolbar,body);body.append(lines,pre);
  }
}
function showAwesome(){
  const entries=Array.isArray(payload.awesome)?payload.awesome:[];
  const list=node('div',undefined,'awesome-list');
  for(const entry of entries){
    const url=new URL(entry.url);if(url.protocol!=='https:')continue;
    const card=node('a',undefined,'awesome-card');card.href=url.href;
    const header=node('div',undefined,'awesome-card-header');
    const title=node('span',entry.name,'awesome-card-title');
    const icon=node('span',undefined,'awesome-card-icon');
    icon.innerHTML='<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M7 17 17 7M7 7h10v10"/></svg>';
    header.append(title,icon);
    card.append(header,node('span',entry.type,'awesome-type'),node('p',entry.description));
    list.append(card);
  }
  article.append(list);
}
function buildToc(page){
  const seen=new Set();headings.replaceChildren();tocObserver?.disconnect();const anchors=new Map();
  for(const h of article.querySelectorAll('h2,h3,h4')){const base=slug(h.textContent);let id=base,n=2;while(seen.has(id))id=`${base}-${n++}`;seen.add(id);h.id=id;
    if(h.tagName==='H4')continue;const a=page==='artifacts'?node('a',h.textContent):routeLink(page,id,h.textContent);
    if(page==='artifacts'){
      // The release selector owns the route state; section navigation must not change its selected tag.
      a.href=href(page);a.addEventListener('click',event=>{event.preventDefault();h.scrollIntoView({block:'start'});});
    }
    if(h.tagName==='H3')a.className='sub';headings.append(a);anchors.set(h,a);}
  tocObserver=new IntersectionObserver(entries=>{for(const e of entries)if(e.isIntersecting){for(const a of anchors.values())a.classList.remove('current');anchors.get(e.target)?.classList.add('current');}},{rootMargin:'-80px 0px -65% 0px'});for(const h of anchors.keys())tocObserver.observe(h);
}
function decorate(doc){
  for(const frame of article.querySelectorAll('.founder-portrait')){
    const image=frame.querySelector('img');if(!image)continue;
    // Keep the point beneath the pointer fixed while magnifying the photograph.
    function track(event){
      const rect=frame.getBoundingClientRect();
      const x=Math.max(0,Math.min(100,(event.clientX-rect.left)/rect.width*100));
      const y=Math.max(0,Math.min(100,(event.clientY-rect.top)/rect.height*100));
      image.style.transformOrigin=x+'% '+y+'%';
    }
    frame.addEventListener('pointerenter',event=>{if(event.pointerType!=='touch')track(event);});
    frame.addEventListener('pointermove',event=>{if(event.pointerType!=='touch')track(event);});
    frame.tabIndex=0;frame.setAttribute('role','button');frame.setAttribute('aria-label','Zoom portrait');frame.setAttribute('aria-pressed','false');
    function toggleZoom(){const zoomed=frame.classList.toggle('is-zoomed');frame.setAttribute('aria-pressed',String(zoomed));}
    frame.addEventListener('click',event=>{if(event.pointerType==='touch'||matchMedia('(hover:none)').matches){track(event);toggleZoom();}});
    frame.addEventListener('keydown',event=>{if(event.key==='Enter'||event.key===' '){event.preventDefault();image.style.transformOrigin='50% 50%';toggleZoom();}});
  }
  formatCallouts(article);
  buildToc(doc.id);
  wrapTables();formatCode();if(doc.id==='awesome')showAwesome();
  for(const img of article.querySelectorAll('img[src]')){
    img.draggable=false;
    const raw=img.getAttribute('src');if(/^[a-z]+:|^\/\//i.test(raw))continue;
    const path=decodeURIComponent(new URL(raw,`https://repository.invalid/${doc.path}`).pathname.slice(1));
    if(payload.images[path])img.src=payload.images[path];
  }
  // Resolve relative references from the source file, not the HTML destination.
  for(const a of article.querySelectorAll('a[href]')){
    const link=a.getAttribute('href');if(link.startsWith('#')){a.href=href(doc.id,link.slice(1));a.dataset.page=doc.id;a.dataset.section=link.slice(1);continue;}
    if(/^[a-z]+:|^\/\//i.test(link))continue;
    const target=new URL(link,`https://repository.invalid/${doc.path}`);const path=decodeURIComponent(target.pathname.slice(1));const linked=byPath.get(path);
    if(linked){a.href=href(linked.id,target.hash.slice(1));a.dataset.page=linked.id;if(target.hash)a.dataset.section=target.hash.slice(1);continue;}
    a.href=`${repo}/blob/${version||'main'}/${path.split('/').map(encodeURIComponent).join('/')}${target.hash}`;
  }
}
function bytes(n){if(!Number.isFinite(n))return '—';const units=['B','KB','MB','GB'];let i=0;while(n>=1024&&i<units.length-1){n/=1024;i++;}return `${i?n.toFixed(n>=10?1:2):n} ${units[i]}`;}
function validReleaseURL(value){try{const url=new URL(value);return url.protocol==='https:'&&url.hostname==='github.com'&&url.pathname.startsWith(`/${repository}/releases/`)?url.href:null;}catch{return null;}}
function assetList(output,selected){
  output.replaceChildren();const release=releases.find(r=>r.tag_name===selected);if(!release)return;
  const assets=Array.isArray(release.assets)?release.assets:[];const meta=node('p',`Published ${release.published_at?.slice(0,10)||'—'} · ${assets.length} assets`,'release-meta');
  const url=validReleaseURL(release.html_url);if(url){const a=node('a','View release ↗');a.href=url;meta.append(' · ',a);}output.append(meta);
  if(!assets.length){output.append(node('p','No files for this release.','message'));return;}
  const table=node('table'),head=node('thead'),row=node('tr');for(const name of ['Artifact','Size',''])row.append(node('th',name));head.append(row);table.append(head);const tbody=node('tbody');
  for(const asset of assets){const tr=node('tr'),name=node('td'),size=node('td',bytes(asset.size),'asset-size'),download=node('td',undefined,'asset-download');name.append(node('span',asset.name,'asset-name'));if(asset.digest)name.append(node('code',asset.digest,'asset-digest'));const url=validReleaseURL(asset.browser_download_url);if(url){const a=node('a','Download');a.href=url;download.append(a);}tr.append(name,size,download);tbody.append(tr);}
  table.append(tbody);const box=node('div',undefined,'table-scroll');box.append(table);output.append(box);
}
function artifactTabs(guide){
  const tabs=node('div',undefined,'artifact-tabs');tabs.setAttribute('role','tablist');tabs.setAttribute('aria-label','Artifacts');
  for(const [id,label,isGuide] of [['release-assets','Release assets',false],['how-it-works','How it works',true]]){
    const tab=node('button',label,'artifact-tab');tab.type='button';tab.id=id+'-tab';tab.setAttribute('role','tab');tab.setAttribute('aria-selected',String(guide===isGuide));tab.setAttribute('aria-controls','artifact-panel');
    tab.addEventListener('click',()=>navigate('artifacts',isGuide?'guide:':store.get('release-version','')));
    tabs.append(tab);
  }
  tabs.addEventListener('keydown',event=>{if(event.key==='ArrowLeft'||event.key==='ArrowRight'){event.preventDefault();const next=[...tabs.children].find(tab=>tab.getAttribute('aria-selected')==='false');next?.click();document.getElementById(next?.id)?.focus();}});
  return tabs;
}
async function showArtifacts(request, requestedTag){
  const doc=docs.get('artifacts'),guide=requestedTag?.startsWith('guide:')||false;
  const panel=node('div',undefined,'artifact-panel');panel.id='artifact-panel';panel.setAttribute('role','tabpanel');panel.setAttribute('aria-labelledby',guide?'how-it-works-tab':'release-assets-tab');
  article.replaceChildren(node('h1','Artifacts'),artifactTabs(guide),panel);
  if(guide){
    panel.innerHTML=DOMPurify.sanitize(marked.parse(doc.markdown),{USE_PROFILES:{html:true}});
    panel.querySelector('h1')?.remove();
    decorate(doc);return;
  }
  panel.append(node('p','Browse and download verified files from published Geo Catalog releases.'));
  const toolbar=node('div',undefined,'release-bar'),select=node('div',undefined,'release-picker');select.id='release-picker';
  const refresh=node('button','Refresh','button');refresh.type='button';const status=node('p','Fetching live from GitHub…','release-meta'),output=node('div');toolbar.append(select,refresh);panel.append(node('h2','Available releases'),toolbar,status,node('h2','Release assets'),output);
  buildToc('artifacts');
  let choice=requestedTag||store.get('release-version','');
  const picker=createDropdown(select,{label:'Release version',placeholder:'Loading releases…',onChange:value=>{choice=value;store.set('release-version',choice);currentRoute={page:'artifacts',section:choice};writeRoute(currentRoute,true);assetList(output,choice);}});picker.setDisabled(true);
  function apply(list){releases=list;picker.setOptions(releases.map(r=>({value:r.tag_name,label:r.tag_name+(r.prerelease?' (prerelease)':'')})));if(!releases.length){picker.setDisabled(true);output.replaceChildren(node('p','No published releases.','message'));return;}picker.setDisabled(false);choice=releases.some(r=>r.tag_name===choice)?choice:releases[0].tag_name;picker.setValue(choice);assetList(output,choice);}
  const cached=store.get('releases');if(cached&&Array.isArray(cached.items)){apply(cached.items);status.textContent=`Cached release list · ${new Date(cached.checkedAt).toLocaleString()} · refreshing…`;}
  refresh.addEventListener('click',()=>render({page:'artifacts',section:choice},false,true));
  try{
    controller=new AbortController();const result=[];
    for(let page=1;;page++){
      const response=await fetch(`https://api.github.com/repos/${repository}/releases?per_page=100&page=${page}`,{credentials:'omit',cache:'no-store',signal:controller.signal,headers:{Accept:'application/vnd.github+json'}});
      if(!response.ok)throw Error(`GitHub HTTP ${response.status}`);const batch=await response.json();if(!Array.isArray(batch))throw Error('Invalid response');result.push(...batch.filter(r=>!r.draft&&typeof r.tag_name==='string'));if(batch.length<100)break;
    }
    if(request!==sequence)return;store.set('releases',{items:result,checkedAt:Date.now()});apply(result);status.textContent='Live release data · refreshed just now';
  }catch(error){if(request!==sequence||error.name==='AbortError')return;status.textContent=cached?'GitHub unavailable · cached results shown.':`GitHub unavailable (${error.message}).`;if(!cached){const a=node('a','Open GitHub releases ↗');a.href=`${repo}/releases`;output.append(a);}}
}
async function render(route,restore=false,refresh=false){
  const {page,section}=route,request=++sequence;const previous=currentRoute;currentRoute=route;controller?.abort();
  const doc=docs.get(page);for(const a of nav.querySelectorAll('a')){if(a.dataset.page===page){a.setAttribute('aria-current','page');const details=a.closest('details');if(details)details.open=true;}else a.removeAttribute('aria-current');}
  mobilePicker.setValue(page);mobilePicker.close();$('current').textContent=doc?.label||'Artifacts';document.title=`${$('current').textContent} · Geo Catalog`;for(const button of copyButtons)button.hidden=!doc||(page==='artifacts'&&!section?.startsWith('guide:'));
  if(page===previous?.page&&doc&&page!=='artifacts'&&!refresh){if(section)document.getElementById(section)?.scrollIntoView({block:'start'});else if(!restore)window.scrollTo(0,0);return;}
  headings.replaceChildren();article.setAttribute('aria-busy','true');
  if(page==='artifacts')void showArtifacts(request,section);else{article.innerHTML=DOMPurify.sanitize(marked.parse(doc.markdown),{USE_PROFILES:{html:true}});decorate(doc);}
  article.setAttribute('aria-busy','false');
  if(document.documentElement.classList.contains('booting')){try{await document.fonts.ready;}catch{}await new Promise(requestAnimationFrame);}
  if(request!==sequence)return;
  if(section&&page!=='artifacts')document.getElementById(section)?.scrollIntoView({block:'start'});
  else if(page==='artifacts'&&section?.startsWith('guide:')&&section.length>6)document.getElementById(section.slice(6))?.scrollIntoView({block:'start'});
  else window.scrollTo(0,restore?savedScroll(route):0);
  document.documentElement.classList.remove('booting');
}
const initial=readRoute();writeRoute(initial,true);render(initial,true);
function updateMetrics(){const t=performance.getEntriesByType('navigation')[0];if(!t)return;$('metrics').textContent=`TTFB: ${Math.round(t.responseStart)} ms | DOM: ${Math.round(t.domContentLoadedEventEnd)} ms | Load: ${Math.round(t.loadEventEnd)} ms`;}
if(document.readyState==='complete')updateMetrics();else window.addEventListener('load',()=>setTimeout(updateMetrics,0),{once:true});
