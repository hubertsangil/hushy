import { play } from "./sound";

export interface Option {
  id: string;
  name: string;
}

export interface View {
  options: Option[];
  selected: Option | null;
  /** A key shown on the menu's heading row, such as the one for the next preset. */
  hint?: string | null;
}

const chevron = `<svg class="icon" viewBox="0 0 16 16" aria-hidden="true"><path d="m4 6 4 4 4-4"/></svg>`;
const check = `<svg class="icon" viewBox="0 0 16 16" aria-hidden="true"><path d="m3 8.5 3.5 3.5L13 5"/></svg>`;

/**
 * A labelled dropdown that follows the listbox keyboard pattern. `footer` is a
 * note under the rows.
 */
export function dropdown(
  host: HTMLElement,
  label: string,
  refresh: () => Promise<void>,
  choose: (id: string) => void,
  footer?: string,
) {
  let view: View = { options: [], selected: null };
  let active = 0;

  host.className = "dropdown";
  // The menu plays its own sounds: open, step, select, close.
  host.dataset.sound = "off";
  host.innerHTML = `
    <button type="button" class="dropdown-button" aria-haspopup="listbox" aria-expanded="false">
      <span class="dropdown-text">
        <span class="type-caption">${label}</span>
        <span class="type-label truncate"></span>
      </span>
      ${chevron}
    </button>
    <div class="menu" hidden>
      <div class="menu-heading type-caption"><span>${label}</span><span class="menu-hint"></span></div>
      <ul role="listbox" tabindex="-1" aria-label="${label}"></ul>
      <div class="menu-scrollbar" aria-hidden="true" hidden><div class="menu-thumb"></div></div>
      ${footer ? `<p class="menu-footer type-caption">${footer}</p>` : ""}
    </div>`;

  const button = host.querySelector("button")!;
  const value = host.querySelector<HTMLElement>(".dropdown-text .type-label")!;
  const menu = host.querySelector<HTMLElement>(".menu")!;
  const list = host.querySelector("ul")!;
  const hint = host.querySelector<HTMLElement>(".menu-hint")!;
  const bar = host.querySelector<HTMLElement>(".menu-scrollbar")!;
  const thumb = host.querySelector<HTMLElement>(".menu-thumb")!;

  /** The scrollbar is drawn, not native: a thumb beside the rows, only when they overflow. */
  function syncThumb() {
    const { scrollHeight, clientHeight, scrollTop } = list;
    bar.hidden = scrollHeight <= clientHeight;
    if (bar.hidden) return;
    bar.style.top = `${list.offsetTop}px`;
    bar.style.height = `${clientHeight}px`;
    const size = Math.max(24, (clientHeight * clientHeight) / scrollHeight);
    thumb.style.height = `${size}px`;
    thumb.style.transform = `translateY(${(scrollTop / (scrollHeight - clientHeight)) * (clientHeight - size)}px)`;
  }

  list.addEventListener("scroll", syncThumb, { passive: true });

  // Grabbing the bar must not take focus from the list, which would close the menu.
  bar.addEventListener("pointerdown", (event) => {
    event.preventDefault();
    const { scrollHeight, clientHeight } = list;
    const size = thumb.offsetHeight;
    if (event.target === thumb) {
      const startY = event.clientY;
      const startTop = list.scrollTop;
      const ratio = (scrollHeight - clientHeight) / (clientHeight - size);
      thumb.setPointerCapture(event.pointerId);
      bar.classList.add("dragging");
      const move = (e: PointerEvent) => (list.scrollTop = startTop + (e.clientY - startY) * ratio);
      const stop = () => {
        bar.classList.remove("dragging");
        thumb.removeEventListener("pointermove", move);
        thumb.removeEventListener("pointerup", stop);
        thumb.removeEventListener("pointercancel", stop);
      };
      thumb.addEventListener("pointermove", move);
      thumb.addEventListener("pointerup", stop);
      thumb.addEventListener("pointercancel", stop);
    } else {
      const above = event.clientY < thumb.getBoundingClientRect().top;
      list.scrollBy({ top: above ? -clientHeight : clientHeight });
    }
  });

  function showValue() {
    const { selected, options } = view;
    const missing = selected && !options.some((o) => o.id === selected.id);
    const text = !selected ? "Choose one" : missing ? `! ${selected.name} (missing)` : selected.name;
    value.textContent = text;
    button.title = text;
    button.setAttribute("aria-label", `${label}: ${text}`);
  }

  function highlight(index: number) {
    const rows = [...list.children] as HTMLElement[];
    active = Math.max(0, Math.min(index, rows.length - 1));
    rows.forEach((row, i) => row.classList.toggle("active", i === active));
    if (rows[active]) {
      list.setAttribute("aria-activedescendant", rows[active].id);
      rows[active].scrollIntoView({ block: "nearest" });
    }
  }

  async function open() {
    await refresh();
    list.replaceChildren(
      ...view.options.map((option, i) => {
        const row = document.createElement("li");
        const current = option.id === view.selected?.id;
        row.id = `${host.id}-option-${i}`;
        row.className = "type-label";
        row.title = option.name;
        row.setAttribute("role", "option");
        row.setAttribute("aria-selected", String(current));
        const name = document.createElement("span");
        name.className = "truncate";
        name.textContent = option.name;
        row.append(name);
        if (current) row.insertAdjacentHTML("beforeend", check);
        row.addEventListener("pointermove", () => highlight(i));
        row.addEventListener("click", () => pick(i));
        return row;
      }),
    );
    menu.hidden = false;
    button.setAttribute("aria-expanded", "true");
    list.focus();
    highlight(view.options.findIndex((o) => o.id === view.selected?.id));
    syncThumb();
    play("open");
  }

  function close(silent = false) {
    if (!menu.hidden && !silent) play("close");
    menu.hidden = true;
    button.setAttribute("aria-expanded", "false");
  }

  function pick(index: number) {
    const option = view.options[index];
    close(true);
    play("select");
    button.focus();
    if (option) choose(option.id);
  }

  button.addEventListener("click", () => (menu.hidden ? void open() : close()));
  button.addEventListener("keydown", (event) => {
    if (event.key === "ArrowDown" || event.key === "ArrowUp") {
      event.preventDefault();
      void open();
    }
  });
  list.addEventListener("keydown", (event) => {
    const moves: Record<string, number> = {
      ArrowDown: active + 1,
      ArrowUp: active - 1,
      Home: 0,
      End: view.options.length - 1,
    };
    if (event.key in moves) {
      const before = active;
      highlight(moves[event.key]);
      if (active !== before) play("step");
    }
    else if (event.key === "Enter" || event.key === " ") pick(active);
    else if (event.key === "Escape") {
      close();
      button.focus();
    } else return;
    event.preventDefault();
  });
  host.addEventListener("focusout", (event) => {
    if (!host.contains(event.relatedTarget as Node | null)) close();
  });

  return (next: View) => {
    view = next;
    hint.textContent = next.hint ?? "";
    showValue();
  };
}
