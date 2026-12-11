import { getSchema } from "@tiptap/react";
import { EditorState, TextSelection } from "@tiptap/pm/state";

import { pageExtensions } from "@/lib/editor/schema";
import { slashLabels } from "@/lib/editor/slashLabels";
import {
  nextSlashState,
  SLASH_BLOCKS,
  slashEntries,
  slashKey,
  slashMatch,
  type SlashState,
} from "@/lib/editor/slashMenu";
import { REMOTE_META } from "@/lib/editor/tables";
import { i18n } from "@/lib/i18n";

const schema = getSchema(pageExtensions());
const CLOSED: SlashState = { match: null, index: 0, dismissed: null };

/** A page with one block of `text` and the cursor at its end. */
const page = (text: string, block = "paragraph") => {
  const doc = schema.node("doc", null, [
    schema.node(block, null, text === "" ? [] : [schema.text(text)]),
  ]);
  const state = EditorState.create({ schema, doc });
  return state.apply(state.tr.setSelection(TextSelection.atEnd(doc)));
};

beforeEach(async () => {
  await i18n.changeLanguage("tr");
});

describe('the "/" block menu (Y4, T7.8.13)', () => {
  it("finds the word after a slash at the start of a line or after a space", () => {
    expect(slashMatch(page("/"))).toEqual({ from: 1, to: 2, query: "" });
    expect(slashMatch(page("not /baş"))).toEqual({ from: 5, to: 9, query: "baş" });
  });

  it("leaves paths, addresses, finished words and code alone", () => {
    for (const text of ["", "ve/veya", "https://", "/başlık sonra"]) {
      expect(slashMatch(page(text))).toBeNull();
    }
    expect(slashMatch(page("/", "codeBlock"))).toBeNull();
  });

  it("filters by the start of any word, with or without Turkish letters", () => {
    const labels = slashLabels(i18n.t);
    const at = { inTable: false, canLinkItem: true };
    expect(slashEntries("", labels, at)).toEqual([...SLASH_BLOCKS, "linkItem"]);
    expect(slashEntries("basl", labels, at)).toEqual(["h1", "h2"]);
    expect(slashEntries("ALINTI", labels, at)).toEqual(["blockquote"]);
    expect(slashEntries("liste", labels, at)).toEqual(["bulletList", "orderedList"]);
    expect(slashEntries("yok", labels, at)).toEqual([]);
  });

  it("offers no table inside a table (Y4) and no linking without LINK (V4)", () => {
    const entries = slashEntries("", slashLabels(i18n.t), { inTable: true, canLinkItem: false });
    expect(entries).not.toContain("table");
    expect(entries).not.toContain("linkItem");
  });

  it("opens on the person's own typing, not on a cursor move or someone else's (Y3)", () => {
    const before = page("");
    const typed = before.tr.insertText("/");
    expect(nextSlashState(typed, CLOSED, before.apply(typed)).match?.query).toBe("");
    const remote = before.tr.insertText("/").setMeta(REMOTE_META, {});
    expect(nextSlashState(remote, CLOSED, before.apply(remote)).match).toBeNull();
    const old = page("/");
    const moved = old.tr.setSelection(TextSelection.atEnd(old.doc));
    expect(nextSlashState(moved, CLOSED, old.apply(moved)).match).toBeNull();
  });

  it("stays closed after Esc until that slash is gone", () => {
    let state = page("");
    let slash = CLOSED;
    const type = (text: string) => {
      const tr = state.tr.insertText(text);
      state = state.apply(tr);
      slash = nextSlashState(tr, slash, state);
    };
    type("/");
    expect(slash.match).not.toBeNull();
    slash = nextSlashState(state.tr.setMeta(slashKey, { type: "dismiss" }), slash, state);
    expect(slash.match).toBeNull();
    type("b");
    expect(slash.match).toBeNull();
    type(" ");
    type("/");
    expect(slash.match).not.toBeNull();
  });

  it("goes back to the first entry when the word changes", () => {
    const before = page("/");
    const open: SlashState = { match: slashMatch(before), index: 3, dismissed: null };
    const tr = before.tr.insertText("a");
    expect(nextSlashState(tr, open, before.apply(tr)).index).toBe(0);
  });
});
