// Opt-in LaTeX Markdown extension, using the standalone KaTeX renderer.
// Delimiters inside fenced or inline code remain literal; a dollar sign used
// for currency is not treated as math unless it has a valid closing delimiter.
function safe(value) {
  return value.replace(/[&<>"']/g, ch => ({"&":"&amp;","<":"&lt;",">":"&gt;",'"':"&quot;","'":"&#39;"}[ch]));
}
function markup(token,display) {
  const tag=display?"div":"span";
  return "<"+tag+' class="math-equation '+(display?"math-display":"math-inline")+'" data-tex="'+safe(encodeURIComponent(token.text))+'">'+safe(token.text)+"</"+tag+">";
}
export function configureMath(marked) {
  marked.use({extensions:[
    {
      name:"blockMath", level:"block",
      start(src){const m=src.match(/^ {0,3}\$\$/m);return m?.index;},
      tokenizer(src){
        const match=src.match(/^ {0,3}\$\$[ \t]*(?:\r?\n)?([\s\S]+?)\$\$[ \t]*(?:\r?\n|$)/);
        if(match) return {type:"blockMath",raw:match[0],text:match[1].trim()};
      },
      renderer(token){return markup(token,true);},
    },
    {
      name:"inlineMath", level:"inline",
      start(src){const n=src.indexOf("$");return n<0?undefined:n;},
      tokenizer(src){
        const match=src.match(/^\$(?!\$|\s)((?:\\.|[^\\$\n])+?)(?<!\s)\$(?![\d$])/);
        if(match)return {type:"inlineMath",raw:match[0],text:match[1]};
      },
      renderer(token){return markup(token,false);},
    },
  ]});
}
let rendererPromise;
export async function renderMath(container) {
  const equations=[...container.querySelectorAll(".math-equation[data-tex]")];
  if(!equations.length)return;
  rendererPromise ||= import("{{asset:assets/js/katex.mjs}}");
  const {default:katex}=await rendererPromise;
  for(const equation of equations){
    if(!equation.isConnected)continue;
    const tex=decodeURIComponent(equation.dataset.tex);
    katex.render(tex,equation,{displayMode:equation.classList.contains("math-display"),throwOnError:false,trust:false,strict:"warn",output:"htmlAndMathml"});
  }
}
