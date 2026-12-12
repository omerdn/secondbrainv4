/**
 * How an icon is drawn: line paths on a 24 × 24 grid in the design language's stroke style
 * (ADR-0031), or a typographic letter for text formats with no metaphor of their own (bold "B").
 * A zero-length segment (`M12 16h.01`) draws a dot with the round cap, as the design does.
 */
export type IconGlyph =
  | { kind: "path"; d: string; dots?: readonly (readonly [number, number, number])[] }
  | { kind: "text"; text: string; style?: "bold" | "italic" | "strike" | "mono" };

const path = (d: string, dots?: readonly (readonly [number, number, number])[]): IconGlyph =>
  dots === undefined ? { kind: "path", d } : { kind: "path", d, dots };
const letter = (text: string, style?: "bold" | "italic" | "strike" | "mono"): IconGlyph =>
  style === undefined ? { kind: "text", text } : { kind: "text", text, style };

// Shapes reused by several meanings. Those marked "design" are taken from `design/ekranlar`.
const circle = (cx: number, cy: number, r: number) =>
  `M${cx - r} ${cy}a${r} ${r} 0 1 0 ${2 * r} 0a${r} ${r} 0 1 0 ${-2 * r} 0`;
const ring = circle(12, 12, 9);
const trash =
  "M3 6h18M8 6V4a2 2 0 0 1 2-2h4a2 2 0 0 1 2 2v2M19 6l-1 14a2 2 0 0 1-2 2H8a2 2 0 0 1-2-2L5 6"; // design
const archiveBox =
  "M3.5 3h17A1.5 1.5 0 0 1 22 4.5v2A1.5 1.5 0 0 1 20.5 8h-17A1.5 1.5 0 0 1 2 6.5v-2A1.5 1.5 0 0 1 3.5 3zM4 8v11a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V8"; // design
const people =
  "M5.5 8a3.5 3.5 0 1 0 7 0a3.5 3.5 0 1 0-7 0M2 20c0-3.3 3.1-6 7-6s7 2.7 7 6M16 4.5a3.5 3.5 0 0 1 0 7M22 20c0-2.6-1.8-4.8-4.5-5.6"; // design
const doc = "M14 3H6a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V9zM14 3v6h6"; // design
const book =
  "M2 5a2 2 0 0 1 2-2h5a3 3 0 0 1 3 3v15a2 2 0 0 0-2-2H2zM22 5a2 2 0 0 0-2-2h-5a3 3 0 0 0-3 3v15a2 2 0 0 1 2-2h8z"; // design
const funnel = "M3 4h18l-7 8.5V19l-4 2v-8.5z"; // design
const pinShape = "M12 17v5M9 3h6l-1 6 3 3v2H7v-2l3-3z";
const play = "M7 4l13 8-13 8z"; // design
const box = "M5 3h14a2 2 0 0 1 2 2v14a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2z";
const threeDots = [
  [5, 12, 1.6],
  [12, 12, 1.6],
  [19, 12, 1.6],
] as const;

/**
 * The icon dictionary (PRD UX1): one meaning, one glyph, everywhere. Screens ask for a meaning
 * (`"delete"`), never for a drawing, so a metaphor changes in one place.
 */
