import type { Option } from "./dropdown";
import { reduced } from "./glide";
import { announce, burst, succeed } from "./success";

export type PresetCommand =
  | { type: "select_preset" | "duplicate_preset" | "delete_preset"; value: string }
  | { type: "rename_preset"; value: { id: string; name: string } }
  | { type: "create_preset" | "next_preset" };

export interface PresetsView {
  presets: Option[];
  /** The id of the preset in use. */
  preset: string | null;
}

/** The row in use, never the ghost of a deleted one. */
const CURRENT = ".preset-row:not(.leaving)[aria-current]";
/** As `--ease-out` in app.css. */
const EASE_OUT = "cubic-bezier(0.23, 1, 0.32, 1)";

/** The longest name the engine keeps. */
const NAME_LENGTH = 40;

/**
 * The preset rows of Settings: use, duplicate, rename and delete. Deleting asks
 * first, in `dialog`. Every change is a command to the engine; the rows only
 * show what the engine says.
 */
export function presetRows(
  list: HTMLElement,
  dialog: HTMLDialogElement,
  send: (command: PresetCommand) => void | Promise<unknown>,
) {
  let view: PresetsView = { presets: [], preset: null };
  let shown = "";
  /** The id of the preset being renamed. */
  let renaming: string | null = null;
  /** The id waiting for the user's answer in the dialog. */
  let deleting: string | null = null;
  /** The preset being duplicated: its copy splits off from its row. */
  let splitting: string | null = null;

  const question = dialog.querySelector("h2")!;

  function row(preset: Option) {
    const current = preset.id === view.preset;
    const only = view.presets.length === 1;
    const item = document.createElement("li");
    item.className = "preset-row";
    item.dataset.id = preset.id;
    if (current) item.setAttribute("aria-current", "true");

    if (preset.id === renaming) {
      const input = document.createElement("input");
      input.className = "preset-name type-label";
      input.value = preset.name;
      input.maxLength = NAME_LENGTH;
      input.dataset.action = "name";
      input.setAttribute("aria-label", `New name for ${preset.name}`);
      let done = false;
      const finish = (apply: boolean) => {
        if (done) return;
        done = true;
        renaming = null;
        if (apply && input.value.trim() && input.value !== preset.name) {
          send({ type: "rename_preset", value: { id: preset.id, name: input.value } });
        }
        draw(true);
        list.querySelector<HTMLElement>(`[data-id="${preset.id}"] [data-action="rename"]`)?.focus();
      };
      input.addEventListener("keydown", (event) => {
        if (event.key === "Enter") finish(true);
        else if (event.key === "Escape") finish(false);
        else return;
        event.preventDefault();
      });
      input.addEventListener("blur", () => finish(true));
      item.append(input);
    } else {
      const use = document.createElement("button");
      use.type = "button";
      use.className = "preset-use";
      use.dataset.action = "use";
      use.title = preset.name;
      use.setAttribute("aria-label", current ? `${preset.name}, in use` : `Use ${preset.name}`);
      const name = document.createElement("span");
      name.className = "type-label truncate";
      name.textContent = preset.name;
      use.append(name);
      if (current) use.insertAdjacentHTML("beforeend", `<span class="in-use type-caption">In use</span>`);
      use.addEventListener("click", () => {
        if (!current) send({ type: "select_preset", value: preset.id });
      });
      item.append(use);
    }

    const action = (text: string, name: string, className: string, act: () => void) => {
      const button = document.createElement("button");
      button.type = "button";
      button.className = `${className} type-caption`;
      button.textContent = text;
      button.dataset.action = name;
      button.setAttribute("aria-label", `${text} ${preset.name}`);
      button.addEventListener("click", act);
      return button;
    };
    const remove = action("Delete", "delete", "small-button", () => ask(preset));
    if (only) {
      remove.disabled = true;
      remove.title = "The last preset cannot be deleted";
    }
    item.append(
      action("Duplicate", "duplicate", "text-action", async () => {
        const before = view.presets.length;
        splitting = preset.id;
        await send({ type: "duplicate_preset", value: preset.id });
        splitting = null;
        // The rows were drawn again, so the button is found anew.
        const again = list.querySelector<HTMLElement>(`[data-id="${preset.id}"] [data-action="duplicate"]`);
        if (again && view.presets.length > before) succeed(again, "Preset duplicated");
      }),
      action("Rename", "rename", "text-action", () => {
        renaming = preset.id;
        draw(true);
        const input = list.querySelector<HTMLInputElement>(`[data-action="name"]`);
        input?.focus();
        input?.select();
      }),
      remove,
    );
    return item;
  }

  /** Rebuilds the rows, keeping the focus on the same control of the same preset. */
  function draw(force = false) {
    const key = JSON.stringify(view);
    if ((!force && key === shown) || (renaming && !force)) return;
    shown = key;
    const focused = document.activeElement as HTMLElement | null;
    const keep = list.contains(focused)
      ? { id: focused!.closest<HTMLElement>("li")?.dataset.id, action: focused!.dataset.action }
      : null;
    // Where each row was, to move the rows that stay and to know what came and went.
    const before = new Map<string, { el: HTMLElement; top: number; index: number }>();
    [...list.children].forEach((el, index) => {
      const li = el as HTMLElement;
      if (li.dataset.id) before.set(li.dataset.id, { el: li, top: li.getBoundingClientRect().top, index });
    });
    list.replaceChildren(...view.presets.map(row));
    if (before.size && !reduced()) move(before);
    if (keep) {
      const again =
        list.querySelector<HTMLElement>(`[data-id="${keep.id}"] [data-action="${keep.action}"]`) ??
        list.querySelector<HTMLElement>(`${CURRENT} [data-action="use"]`);
      again?.focus();
    }
  }

  /**
   * The rows' motion after a redraw: a removed row folds away, a new row grows in
   * (a duplicate splits off from its row), and the rows between them slide.
   */
  function move(before: Map<string, { el: HTMLElement; top: number; index: number }>) {
    const now = new Map([...list.querySelectorAll<HTMLElement>(":scope > li")].map((li) => [li.dataset.id!, li]));

    // Removed rows come back for a moment as ghosts in their old place, then fold.
    for (const [id, old] of before) {
      if (now.has(id)) continue;
      const ghost = old.el;
      ghost.classList.add("leaving");
      ghost.inert = true;
      ghost.removeAttribute("data-id");
      list.insertBefore(ghost, list.children[old.index] ?? null);
      burst(ghost);
      announce("Preset deleted");
      const last = ghost === list.lastElementChild;
      ghost
        .animate(
          [
            { height: "48px", opacity: 1, transform: "scale(1)", [last ? "marginTop" : "marginBottom"]: "0px" },
            { height: "0px", opacity: 0, transform: "scale(0.94)", [last ? "marginTop" : "marginBottom"]: "-8px" },
          ],
          { duration: 260, easing: EASE_OUT },
        )
        .finished.finally(() => ghost.remove());
    }

    for (const [id, li] of now) {
      const was = before.get(id);
      if (was) {
        // A row that stays slides from where it was (FLIP).
        const dy = was.top - li.getBoundingClientRect().top;
        if (Math.abs(dy) > 0.5) li.animate([{ transform: `translateY(${dy}px)` }, { transform: "none" }], { duration: 280, easing: EASE_OUT });
        continue;
      }
      const source = splitting ? now.get(splitting) : undefined;
      if (source && before.has(splitting!)) split(source, li);
      else arrive(li);
      li.scrollIntoView({ block: "nearest", behavior: "smooth" });
    }
  }

  /** A new row grows into its place and glows a moment, so the eye finds it. */
  function arrive(li: HTMLElement) {
    li.classList.add("arrived");
    li.animate(
      [
        { opacity: 0, transform: "translateY(-6px) scale(0.96)" },
        { opacity: 1, transform: "none" },
      ],
      { duration: 300, easing: EASE_OUT },
    );
  }

  /**
   * Duplicate, as a cell dividing: the row stretches, and the copy, born under it,
   * pulls away to its own place with a small overshoot, while the row settles back.
   */
  function split(source: HTMLElement, copy: HTMLElement) {
    const dy = source.getBoundingClientRect().top - copy.getBoundingClientRect().top;
    copy.classList.add("arrived");
    source.animate(
      [
        { transform: "none" },
        { transform: "scale(0.97, 1.12)", offset: 0.3 },
        { transform: "scale(1, 0.97)", offset: 0.65 },
        { transform: "none" },
      ],
      { duration: 460, easing: "ease-in-out" },
    );
    copy.animate(
      [
        { transform: `translateY(${dy}px) scale(0.97, 1.12)`, opacity: 0.5 },
        { transform: `translateY(${dy * 0.7}px) scale(0.98, 1.08)`, opacity: 0.8, offset: 0.3 },
        { transform: "translateY(3px) scale(1, 0.97)", opacity: 1, offset: 0.7 },
        { transform: "none", opacity: 1 },
      ],
      { duration: 460, easing: "cubic-bezier(0.33, 0, 0.2, 1)" },
    );
  }

  function ask(preset: Option) {
    deleting = preset.id;
    question.textContent = `Delete “${preset.name}”?`;
    dialog.returnValue = "";
    dialog.showModal();
  }

  dialog.addEventListener("close", () => {
    const id = deleting;
    deleting = null;
    if (id && dialog.returnValue === "delete") {
      send({ type: "delete_preset", value: id });
      // The row is gone: the preset in use takes the focus.
      requestAnimationFrame(() => list.querySelector<HTMLElement>(`${CURRENT} [data-action="use"]`)?.focus());
    } else {
      list.querySelector<HTMLElement>(`[data-id="${id}"] [data-action="delete"]`)?.focus();
    }
  });

  return (next: PresetsView) => {
    view = next;
    draw();
  };
}
