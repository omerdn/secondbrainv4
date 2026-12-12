import type { IconMeaning } from "@secondbrain/ui";

/** Something the palette can do besides opening an item (design "Komut paleti"). */
export interface Command {
  id: string;
  label: string;
  icon: IconMeaning;
  /** The shortcut that does the same, as shown on the row. */
  keys?: string;
  /** Offered before anything is typed; the rest only when it matches. */
  suggested: boolean;
  run: () => void;
}

/** What is typed, split: `>` first asks for commands only, `#` for tags only. */
export function parseQuery(text: string): { mode: "all" | "commands" | "tags"; term: string } {
  const trimmed = text.trim();
  if (trimmed.startsWith(">")) return { mode: "commands", term: trimmed.slice(1).trim() };
  if (trimmed.startsWith("#")) return { mode: "tags", term: trimmed.slice(1).trim() };
  return { mode: "all", term: trimmed };
}

/** The commands for what is typed; every word must start a word of the label. */
export function matchCommands(
  commands: readonly Command[],
  text: string,
  locale: string,
): readonly Command[] {
  const { mode, term } = parseQuery(text);
  if (mode === "tags") return [];
  if (term === "") return mode === "commands" ? commands : commands.filter((c) => c.suggested);
  const words = term.toLocaleLowerCase(locale).split(/\s+/);
  return commands.filter((command) => {
    const label = command.label.toLocaleLowerCase(locale).split(/\s+/);
    return words.every((word) => label.some((part) => part.startsWith(word)));
  });
}

/** `title` in three parts around the first match of `term`, to draw the match. */
export function splitMatch(title: string, term: string, locale: string): [string, string, string] {
  const at =
    term === "" ? -1 : title.toLocaleLowerCase(locale).indexOf(term.toLocaleLowerCase(locale));
  if (at < 0) return [title, "", ""];
  const end = at + term.length;
  return [title.slice(0, at), title.slice(at, end), title.slice(end)];
}