export const icons = {
  /** The Routune mark (design): a loop around a point. */
  logo: path(`M20 12a8 8 0 1 1-3-6.2M20 4v4h-4${circle(12, 12, 2.5)}`), // design
  // Common actions
  add: path("M12 5v14M5 12h14"), // design
  remove: path(`${ring}M8 12h8`),
  minus: path("M5 12h14"), // design
  /** Akşam: the evening theme. */
  theme: path("M21 12.8A9 9 0 1 1 11.2 3a7 7 0 0 0 9.8 9.8z"), // design
  delete: path(trash),
  clear: path(`${ring}M9 9l6 6M15 9l-6 6`),
  close: path("M6 6l12 12M18 6L6 18"), // design
  cancel: path("M6 6l12 12M18 6L6 18"),
  confirm: path("M5 12l5 5L20 7"), // design
  edit: path("M12 20h9M16.5 3.5a2.1 2.1 0 0 1 3 3L7 19l-4 1 1-4z"), // design
  rename: path("M16.5 3.5a2.1 2.1 0 0 1 3 3L7 19l-4 1 1-4zM14 6l4 4"),
  back: path("M15 18l-6-6 6-6"),
  forward: path("M9 6l6 6-6 6"), // design
  more: path("", threeDots), // design
  retry: path("M20 12a8 8 0 1 1-3-6.2M20 4v4h-4"), // design
  undo: path("M9 14L4 9l5-5M4 9h10.5a5.5 5.5 0 0 1 0 11H11"),
  share: path("M4 12v7a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2v-7M16 6l-4-4-4 4M12 2v14"), // design
  archive: path(`${archiveBox}M10 12h4`), // design
  restore: path(`${archiveBox}M12 18v-6M9.5 14.5L12 12l2.5 2.5`),
  move: path("M17 3l4 4-4 4M21 7H8M7 21l-4-4 4-4M3 17h13"),
  moveUp: path("M12 19V5M6 11l6-6 6 6"),
  moveDown: path("M12 5v14M6 13l6 6 6-6"),
  moveLeft: path("M19 12H5M11 6l-6 6 6 6"),
  moveRight: path("M5 12h14M13 6l6 6-6 6"), // design
  color: path(
    "M12 3a9 9 0 0 0 0 18c1.1 0 2-.9 2-2 0-.5-.2-1-.5-1.3-.3-.4-.5-.8-.5-1.3 0-1.1.9-2 2-2h2.4A4.6 4.6 0 0 0 21 9.8C21 6 17 3 12 3z",
    [
      [7.5, 11, 1.2],
      [10.5, 7, 1.2],
      [15.5, 7.5, 1.2],
    ],
  ),
  pin: path(pinShape),
  unpin: path(`${pinShape}M3 3l18 18`),
  link: path(
    "M10 13a5 5 0 0 0 7.5.5l3-3a5 5 0 0 0-7-7l-1.7 1.7M14 11a5 5 0 0 0-7.5-.5l-3 3a5 5 0 0 0 7 7l1.7-1.7",
  ), // design
  unlink: path("M15 7h2a5 5 0 0 1 0 10h-2M9 17H7A5 5 0 0 1 7 7h2M3 3l18 18"),
  open: path("M14 3h7v7M21 3l-9 9M19 14v5a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V7a2 2 0 0 1 2-2h5"),
  search: path("M4 11a7 7 0 1 0 14 0a7 7 0 1 0-14 0M20 20l-3.5-3.5"), // design
  filter: path(funnel), // design
  sort: path("M8 9l4-4 4 4M8 15l4 4 4-4"), // design
  drag: path("", [
    [9, 6, 1.4],
    [15, 6, 1.4],
    [9, 12, 1.4],
    [15, 12, 1.4],
    [9, 18, 1.4],
    [15, 18, 1.4],
  ]),
  dragMove: path("M5 9l-3 3 3 3M9 5l3-3 3 3M15 19l-3 3-3-3M19 9l3 3-3 3M2 12h20M12 2v20"), // design
  // Objects and places
  settings: path(
    `${circle(12, 12, 3)}M19.4 15a1.7 1.7 0 0 0 .3 1.8l.1.1a2 2 0 1 1-2.8 2.8l-.1-.1a1.7 1.7 0 0 0-1.8-.3 1.7 1.7 0 0 0-1 1.5V21a2 2 0 1 1-4 0v-.1a1.7 1.7 0 0 0-1.1-1.5 1.7 1.7 0 0 0-1.8.3l-.1.1a2 2 0 1 1-2.8-2.8l.1-.1a1.7 1.7 0 0 0 .3-1.8 1.7 1.7 0 0 0-1.5-1H3a2 2 0 1 1 0-4h.1a1.7 1.7 0 0 0 1.5-1.1 1.7 1.7 0 0 0-.3-1.8l-.1-.1a2 2 0 1 1 2.8-2.8l.1.1a1.7 1.7 0 0 0 1.8.3H9a1.7 1.7 0 0 0 1-1.5V3a2 2 0 1 1 4 0v.1a1.7 1.7 0 0 0 1 1.5 1.7 1.7 0 0 0 1.8-.3l.1-.1a2 2 0 1 1 2.8 2.8l-.1.1a1.7 1.7 0 0 0-.3 1.8V9a1.7 1.7 0 0 0 1.5 1H21a2 2 0 1 1 0 4h-.1a1.7 1.7 0 0 0-1.5 1z`,
  ), // design
  members: path(people), // design
  teams: path(people), // design
  person: path(`${circle(12, 8, 4)}M4 21c0-3.9 3.6-7 8-7s8 3.1 8 7`),
  signOut: path("M9 4H6a2 2 0 0 0-2 2v12a2 2 0 0 0 2 2h3M16 17l5-5-5-5M21 12H9"),
  expand: path("M6 9l6 6 6-6"), // design
  collapse: path("M18 15l-6-6-6 6"), // design
  personAdd: path(
    "M5.5 8a3.5 3.5 0 1 0 7 0a3.5 3.5 0 1 0-7 0M2 20c0-3.3 3.1-6 7-6s7 2.7 7 6M19 8v6M16 11h6",
  ), // design
  tag: path(
    "M20.6 13.4l-7.2 7.2a2 2 0 0 1-2.8 0L3 13V3h10l7.6 7.6a2 2 0 0 1 0 2.8zM6 7.5a1.5 1.5 0 1 0 3 0a1.5 1.5 0 1 0-3 0",
  ), // design
  calendar: path(
    "M6 4h12a3 3 0 0 1 3 3v12a3 3 0 0 1-3 3H6a3 3 0 0 1-3-3V7a3 3 0 0 1 3-3zM16 2v4M8 2v4M3 10h18",
  ), // design
  time: path(`${circle(12, 12, 8)}M12 8v4l3 2`), // design
  notifications: path("M6 8a6 6 0 0 1 12 0c0 7 3 9 3 9H3s3-2 3-9M10.3 21a1.94 1.94 0 0 0 3.4 0"), // design
  friends: path(`${ring}M8.5 14.5a4.5 4.5 0 0 0 7 0M9 9.5h.01M15 9.5h.01`),
  page: path(`${doc}M8 13h8M8 17h5`), // design
  pageAdd: path(`${doc}M12 12v6M9 15h6`),
  notebook: path(book), // design
  notebookAdd: path(
    "M4 19.5A2.5 2.5 0 0 1 6.5 17H20V3H6.5A2.5 2.5 0 0 0 4 5.5zM4 19.5A2.5 2.5 0 0 0 6.5 22H20v-5M12 7v6M9 10h6",
  ),
  today: path(
    `${circle(12, 12, 4)}M12 2v2M12 20v2M4.9 4.9l1.4 1.4M17.7 17.7l1.4 1.4M2 12h2M20 12h2M4.9 19.1l1.4-1.4M17.7 6.3l1.4-1.4`,
  ), // design
  session: path(`${circle(12, 13, 8)}M12 9v4l2.5 2M9 2h6`), // design
  templates: path(
    "M11 8h7a3 3 0 0 1 3 3v7a3 3 0 0 1-3 3h-7a3 3 0 0 1-3-3v-7a3 3 0 0 1 3-3zM16 8V5a2 2 0 0 0-2-2H5a2 2 0 0 0-2 2v9a2 2 0 0 0 2 2h3",
  ), // design
  views: path(funnel), // design
  trash: path(trash), // design
  columns: path(
    "M5 3h4a2 2 0 0 1 2 2v14a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2zM15 3h4a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2h-4a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2z",
  ), // design
  subtasks: path("M9 6h12M9 12h12M9 18h12M4 6l1 1 2-2M4 12h1M4 18h1"), // design
  evening: path("M21 12.8A9 9 0 1 1 11.2 3a7 7 0 0 0 9.8 9.8z"), // design
  star: path("M12 2l2.9 6.3 6.9.7-5.2 4.6 1.5 6.8L12 17l-6.1 3.4 1.5-6.8L2.2 9l6.9-.7z"), // design
  minimize: path("M4 14h6v6M20 10h-6V4M14 10l7-7M3 21l7-7"), // design
  maximize: path("M15 3h6v6M9 21H3v-6M21 3l-7 7M3 21l7-7"),
  // Modules (PRD M*): each module names one of these.
  wallet: path(
    "M4 6h14a2 2 0 0 1 2 2v10a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h11M16 13h.01",
  ),
  watch: path(
    "M4 7h16a1 1 0 0 1 1 1v11a1 1 0 0 1-1 1H4a1 1 0 0 1-1-1V8a1 1 0 0 1 1-1zM8 3l4 4 4-4",
  ),
  book: path(
    "M4 19.5A2.5 2.5 0 0 1 6.5 17H20V3H6.5A2.5 2.5 0 0 0 4 5.5zM4 19.5A2.5 2.5 0 0 0 6.5 22H20v-5",
  ),
  nutrition: path(
    "M12 7c-1.5-1-4-1.2-5.5.3C4.6 9.2 5 13.5 7 17c1.2 2 2.8 3.5 5 2.6 2.2.9 3.8-.6 5-2.6 2-3.5 2.4-7.8.5-9.7C16 5.8 13.5 6 12 7zM12 7c0-2 1-3.5 3-4",
  ),
  inbox: path("M3 13h5l1.5 3h5L16 13h5M5.5 5h13L21 13v5a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-5z"),
  // Item kinds (UX12): a linked object shows its kind by these.
  task: path(
    "M7 3h10a4 4 0 0 1 4 4v10a4 4 0 0 1-4 4H7a4 4 0 0 1-4-4V7a4 4 0 0 1 4-4zM8 12l3 3 5-6",
  ), // design
  routine: path("M17 2l4 4-4 4M3 11V9a3 3 0 0 1 3-3h15M7 22l-4-4 4-4M21 13v2a3 3 0 0 1-3 3H3"), // design
  goal: path("M5 22V4M5 4h12l-2.5 4.5L17 13H5"), // design
  tracker: path("M5 20V11M12 20V5M19 20v-6"), // design
  module: path("M12 2l9 5v10l-9 5-9-5V7zM3 7l9 5 9-5M12 12v10"),
  details: path(`${ring}M12 11v5M12 8h.01`),
  stats: path("M3 3v18h18M8 16v-5M13 16V8M18 16v-3"),
  readAll: path("M2 12l5 5L17 7M12 16l1 1L23 7"),
  warning: path(`${ring}M12 8v5M12 16h.01`), // design
  /** Someone waits for an approval (D10): a triangle. */
  waiting: path(
    "M10.3 3.9L1.8 18a2 2 0 0 0 1.7 3h17a2 2 0 0 0 1.7-3L13.7 3.9a2 2 0 0 0-3.4 0zM12 9v4M12 17h.01",
  ),
  // Session controls
  start: path(play), // design
  pause: path("M6 4h4v16H6zM14 4h4v16h-4z"), // design
  resume: path(play),
  stop: path("M8 5h8a3 3 0 0 1 3 3v8a3 3 0 0 1-3 3H8a3 3 0 0 1-3-3V8a3 3 0 0 1 3-3z"),
  plusOne: path(`${ring}M12 8v8M8 12h8`),
  // Text formats (editor toolbar)
  bold: letter("B", "bold"),
  italic: letter("I", "italic"),
  strike: letter("S", "strike"),
  code: path("M16 18l6-6-6-6M8 6l-6 6 6 6"),
  heading1: letter("H1", "bold"),
  heading2: letter("H2", "bold"),
  heading3: letter("H3", "bold"),
  bulletList: path("M9 6h12M9 12h12M9 18h12M4 6h.01M4 12h.01M4 18h.01"), // design
  orderedList: letter("1.", "mono"),
  taskList: path(
    "M5 3h4a2 2 0 0 1 2 2v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2zM4.5 7l1.5 1.5 3-3M14 7h7M5 13h4a2 2 0 0 1 2 2v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4a2 2 0 0 1 2-2zM14 17h7",
  ), // design
  quote: path("M4 6v12M9 8h11M9 12h11M9 16h7"), // design
  codeBlock: path(`${box}M10 9l-3 3 3 3M14 9l3 3-3 3`),
  table: path(`${box}M3 9h18M3 15h18M9 3v18`),
  addRow: path("M3 5h18M3 10h18M12 14v6M9 17h6"),
  addColumn: path("M5 3v18M10 3v18M14 12h6M17 9v6"),
  deleteRow: path("M3 5h18M3 10h18M9 17h6"),
  deleteColumn: path("M5 3v18M10 3v18M14 12h6"),
  deleteTable: path(`${trash}M10 11v6M14 11v6`),
} as const satisfies Record<string, IconGlyph>;

/** A meaning from the {@link icons} dictionary. */
export type IconMeaning = keyof typeof icons;
