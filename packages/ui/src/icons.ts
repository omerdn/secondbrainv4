import type Ionicons from "@expo/vector-icons/Ionicons";
import type { ComponentProps } from "react";

/** A glyph of the one icon family the app uses, Ionicons (ADR-0028). */
export type IoniconName = ComponentProps<typeof Ionicons>["name"];

/**
 * How an icon is drawn: an Ionicons glyph, or a typographic letter for text formats that have no
 * metaphor of their own (bold "B", italic "I", heading "H1"…).
 */
export type IconGlyph =
  | { kind: "ion"; name: IoniconName }
  | { kind: "text"; text: string; style?: "bold" | "italic" | "strike" | "mono" };

const ion = (name: IoniconName): IconGlyph => ({ kind: "ion", name });
const letter = (text: string, style?: "bold" | "italic" | "strike" | "mono"): IconGlyph =>
  style === undefined ? { kind: "text", text } : { kind: "text", text, style };

/**
 * The icon dictionary (PRD UX1): one meaning, one glyph, everywhere. Screens ask for a meaning
 * (`"delete"`), never for a glyph name, so a metaphor changes in one place.
 */
export const icons = {
  // Common actions
  add: ion("add"),
  remove: ion("remove-circle-outline"),
  delete: ion("trash-outline"),
  clear: ion("close-circle-outline"),
  close: ion("close"),
  cancel: ion("close"),
  confirm: ion("checkmark"),
  edit: ion("create-outline"),
  rename: ion("pencil-outline"),
  back: ion("chevron-back"),
  forward: ion("chevron-forward"),
  more: ion("ellipsis-horizontal"),
  retry: ion("refresh"),
  undo: ion("arrow-undo-outline"),
  share: ion("share-social-outline"),
  archive: ion("archive-outline"),
  restore: ion("arrow-undo-circle-outline"),
  move: ion("swap-horizontal"),
  moveUp: ion("arrow-up"),
  moveDown: ion("arrow-down"),
  moveLeft: ion("arrow-back"),
  moveRight: ion("arrow-forward"),
  color: ion("color-palette-outline"),
  pin: ion("pin-outline"),
  unpin: ion("pin"),
  link: ion("link-outline"),
  unlink: ion("unlink-outline"),
  open: ion("open-outline"),
  search: ion("search-outline"),
  filter: ion("funnel-outline"),
  sort: ion("swap-vertical"),
  drag: ion("reorder-three-outline"),
  // Objects and places
  settings: ion("settings-outline"),
  members: ion("people-outline"),
  person: ion("person-circle-outline"),
  signOut: ion("log-out-outline"),
  expand: ion("chevron-down"),
  personAdd: ion("person-add-outline"),
  tag: ion("pricetag-outline"),
  calendar: ion("calendar-outline"),
  time: ion("time-outline"),
  notifications: ion("notifications-outline"),
  friends: ion("people-circle-outline"),
  page: ion("document-text-outline"),
  pageAdd: ion("document-outline"),
  notebook: ion("book-outline"),
  notebookAdd: ion("library-outline"),
  // Item kinds (UX12): a linked object shows its kind by these.
  task: ion("checkmark-circle-outline"),
  routine: ion("repeat-outline"),
  goal: ion("flag-outline"),
  tracker: ion("pulse-outline"),
  module: ion("cube-outline"),
  details: ion("information-circle-outline"),
  collapse: ion("chevron-up"),
  stats: ion("stats-chart-outline"),
  readAll: ion("checkmark-done"),
  warning: ion("alert-circle-outline"),
  /** Someone waits for an approval (D10): a yellow triangle. */
  waiting: ion("warning"),
  // Session controls
  start: ion("play"),
  pause: ion("pause"),
  resume: ion("play"),
  stop: ion("stop"),
  plusOne: ion("add-circle-outline"),
  // Text formats (editor toolbar)
  bold: letter("B", "bold"),
  italic: letter("I", "italic"),
  strike: letter("S", "strike"),
  code: ion("code-slash-outline"),
  heading1: letter("H1", "bold"),
  heading2: letter("H2", "bold"),
  heading3: letter("H3", "bold"),
  bulletList: ion("list-outline"),
  orderedList: letter("1.", "mono"),
  taskList: ion("checkbox-outline"),
  quote: letter("“", "bold"),
  codeBlock: ion("code-outline"),
  table: ion("grid-outline"),
  addRow: ion("reorder-four-outline"),
  addColumn: ion("pause-outline"),
  deleteRow: ion("reorder-two-outline"),
  deleteColumn: ion("remove-outline"),
  deleteTable: ion("trash-bin-outline"),
} as const satisfies Record<string, IconGlyph>;

/** A meaning from the {@link icons} dictionary. */
export type IconMeaning = keyof typeof icons;
