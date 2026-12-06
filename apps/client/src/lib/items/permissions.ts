import { ApiError } from "@secondbrain/api-client";
import { useApi } from "@secondbrain/api-client/react";
import type { AccessPermission } from "@secondbrain/api-types";
import { useQuery } from "@tanstack/react-query";

/**
 * The caller's permissions on an item (V11), shared with the "why do I see this" panel through
 * its query key. `undefined` while loading: an action that needs a permission stays hidden.
 */
export function useItemPermissions(
  id: string | undefined,
): readonly AccessPermission[] | undefined {
  const api = useApi();
  const access = useQuery({
    queryKey: ["item", id, "access"],
    queryFn: () => api.access.explanation(id ?? ""),
    enabled: id !== undefined,
  });
  return access.data?.permissions;
}

/** A delete the server refused because the caller is not the owner (V6, T7.7.5). */
export function isOwnerOnly(error: unknown): boolean {
  return error instanceof ApiError && error.status === 403;
}
