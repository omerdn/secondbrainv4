import { useApi, useIdempotentMutation } from "@secondbrain/api-client/react";
import type { Item, Notebook, NotebookPage } from "@secondbrain/api-types";
import { useQueryClient } from "@tanstack/react-query";
import { useState } from "react";
import { useTranslation } from "react-i18next";

import { attachTags, useAttachWarning } from "@/lib/tags";

import { NameSheet } from "./NameSheet";

/** What the name sheet is open for. */
export type Naming =
  { kind: "notebook" } | { kind: "page"; notebook: Item } | { kind: "rename"; item: Item };

/**
 * Creating notebooks and pages and renaming them (PRD Y1), shared by the notebook list on phones
 * and the notebook workspace on wide screens (T7.6.13). Returns the opener and the sheet to draw.
 */
export function useNotebookNaming({
  onNotebookCreated,
  onPageCreated,
}: {
  onNotebookCreated: (notebook: Notebook) => void;
  onPageCreated: (page: NotebookPage) => void;
}) {
  const { t } = useTranslation();
  const api = useApi();
  const client = useQueryClient();
  const [naming, setNaming] = useState<Naming | null>(null);
  const refresh = async (notebook?: string) => {
    await client.invalidateQueries({ queryKey: ["notebooks"] });
    if (notebook !== undefined) {
      await client.invalidateQueries({ queryKey: ["notebook", notebook] });
    }
  };
  const warnUntagged = useAttachWarning();
  const createNotebook = useIdempotentMutation<Notebook, { title: string; tagIds: string[] }>(
    async ({ title, tagIds }, idempotencyKey) => {
      const notebook = await api.notebooks.create({ title }, { idempotencyKey });
      warnUntagged(await attachTags(api, notebook.item.id, tagIds, idempotencyKey));
      return notebook;
    },
    {
      onSuccess: async (notebook) => {
        await refresh();
        setNaming(null);
        onNotebookCreated(notebook);
      },
    },
  );
  const createPage = useIdempotentMutation<
    NotebookPage,
    { notebook: string; title: string; tagIds: string[] }
  >(
    async ({ notebook, title, tagIds }, idempotencyKey) => {
      const page = await api.notebooks.createPage(notebook, { title }, { idempotencyKey });
      warnUntagged(await attachTags(api, page.item.id, tagIds, idempotencyKey));
      return page;
    },
    {
      onSuccess: async (page) => {
        await refresh(page.notebook_id);
        setNaming(null);
        onPageCreated(page);
      },
    },
  );
  const rename = useIdempotentMutation<Item, { id: string; title: string }>(
    ({ id, title }, idempotencyKey) => api.items.update(id, { title }, { idempotencyKey }),
    {
      onSuccess: async (item) => {
        await refresh(item.id);
        setNaming(null);
      },
    },
  );
  const saving = createNotebook.isPending || createPage.isPending || rename.isPending;
  const failed = createNotebook.isError || createPage.isError || rename.isError;

  const start = (next: Naming) => {
    createNotebook.reset();
    createPage.reset();
    rename.reset();
    setNaming(next);
  };
  const submit = (title: string, tagIds: string[]) => {
    if (naming === null) return;
    if (naming.kind === "notebook") createNotebook.mutate({ title, tagIds });
    else if (naming.kind === "page")
      createPage.mutate({ notebook: naming.notebook.id, title, tagIds });
    else rename.mutate({ id: naming.item.id, title });
  };

  const sheet = (
    <NameSheet
      visible={naming !== null}
      title={
        naming?.kind === "notebook"
          ? t("notebooks.newNotebook")
          : naming?.kind === "page"
            ? t("notebooks.newPageIn", { notebook: naming.notebook.title })
            : t("notebooks.rename")
      }
      submitLabel={naming?.kind === "rename" ? t("notebooks.save") : t("notebooks.create")}
      initial={naming?.kind === "rename" ? naming.item.title : ""}
      saving={saving}
      failed={failed}
      withTags={naming?.kind === "notebook" || naming?.kind === "page"}
      onClose={() => {
        setNaming(null);
      }}
      onSubmit={submit}
    />
  );
  return { start, sheet, refresh };
}
