// An accessible, dependency-free dropdown shared by page and release selectors.
export function createDropdown(root, {label, placeholder, onChange}) {
  const button=document.createElement('button');
  button.type='button';button.className='dropdown-trigger control';
  button.setAttribute('aria-label',label);button.setAttribute('aria-expanded','false');
  const caption=document.createElement('span');
  const chevron=document.createElement('span');chevron.innerHTML='<svg viewBox="0 0 24 24" aria-hidden="true"><path d="m6 9 6 6 6-6"/></svg>';
  button.append(caption,chevron);
  const menu=document.createElement('div');menu.className='dropdown-menu';menu.hidden=true;
  menu.id=root.id+'-options';menu.setAttribute('role','listbox');menu.setAttribute('aria-label',label);
  button.setAttribute('aria-haspopup','listbox');button.setAttribute('aria-controls',menu.id);
  root.replaceChildren(button,menu);root.classList.add('dropdown');
  let options=[],value='',disabled=false;
  function close(restore=false){menu.hidden=true;button.setAttribute('aria-expanded','false');if(restore)button.focus();}
  function setValue(next){value=next;caption.textContent=options.find(o=>o.value===value)?.label||placeholder;for(const item of menu.querySelectorAll('[role=option]'))item.setAttribute('aria-selected',String(item.dataset.value===value));}
  function open(){if(disabled)return;menu.hidden=false;button.setAttribute('aria-expanded','true');(menu.querySelector('[aria-selected=true]')||menu.querySelector('[role=option]'))?.focus();}
  function setOptions(next){options=next;menu.replaceChildren();let group;
    for(const option of options){
      if(option.group&&option.group!==group){const title=document.createElement('div');title.className='dropdown-group';title.textContent=option.group;menu.append(title);}group=option.group;
      const item=document.createElement('button');item.type='button';item.className='dropdown-option';item.dataset.value=option.value;item.setAttribute('role','option');item.textContent=option.label;
      item.addEventListener('click',()=>{setValue(option.value);close(true);onChange(option.value);});
      menu.append(item);
    }
    setValue(value);
  }
  function setDisabled(next){disabled=next;button.disabled=next;if(next)close();}
  button.addEventListener('click',()=>menu.hidden?open():close());
  button.addEventListener('keydown',e=>{if(e.key==='ArrowDown'||e.key==='ArrowUp'){e.preventDefault();open();}});
  menu.addEventListener('keydown',e=>{const items=[...menu.querySelectorAll('[role=option]')],i=items.indexOf(document.activeElement);
    if(e.key==='Escape'){e.preventDefault();close(true);}
    else if(e.key==='Tab'){close();}
    else if(['ArrowDown','ArrowUp','Home','End'].includes(e.key)){e.preventDefault();const n=e.key==='Home'?0:e.key==='End'?items.length-1:Math.max(0,Math.min(items.length-1,i+(e.key==='ArrowDown'?1:-1)));items[n]?.focus();}
  });
  // Use the document's pointer event only while the menu is open.
  document.addEventListener('pointerdown',e=>{if(!root.isConnected)return;if(!menu.hidden&&!root.contains(e.target))close();});
  setValue('');
  return {setOptions,setValue,setDisabled,close};
}
