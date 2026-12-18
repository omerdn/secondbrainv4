// Writes `web-page.bin`: a page made by the web editor's own pieces (TipTap schema, y-prosemirror,
// Yjs), as it saves pages. The schema repeats `apps/client/src/lib/editor/schema.ts`; only the
// attributes matter here. Run from the repository root:
//   node client/crates/editor/tests/fixtures/make-page.cjs "$PWD/apps/client" > client/crates/editor/tests/fixtures/web-page.bin
const path = require("path");
const base = process.argv[2];
const kit = path.dirname(require.resolve("@tiptap/starter-kit", { paths: [base] }));
const req = (m) => require(require.resolve(m, { paths: [base, kit] }));
const { getSchema, Extension, Node } = req("@tiptap/core");
const StarterKit = req("@tiptap/starter-kit").default;
const { TaskItem, TaskList } = req("@tiptap/extension-list");
const { TableKit } = req("@tiptap/extension-table");
const collab = path.dirname(require.resolve("@tiptap/extension-collaboration", { paths: [base] }));
const yt = require(require.resolve("@tiptap/y-tiptap", { paths: [collab] }));
const Y = require(
  require.resolve("yjs", { paths: [require.resolve("@tiptap/y-tiptap", { paths: [collab] })] }),
);
const Server = Extension.create({
  name: "serverLineAttributes",
  addGlobalAttributes() {
    return [
      { types: ["paragraph"], attributes: { blockId: { default: null }, date: { default: null } } },
    ];
  },
});
const Embed = Node.create({
  name: "embed",
  group: "block",
  atom: true,
  addAttributes() {
    return { src: { default: null }, provider: { default: null }, url: { default: null } };
  },
});
const Card = Node.create({
  name: "linkPreview",
  group: "block",
  atom: true,
  addAttributes() {
    return {
      url: { default: null },
      title: { default: null },
      description: { default: null },
      image: { default: null },
      site: { default: null },
    };
  },
});
const schema = getSchema([
  StarterKit.configure({ undoRedo: false }),
  TaskList,
  TaskItem.configure({ nested: true }),
  TableKit.configure({ table: { resizable: false } }),
  Server,
  Embed,
  Card,
]);
const t = (text, marks) => (marks ? { type: "text", text, marks } : { type: "text", text });
const p = (content, attrs) => ({ type: "paragraph", attrs, content });
const page = {
  type: "doc",
  content: [
    { type: "heading", attrs: { level: 1 }, content: [t("Haftalık plan")] },
    p([
      t("Düz, "),
      t("kalın", [{ type: "bold" }]),
      t(" ve "),
      t("eğik altı çizili", [{ type: "italic" }, { type: "underline" }]),
      t(", "),
      t("üstü çizili", [{ type: "strike" }]),
      t(", "),
      t("kod", [{ type: "code" }]),
      t(" ve "),
      t("bağlantı", [
        {
          type: "link",
          attrs: {
            href: "https://example.com/a?b=1",
            target: "_blank",
            rel: "noopener noreferrer nofollow",
            class: null,
            title: null,
          },
        },
      ]),
      { type: "hardBreak" },
      t("ikinci satır 🙂"),
    ]),
    p([t("2026-12-17 · Koşu 5 km")], {
      blockId: "0b8a3c2e-5d1f-4c55-9a51-7f0f5d1c9e11",
      date: "2026-12-17",
    }),
    {
      type: "bulletList",
      content: [
        {
          type: "listItem",
          content: [
            p([t("bir")]),
            { type: "bulletList", content: [{ type: "listItem", content: [p([t("iç içe")])] }] },
          ],
        },
        { type: "listItem", content: [p([t("iki")])] },
      ],
    },
    {
      type: "orderedList",
      attrs: { start: 3, type: null },
      content: [
        { type: "listItem", content: [p([t("üç")])] },
        { type: "listItem", content: [p([t("dört")])] },
      ],
    },
    {
      type: "taskList",
      content: [
        { type: "taskItem", attrs: { checked: true }, content: [p([t("bitti")])] },
        { type: "taskItem", attrs: { checked: false }, content: [p([t("bekliyor")])] },
      ],
    },
    { type: "blockquote", content: [p([t("alıntı")])] },
    {
      type: "codeBlock",
      attrs: { language: "rust" },
      content: [t('fn main() {\n    println!("ı");\n}')],
    },
    { type: "horizontalRule" },
    {
      type: "table",
      content: [
        {
          type: "tableRow",
          content: [
            {
              type: "tableHeader",
              attrs: { colspan: 1, rowspan: 1, colwidth: null },
              content: [p([t("Gün")])],
            },
            {
              type: "tableHeader",
              attrs: { colspan: 1, rowspan: 1, colwidth: [120] },
              content: [p([t("Not")])],
            },
          ],
        },
        {
          type: "tableRow",
          content: [
            {
              type: "tableCell",
              attrs: { colspan: 2, rowspan: 1, colwidth: null },
              content: [p([t("Pazartesi")])],
            },
          ],
        },
      ],
    },
    {
      type: "embed",
      attrs: {
        src: "https://www.youtube-nocookie.com/embed/abc",
        provider: "youtube",
        url: "https://youtu.be/abc",
      },
    },
    {
      type: "linkPreview",
      attrs: {
        url: "https://example.com",
        title: "Örnek",
        description: "Bir site",
        image: null,
        site: "example.com",
      },
    },
    p([]),
  ],
};
schema.nodeFromJSON(page).check();
const doc = new Y.Doc();
yt.prosemirrorJSONToYXmlFragment(schema, page, doc.getXmlFragment("default"));
// Someone also typed after the fact, as a live session leaves it.
doc.transact(() => {
  const first = doc.getXmlFragment("default").get(1).get(0);
  first.insert(0, "Önce ");
});
process.stdout.write(Buffer.from(Y.encodeStateAsUpdate(doc)));
