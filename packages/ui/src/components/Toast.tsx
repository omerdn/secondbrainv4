import {
  createContext,
  type ReactNode,
  useCallback,
  useContext,
  useEffect,
  useId,
  useMemo,
  useReducer,
  useRef,
  useState,
} from "react";
import { Pressable, View } from "react-native";
import { useSafeAreaInsets } from "react-native-safe-area-context";

import { useEffects } from "../effects";
import { pressState, webTransition } from "../interaction";
import { useScheme } from "../ThemeProvider";
import { themes } from "../tokens";
import { Icon } from "./IconButton";
import { Text } from "./Text";

export type ToastTone = "info" | "success" | "danger";

/** One action on the toast, e.g. "Geri al" after completing something. */
export interface ToastActionButton {
  label: string;
  onPress: () => void;
}

export interface ToastInput {
  message: string;
  tone?: ToastTone;
  /** Milliseconds before it disappears. */
  duration?: number;
  action?: ToastActionButton;
}

export interface ToastItem {
  id: number;
  message: string;
  tone: ToastTone;
  duration: number;
  action?: ToastActionButton;
}

/** Toasts shown at once; older ones are dropped. */
export const MAX_TOASTS = 3;
/** Design: bottom centre, 5 seconds; the pointer over it stops the clock. */
export const DEFAULT_TOAST_DURATION = 5000;

export type ToastAction = { type: "show"; toast: ToastItem } | { type: "dismiss"; id: number };

/** Toast queue (pure; see tests). */
export function toastReducer(state: readonly ToastItem[], action: ToastAction): ToastItem[] {
  switch (action.type) {
    case "show":
      return [...state, action.toast].slice(-MAX_TOASTS);
    case "dismiss":
      return state.filter((t) => t.id !== action.id);
  }
}

interface ToastApi {
  show: (toast: ToastInput) => number;
  dismiss: (id: number) => void;
}

const ToastContext = createContext<ToastApi | null>(null);

interface ToastStack {
  toasts: readonly ToastItem[];
  dismiss: (id: number) => void;
  /** The windows open over the app, oldest first; the toasts show in the last one. */
  outlets: readonly string[];
  enter: (outlet: string) => void;
  leave: (outlet: string) => void;
}

const ToastStackContext = createContext<ToastStack | null>(null);

/** Shows transient messages: `const toast = useToast(); toast.show({ message })`. */
export function useToast(): ToastApi {
  const api = useContext(ToastContext);
  if (api === null) {
    throw new Error("useToast must be used inside <ToastProvider>");
  }
  return api;
}

function ToastView({ toast, onDismiss }: { toast: ToastItem; onDismiss: (id: number) => void }) {
  const c = themes[useScheme()];
  const fx = useEffects();
  const [paused, setPaused] = useState(false);
  const left = useRef(toast.duration);
  useEffect(() => {
    if (paused) return;
    const started = Date.now();
    const timer = setTimeout(() => onDismiss(toast.id), left.current);
    return () => {
      clearTimeout(timer);
      left.current -= Date.now() - started;
    };
  }, [paused, toast.id, onDismiss]);
  // `info` sits on the page surface (e.g. "Bağlantı koptu"); results sit on the inverse one.
  const inverse = toast.tone !== "info";
  return (
    <Pressable
      accessibilityRole="alert"
      accessibilityLiveRegion={toast.tone === "danger" ? "assertive" : "polite"}
      onPress={() => onDismiss(toast.id)}
      onHoverIn={() => setPaused(true)}
      onHoverOut={() => setPaused(false)}
      className="w-full max-w-md flex-row items-center"
      style={{
        gap: 10,
        borderRadius: 14,
        paddingVertical: 10,
        paddingLeft: 14,
        paddingRight: toast.action === undefined ? 14 : 10,
        backgroundColor: inverse ? c.inverse : c.surface,
        boxShadow: inverse ? fx.shadowToast : fx.shadowPopover,
      }}
    >
      <Icon
        icon={
          toast.tone === "success"
            ? "confirm"
            : toast.tone === "danger"
              ? "warning"
              : "notifications"
        }
        size={18}
        color={
          toast.tone === "success"
            ? c["inverse-accent"]
            : toast.tone === "danger"
              ? c.danger
              : c["ink-muted"]
        }
      />
      <Text
        variant="small"
        tone="inherit"
        className="flex-1"
        style={{ color: inverse ? c["on-inverse"] : c.ink }}
      >
        {toast.message}
      </Text>
      {toast.action !== undefined ? (
        <Pressable
          accessibilityRole="button"
          accessibilityLabel={toast.action.label}
          onPress={() => {
            toast.action?.onPress();
            onDismiss(toast.id);
          }}
          hitSlop={6}
          style={(state) => ({
            height: 32,
            justifyContent: "center",
            paddingHorizontal: 10,
            borderRadius: 8,
            backgroundColor: inverse ? c["inverse-2"] : c["surface-2"],
            opacity: pressState(state).pressed ? 0.8 : 1,
            ...webTransition(),
          })}
        >
          <Text
            variant="meta"
            weight={700}
            tone="inherit"
            style={{ color: inverse ? c["inverse-accent"] : c["primary-ink"] }}
          >
            {toast.action.label}
          </Text>
        </Pressable>
      ) : null}
    </Pressable>
  );
}

