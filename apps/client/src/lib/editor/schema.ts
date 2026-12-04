import { TaskItem, TaskList } from "@tiptap/extension-list";
import { TableKit } from "@tiptap/extension-table";
import type { Schema } from "@tiptap/pm/model";
import { type AnyExtension, Extension, Node } from "@tiptap/react";
import StarterKit from "@tiptap/starter-kit";

import { isAllowedEmbed, safeImage, safeLink } from "./embeds";

/**
 * The page document schema (ADR-0019, T2.5.7, T4.2.2), shared by the web editor and the native
 * editor's WebView bundle (`editor-web/`). Both edit the same Yjs document, so they must know the
 * same nodes and marks: a node one side does not know is dropped when that side loads the page.
 * This file imports nothing from React Native, so the WebView bundle can include it.
 */

/**
 * The Yjs fragment holding the page body (ProseMirror document). The server reads the same
 * root for plain text, snapshots and process page lines (`notebooks::snapshots`).
 */
export const PAGE_FIELD = "default";

/** Paragraph attributes the server writes on process page lines (T3); the editor keeps them. */
export const SERVER_LINE_ATTRIBUTES = ["blockId", "date"] as const;

/**
 * Keeps the attributes the server writes on process page lines (T3: `blockId`, `date`), so
 * editing a line never drops its link to the entry.
 */
export const ServerLineAttributes = Extension.create({
  name: "serverLineAttributes",
  addGlobalAttributes() {
    return [
      {
        types: ["paragraph"],
        attributes: Object.fromEntries(
          SERVER_LINE_ATTRIBUTES.map((name) => [
            name,
            {
              default: null,
              parseHTML: (element: HTMLElement) => element.getAttribute(`data-${name}`),
              renderHTML: (attributes: Record<string, unknown>) => {
                const value = attributes[name];
                return typeof value === "string" ? { [`data-${name}`]: value } : {};
              },
            },
          ]),
        ),
      },
    ];
  },
});

/** An allowed provider's player (Y4); anything else stays a plain link. */
export const EmbedNode = Node.create({
  name: "embed",
  group: "block",
  atom: true,
  draggable: true,
  addAttributes() {
    return { src: { default: null }, provider: { default: null }, url: { default: null } };
  },
  parseHTML() {
    return [{ tag: "div[data-embed]" }];
  },
  renderHTML({ node }) {
    const { src, provider, url } = node.attrs as Record<string, unknown>;
    if (!isAllowedEmbed(src)) {
      const href = safeLink(url);
      return ["p", {}, href === null ? "" : ["a", { href, rel: "noopener noreferrer" }, href]];
    }
    return [
      "div",
      { "data-embed": typeof provider === "string" ? provider : "", class: "page-embed" },
      [
        "iframe",
        {
          src,
          loading: "lazy",
          sandbox: "allow-scripts allow-same-origin allow-popups allow-presentation",
          allow: "encrypted-media; picture-in-picture; fullscreen",
          referrerpolicy: "strict-origin-when-cross-origin",
          title: typeof provider === "string" ? provider : "embed",
        },
      ],
    ];
  },
});

/** A card for any other link (Y4): title, description, site, image. */
export const LinkPreviewNode = Node.create({
  name: "linkPreview",
  group: "block",
  atom: true,
  draggable: true,
  addAttributes() {
    return {
      url: { default: null },
      title: { default: null },
      description: { default: null },
      image: { default: null },
      site: { default: null },
    };
  },
  parseHTML() {
    return [{ tag: "a[data-link-preview]" }];
  },
  renderHTML({ node }) {
    const { url, title, description, image, site } = node.attrs as Record<string, unknown>;
    const href = safeLink(url) ?? "";
    const text = (value: unknown) => (typeof value === "string" ? value : "");
    const host = href === "" ? "" : new URL(href).host;
    const img = safeImage(image);
    const body = [
      "span",
      {},
      ["strong", {}, text(title) || href],
      ...(text(description) === "" ? [] : [["span", {}, text(description)]]),
      ["small", {}, text(site) || host],
    ];
    return [
      "a",
      {
        href,
        target: "_blank",
        rel: "noopener noreferrer nofollow",
        class: "page-link-card",
        "data-link-preview": "",
      },
      ...(img === null ? [] : [["img", { src: img, alt: "", referrerpolicy: "no-referrer" }]]),
      body,
    ];
  },
});

/** The page body's extensions in the web editor (collaboration comes on top). */
export function pageExtensions(): AnyExtension[] {
  return [
    // Yjs keeps the history; the editor's own undo stack would fight it.
    StarterKit.configure({ undoRedo: false }),
    TaskList,
    TaskItem.configure({ nested: true }),
    TableKit.configure({ table: { resizable: false } }),
    ServerLineAttributes,
    EmbedNode,
    LinkPreviewNode,
  ];
}

/**
 * The page schema's node and mark types with their attribute names, one line each and sorted.
 * Two editors with the same fingerprint read and write the same documents.
 */
export function schemaFingerprint(schema: Schema): string[] {
  const attrs = (spec: { attrs?: Record<string, unknown> | null }) =>
    Object.keys(spec.attrs ?? {})
      .sort()
      .join(",");
  return [
    ...Object.values(schema.nodes).map((node) => `node ${node.name}(${attrs(node.spec)})`),
    ...Object.values(schema.marks).map((mark) => `mark ${mark.name}(${attrs(mark.spec)})`),
  ].sort();
}
