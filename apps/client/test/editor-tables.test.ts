import { getSchema } from "@tiptap/react";
import { Fragment, type Node, Slice } from "@tiptap/pm/model";
import { EditorState, TextSelection } from "@tiptap/pm/state";

import { pageExtensions } from "@/lib/editor/schema";
import { flattenTables, nestedTables, noNestedTablesPlugin } from "@/lib/editor/tables";

const schema = getSchema(pageExtensions());
const p = (text: string) => schema.node("paragraph", null, text === "" ? [] : [schema.text(text)]);
const cell = (...content: Node[]) => schema.node("tableCell", null, content);
const row = (...cells: Node[]) => schema.node("tableRow", null, cells);
const table = (...rows: Node[]) => schema.node("table", null, rows);
const doc = (...content: Node[]) => schema.node("doc", null, content);

const grid = () => table(row(cell(p("a")), cell(p("b"))), row(cell(p("c")), cell(p("d"))));

describe("editor tables (Y4, T7.7.34)", () => {
  it("counts a table inside a table", () => {
    expect(nestedTables(doc(grid()))).toBe(0);
    expect(nestedTables(doc(table(row(cell(grid()), cell(p("x"))))))).toBe(1);
  });

  it("turns a pasted table into its cells' text, row by row", () => {
    const flat = flattenTables(Fragment.from([p("önce"), grid()]));
    const texts: string[] = [];
    flat.forEach((node) => texts.push(node.textContent));
    expect(texts).toEqual(["önce", "a", "b", "c", "d"]);
    expect(nestedTables(doc(...(flat.content as Node[])))).toBe(0);
  });

  const inCell = () => {
    const state = EditorState.create({
      schema,
      doc: doc(grid(), p("")),
      plugins: [noNestedTablesPlugin()],
    });
    // Inside the first cell's paragraph.
    return state.apply(state.tr.setSelection(TextSelection.create(state.doc, 4)));
  };

  it("refuses a local change that would put a table in a cell", () => {
    const state = inCell();
    const nested = state.apply(state.tr.replaceSelection(new Slice(Fragment.from(grid()), 0, 0)));
    expect(nestedTables(nested.doc)).toBe(0);
    expect(nested.doc.eq(state.doc)).toBe(true);
  });

  it("keeps a table outside any cell", () => {
    const state = inCell();
    const end = state.doc.content.size;
    const next = state.apply(state.tr.insert(end, grid()));
    expect(next.doc.childCount).toBe(state.doc.childCount + 1);
  });

  it("never refuses a change from another editor, so nothing they wrote is lost (Y3)", () => {
    const state = inCell();
    const tr = state.tr.replaceSelection(new Slice(Fragment.from(grid()), 0, 0));
    tr.setMeta("y-sync$", { isChangeOrigin: true });
    expect(nestedTables(state.apply(tr).doc)).toBe(1);
  });
});
