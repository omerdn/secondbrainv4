import {
  createContext,
  type ReactNode,
  useCallback,
  useContext,
  useMemo,
  useRef,
  useState,
} from "react";

import { useShortcuts } from "@/lib/shortcuts";

import { CreateHost } from "./CreateHost";
import type { CreateKind } from "./kinds";

interface CreateApi {
  /** Opens the creation window of `kind`; a task may start with a title (PRD H7). */
  open: (kind: CreateKind, options?: { title?: string }) => void;
  /**
   * A screen with its own quick add (Today) takes the "N" shortcut while it is shown: N then
   * focuses that field instead of opening a window (PRD H7). Returns the release function.
   */
  claimShortcut: (focus: () => void) => () => void;
}

const CreateContext = createContext<CreateApi>({
  open: () => undefined,
  claimShortcut: () => () => undefined,
});

/** "Yeni ekle" for the whole signed-in app (PRD UX6, H7): the windows, the N and R shortcuts. */
export function CreateProvider({ children }: { children: ReactNode }) {
  const [state, setState] = useState<{ kind: CreateKind; title?: string } | null>(null);
  const claimed = useRef<(() => void) | null>(null);
  const open = useCallback((kind: CreateKind, options?: { title?: string }) => {
    setState(options?.title === undefined ? { kind } : { kind, title: options.title });
  }, []);
  const claimShortcut = useCallback((focus: () => void) => {
    claimed.current = focus;
    return () => {
      if (claimed.current === focus) claimed.current = null;
    };
  }, []);
  useShortcuts({
    new: () => {
      if (claimed.current !== null) claimed.current();
      else open("task");
    },
    routine: () => {
      open("routine");
    },
  });
  const api = useMemo(() => ({ open, claimShortcut }), [open, claimShortcut]);
  return (
    <CreateContext.Provider value={api}>
      {children}
      <CreateHost
        kind={state?.kind ?? null}
        {...(state?.title === undefined ? {} : { title: state.title })}
        onClose={() => {
          setState(null);
        }}
      />
    </CreateContext.Provider>
  );
}

/** Opens creation windows from anywhere inside {@link CreateProvider}. */
export function useCreate(): CreateApi {
  return useContext(CreateContext);
}