function ToastList({ stack, bottom }: { stack: ToastStack; bottom: number }) {
  const insets = useSafeAreaInsets();
  return (
    <View
      pointerEvents="box-none"
      className="absolute left-0 right-0 items-center gap-2 px-4"
      style={{ bottom: insets.bottom + bottom }}
    >
      {stack.toasts.map((toast) => (
        <ToastView key={toast.id} toast={toast} onDismiss={stack.dismiss} />
      ))}
    </View>
  );
}

/**
 * Where toasts show while a window is open: a `Modal` is drawn over the app, so the window has
 * to host them itself. Without a provider it draws nothing.
 */
export function ToastOutlet({ bottom = 16 }: { bottom?: number }) {
  const id = useId();
  const stack = useContext(ToastStackContext);
  const enter = stack?.enter;
  const leave = stack?.leave;
  useEffect(() => {
    enter?.(id);
    return () => leave?.(id);
  }, [id, enter, leave]);
  if (stack === null || stack.outlets.at(-1) !== id) return null;
  return <ToastList stack={stack} bottom={bottom} />;
}

/** Hosts the toast stack above the app content, clear of the home indicator. */
export function ToastProvider({ children }: { children: ReactNode }) {
  const [toasts, dispatch] = useReducer(toastReducer, []);
  const nextId = useRef(1);
  const [outlets, setOutlets] = useState<readonly string[]>([]);
  const enter = useCallback((id: string) => setOutlets((all) => [...all, id]), []);
  const leave = useCallback((id: string) => setOutlets((all) => all.filter((o) => o !== id)), []);

  const dismiss = useCallback((id: number) => dispatch({ type: "dismiss", id }), []);
  const show = useCallback((input: ToastInput) => {
    const id = nextId.current++;
    dispatch({
      type: "show",
      toast: {
        id,
        message: input.message,
        tone: input.tone ?? "info",
        duration: input.duration ?? DEFAULT_TOAST_DURATION,
        ...(input.action === undefined ? {} : { action: input.action }),
      },
    });
    return id;
  }, []);
  const api = useMemo(() => ({ show, dismiss }), [show, dismiss]);
  const stack = useMemo(
    () => ({ toasts, dismiss, outlets, enter, leave }),
    [toasts, dismiss, outlets, enter, leave],
  );

  return (
    <ToastContext.Provider value={api}>
      <ToastStackContext.Provider value={stack}>
        {children}
        {outlets.length === 0 ? <ToastList stack={stack} bottom={16} /> : null}
      </ToastStackContext.Provider>
    </ToastContext.Provider>
  );
}
