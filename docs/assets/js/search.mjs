// A genuine offline section index, assembled from the same Markdown tokens as
// the reader. No server, external search API or unrelated navigation filtering.
export function createSearch({
  documents,
  lexer,
  slug,
  navigate,
  additionalItems = [],
}) {
  const dialog = document.getElementById("search-dialog"),
    input = document.getElementById("search-input"),
    results = document.getElementById("search-results"),
    status = document.getElementById("search-status"),
    trigger = document.getElementById("search-trigger");
  const normalize = (text) =>
    text.normalize("NFKD").replace(/\p{M}/gu, "").toLowerCase();
  const index = [];
  for (const doc of documents) {
    const seen = new Set();
    let item = {
      id: doc.id,
      section: "",
      title: doc.label,
      page: doc.label,
      body: "",
    };
    index.push(item);
    for (const token of lexer(doc.markdown)) {
      if (token.type === "heading" && token.depth >= 2 && token.depth <= 6) {
        const base = slug(token.text);
        let section = base,
          n = 2;
        while (seen.has(section)) section = `${base}-${n++}`;
        seen.add(section);
        item = {
          id: doc.id,
          section,
          title: token.text,
          page: doc.label,
          body: "",
        };
        index.push(item);
      } else item.body += (token.raw || "") + " ";
    }
  }
  index.push(...additionalItems);
  let matches = [],
    selected = 0;
  function node(tag, text, className) {
    const el = document.createElement(tag);
    if (text !== undefined) el.textContent = text;
    if (className) el.className = className;
    return el;
  }
  function excerpt(item, words) {
    const text = item.body
      .replace(/\[!(?:END)?COLLAPSIBLE(?:-OPEN)?(?::[a-z-]+)?\]/g, "")
      .replace(/\[!(?:ENDTABS|TABS(?::NO-TOC|:TITLES-ONLY)?)\]/g, "")
      .replace(/\s+/g, " ")
      .replace(/[`*_#]/g, "")
      .trim();
    const position = normalize(text).indexOf(words[0] || "");
    const start = Math.max(0, position - 42);
    return (
      (start ? "…" : "") +
      text.slice(start, start + 155) +
      (text.length > start + 155 ? "…" : "")
    );
  }
  function select(index) {
    selected = Math.max(0, Math.min(matches.length - 1, index));
    [...results.children].forEach((el, i) =>
      el.setAttribute("aria-selected", String(i === selected)),
    );
    const active = results.children[selected];
    if (active) {
      input.setAttribute("aria-activedescendant", active.id);
      active.scrollIntoView({ block: "nearest" });
    } else input.removeAttribute("aria-activedescendant");
  }
  function choose(i) {
    const item = matches[i];
    if (!item) return;
    dialog.close();
    navigate(item.id, item.section);
  }
  function render() {
    const words = normalize(input.value).trim().split(/\s+/).filter(Boolean);
    results.replaceChildren();
    selected = 0;
    matches = (
      words.length
        ? index
            .map((item) => {
              const title = normalize(`${item.title} ${item.page}`),
                body = normalize(item.body);
              let score = 0;
              for (const word of words) {
                if (title.includes(word)) score += 10;
                if (body.includes(word)) score += 2;
                if (!title.includes(word) && !body.includes(word)) return null;
              }
              return { item, score };
            })
            .filter(Boolean)
            .sort((a, b) => b.score - a.score)
            .map((x) => x.item)
        : index.filter((x) => !x.section)
    ).slice(0, 20);
    status.textContent = words.length
      ? `${matches.length} result${matches.length === 1 ? "" : "s"}`
      : "Browse documentation pages";
    for (const [i, item] of matches.entries()) {
      const a = node("a", undefined, "search-result");
      a.id = `search-result-${i}`;
      a.href = "./";
      a.setAttribute("role", "option");
      a.setAttribute("aria-selected", String(i === 0));
      a.append(
        node(
          "span",
          item.section ? `${item.page} / ${item.title}` : item.title,
          "search-result-title",
        ),
      );
      if (words.length && item.body.trim())
        a.append(node("span", excerpt(item, words), "search-result-context"));
      a.addEventListener("click", (e) => {
        e.preventDefault();
        choose(i);
      });
      a.addEventListener("pointerenter", () => select(i));
      results.append(a);
    }
    select(0);
  }
  function open() {
    if (dialog.open) return;
    dialog.showModal();
    input.value = "";
    render();
    input.focus();
  }
  trigger.addEventListener("click", open);
  document
    .getElementById("search-close")
    .addEventListener("click", () => dialog.close());
  dialog.addEventListener("click", (e) => {
    if (e.target === dialog) {
      const r = dialog.getBoundingClientRect();
      if (
        e.clientX < r.left ||
        e.clientX > r.right ||
        e.clientY < r.top ||
        e.clientY > r.bottom
      )
        dialog.close();
    }
  });
  dialog.addEventListener("close", () => trigger.focus());
  input.addEventListener("input", render);
  input.addEventListener("keydown", (e) => {
    if (e.key === "ArrowDown") {
      e.preventDefault();
      select(selected + 1);
    } else if (e.key === "ArrowUp") {
      e.preventDefault();
      select(selected - 1);
    } else if (e.key === "Enter") {
      e.preventDefault();
      choose(selected);
    }
  });
  window.addEventListener("keydown", (e) => {
    if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "k") {
      e.preventDefault();
      open();
    }
  });
}
