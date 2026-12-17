import type { Option } from "./dropdown";

export type PresetCommand =
  | { type: "select_preset" | "duplicate_preset" | "delete_preset"; value: string }
  | { type: "rename_preset"; value: { id: string; name: string } }
  | { type: "create_preset" | "next_preset" };

export interface PresetsView {
  presets: Option[];
  /** The id of the preset in use. */
  preset: string | null;
}

/** The longest name the engine keeps. */
const NAME_LENGTH = 40;

/**
 * The preset rows of Settings: use, duplicate, rename and delete. Deleting asks
 * first, in `dialog`. Every change is a command to the engine; the rows only
 * show what the engine says.
 */
export function presetRows(list: HTMLElement, dialog: HTMLDialogElement, send: (command: PresetCommand) => void) {
  let view: PresetsView = { presets: [], preset: null };
  let shown = "";
  /** The id of the preset being renamed. */
  let renaming: string | null = null;
  /** The id waiting for the user's answer in the dialog. */
  let deleting: string | null = null;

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
      action("Duplicate", "duplicate", "text-action", () => send({ type: "duplicate_preset", value: preset.id })),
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
    list.replaceChildren(...view.presets.map(row));
    if (keep) {
      const again =
        list.querySelector<HTMLElement>(`[data-id="${keep.id}"] [data-action="${keep.action}"]`) ??
        list.querySelector<HTMLElement>(`[aria-current] [data-action="use"]`);
      again?.focus();
    }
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
      requestAnimationFrame(() => list.querySelector<HTMLElement>(`[aria-current] [data-action="use"]`)?.focus());
    } else {
      list.querySelector<HTMLElement>(`[data-id="${id}"] [data-action="delete"]`)?.focus();
    }
  });

  return (next: PresetsView) => {
    view = next;
    draw();
  };
}
