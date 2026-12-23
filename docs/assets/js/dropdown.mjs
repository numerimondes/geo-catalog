// An accessible, dependency-free dropdown shared by page and release selectors.
export function createDropdown(root, { label, placeholder, onChange, multiple = false, searchable = false }) {
  const button = document.createElement("button");
  button.type = "button";
  button.className = "dropdown-trigger control";
  button.setAttribute("aria-label", label);
  button.setAttribute("aria-expanded", "false");
  const caption = document.createElement("span");
  const chevron = document.createElement("span");
  chevron.innerHTML =
    '<svg viewBox="0 0 24 24" aria-hidden="true"><path d="m6 9 6 6 6-6"/></svg>';
  button.append(caption, chevron);
  const menu = document.createElement("div");
  menu.className = "dropdown-menu";
  menu.hidden = true;
  menu.id = root.id + "-options";
  menu.setAttribute("role", "listbox");
  menu.setAttribute("aria-label", label);
  if (multiple) menu.setAttribute("aria-multiselectable", "true");
  button.setAttribute("aria-haspopup", "listbox");
  button.setAttribute("aria-controls", menu.id);
  root.replaceChildren(button, menu);
  root.classList.add("dropdown");
  let options = [],
    value = multiple ? [] : "",
    disabled = false;
  function close(restore = false) {
    menu.hidden = true;
    button.setAttribute("aria-expanded", "false");
    if (restore) button.focus();
  }
  function setValue(next) {
    value = multiple ? [...next] : next;
    caption.textContent = multiple ? (value.length > 1 ? value.length + " selected" : options.find(o=>o.value===value[0])?.label || placeholder) : options.find(o=>o.value===value)?.label || placeholder;
    for (const item of menu.querySelectorAll("[role=option]"))
      item.setAttribute("aria-selected", String(multiple ? value.includes(item.dataset.value) : item.dataset.value === value));
  }
  function open() {
    if (disabled) return;
    menu.hidden = false;
    button.setAttribute("aria-expanded", "true");
    if (searchable) { search.value=""; renderOptions(); search.focus(); return; }
    (
      menu.querySelector("[aria-selected=true]") ||
      menu.querySelector("[role=option]")
    )?.focus();
  }
  const search=document.createElement("input");
  search.type="search";search.className="control dropdown-search";search.placeholder="Search "+label.toLowerCase();search.setAttribute("aria-label",search.placeholder);
  // Keep the search field mounted while filtering options: replacing it
  // during keystrokes breaks composition and focus in some browsers.
  const optionList=document.createElement("div");
  optionList.className="dropdown-options";
  search.addEventListener("input",renderOptions);
  if(searchable)menu.append(search);
  if(multiple){
    const clear=document.createElement("button");clear.type="button";
    clear.className="dropdown-option";clear.textContent="Clear selection";
    clear.addEventListener("click",()=>{setValue([]);onChange([]);});
    menu.append(clear);
  }
  menu.append(optionList);
  function setOptions(next){ options=next;renderOptions(); }
  function renderOptions() {
    optionList.replaceChildren();
    let group;
    const text=search.value.trim().toLowerCase();
    let matches=options.filter(o=>!text||o.label.toLowerCase().includes(text)||String(o.value).toLowerCase().includes(text));
    if(searchable)matches=[...matches.filter(o=>multiple&&value.includes(o.value)),...matches.filter(o=>!multiple||!value.includes(o.value))].slice(0,80);
    for (const option of matches) {
      if (option.group && option.group !== group) {
        const title = document.createElement("div");
        title.className = "dropdown-group";
        title.textContent = option.group;
        optionList.append(title);
      }
      group = option.group;
      const item = document.createElement("button");
      item.type = "button";
      item.className = "dropdown-option";
      item.dataset.value = option.value;
      item.setAttribute("role", "option");
      if(multiple){
        item.classList.add("dropdown-multiple-option");
        const text=document.createElement("span");text.textContent=option.label;
        const check=document.createElement("span");check.className="dropdown-check";
        check.innerHTML='<svg viewBox="0 0 16 16" aria-hidden="true" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="m3.5 8 3 3 6-6"/></svg>';
        item.append(text,check);
      }else item.textContent=option.label;
      item.addEventListener("click", () => {
        if(multiple){setValue(value.includes(option.value)?value.filter(v=>v!==option.value):[...value,option.value]);onChange([...value]);}
        else {setValue(option.value);close(true);onChange(option.value);}
      });
      optionList.append(item);
    }
    setValue(value);

  }
  function setDisabled(next) {
    disabled = next;
    button.disabled = next;
    if (next) close();
  }
  button.addEventListener("click", () => (menu.hidden ? open() : close()));
  button.addEventListener("keydown", (e) => {
    if (e.key === "ArrowDown" || e.key === "ArrowUp") {
      e.preventDefault();
      open();
    }
  });
  menu.addEventListener("keydown", (e) => {
    const items = [...menu.querySelectorAll("[role=option]")],
      i = items.indexOf(document.activeElement);
    if (e.key === "Escape") {
      e.preventDefault();
      e.stopPropagation();close(true);
    } else if (e.key === "Tab" && !multiple) {
      close();
    } else if (["ArrowDown", "ArrowUp", "Home", "End"].includes(e.key)) {
      e.preventDefault();
      const n =
        e.key === "Home"
          ? 0
          : e.key === "End"
            ? items.length - 1
            : Math.max(
                0,
                Math.min(
                  items.length - 1,
                  i + (e.key === "ArrowDown" ? 1 : -1),
                ),
              );
      items[n]?.focus();
    }
  });
  // Use the document's pointer event only while the menu is open.
  document.addEventListener("pointerdown", (e) => {
    if (!root.isConnected) return;
    if (!menu.hidden && !root.contains(e.target)) close();
  });
  setValue(value);
  return { setOptions, setValue, setDisabled, close };
}
