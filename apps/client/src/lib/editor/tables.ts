import { Fragment, type Node, Slice } from "@tiptap/pm/model";
import { Plugin, PluginKey, type Transaction } from "@tiptap/pm/state";
import { Extension } from "@tiptap/react";

/** Marks transactions that come from another editor through Yjs (y-tiptap's `ySyncPluginKey`). */
export const REMOTE_META = "y-sync$";

/** How many tables sit inside another table's cell. */
export function nestedTables(doc: Node): number {
  let count = 0;
  doc.descendants((node, _pos, parent) => {
    if (node.type.name !== "table") return true;
    let inside = false;
    node.descendants((child) => {
      if (child.type.name === "table") inside = true;
      return !inside;
    });
    if (inside) count += 1;
    return parent !== null;
  });
  return count;
}

/** `content` with every table replaced by its cells' blocks, row by row. */
export function flattenTables(content: Fragment): Fragment {
  const blocks: Node[] = [];
  content.forEach((node) => {
    if (node.type.name !== "table") {
      blocks.push(node.isBlock ? node.copy(flattenTables(node.content)) : node);
      return;
    }
    node.forEach((row) => {
      row.forEach((cell) => {
        flattenTables(cell.content).forEach((block) => blocks.push(block));
      });
    });
  });
  return Fragment.fromArray(blocks);
}

function insideTable(selection: { $from: { depth: number; node: (depth: number) => Node } }) {
  for (let depth = selection.$from.depth; depth > 0; depth -= 1) {
    if (selection.$from.node(depth).type.name === "table") return true;
  }
  return false;
}

function addsTable(tr: Transaction): boolean {
  return tr.steps.some((step) => {
    const slice = (step as { slice?: Slice }).slice;
    let found = false;
    slice?.content.descendants((node) => {
      if (node.type.name === "table") found = true;
      return !found;
    });
    slice?.content.forEach((node) => {
      if (node.type.name === "table") found = true;
    });
    return found;
  });
}

/**
 * Y4: no table inside a table. Pasting into a cell brings a table's text without its grid, and
 * a local change that would nest one is refused. Changes from other editors are never refused:
 * dropping them would lose their work (Y3).
 */
export function noNestedTablesPlugin(): Plugin {
  return new Plugin({
    key: new PluginKey("noNestedTables"),
    props: {
      transformPasted(slice, view) {
        if (!insideTable(view.state.selection)) return slice;
        return new Slice(flattenTables(slice.content), 0, 0);
      },
    },
    filterTransaction(tr, state) {
      if (!tr.docChanged || tr.getMeta(REMOTE_META) !== undefined || !addsTable(tr)) return true;
      return nestedTables(tr.doc) <= nestedTables(state.doc);
    },
  });
}

export const NoNestedTables = Extension.create({
  name: "noNestedTables",
  addProseMirrorPlugins() {
    return [noNestedTablesPlugin()];
  },
});
