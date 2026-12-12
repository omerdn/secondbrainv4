import { type ComponentRef, type ReactNode, type Ref, useId, useRef, useState } from "react";
import { Pressable, TextInput, type TextInputProps, View, type ViewStyle } from "react-native";

import { cx } from "../cx";
import { useEffects } from "../effects";
import { fontFor } from "../fonts";
import { webTransition } from "../interaction";
import { useScheme } from "../ThemeProvider";
import { themes } from "../tokens";
import { Icon } from "./IconButton";
import { Text } from "./Text";

export interface InputProps extends Omit<TextInputProps, "style"> {
  label: string;
  /** Keeps the label for screen readers only (e.g. a title field with a placeholder). */
  hideLabel?: boolean;
  /** Help text under the field; replaced by `error` when that is set. */
  hint?: string;
  /** Validation message (e.g. a server field error). Marks the field invalid. */
  error?: string | null;
  className?: string;
  /** A control beside the field, e.g. a calendar button (T7.7.10). */
  trailing?: ReactNode;
  /** React 19 passes `ref` as a prop. */
  ref?: Ref<ComponentRef<typeof TextInput>>;
}

/**
 * Labelled text field with the design's states: empty, hover (looks only), focus (2 px green
 * border and a soft ring), filled, error (2 px red border, message with an icon) and disabled.
 * `multiline` makes it a {@link Textarea}.
 */
export function Input({
  label,
  hideLabel = false,
  hint,
  error,
  className,
  editable,
  trailing,
  multiline,
  ref,
  onFocus,
  onBlur,
  ...rest
}: InputProps) {
  const id = useId();
  const c = themes[useScheme()];
  const fx = useEffects();
  const [focused, setFocused] = useState(false);
  const [hovered, setHovered] = useState(false);
  const own = useRef<ComponentRef<typeof TextInput> | null>(null);
  const invalid = typeof error === "string" && error.length > 0;
  const disabled = editable === false;
  const message = invalid ? error : hint;
  const thick = invalid || focused;
  const box: ViewStyle = {
    minHeight: multiline === true ? 96 : 48,
    borderRadius: 12,
    borderWidth: thick ? 2 : 1,
    // One px less padding with the 2 px border, so the text does not move.
    paddingHorizontal: thick ? 13 : 14,
    borderColor: invalid
      ? c.danger
      : focused
        ? c.primary
        : disabled
          ? c["segmented-bg"]
          : hovered
            ? c["border-hover"]
            : c.border,
    backgroundColor: disabled ? c.bg : hovered && !focused ? c["surface-hover"] : c.surface,
    boxShadow: focused && !invalid ? fx.inputFocusRing : undefined,
    ...webTransition(),
  };
  const field = (
    <Pressable
      focusable={false}
      accessible={false}
      onPress={() => own.current?.focus()}
      onHoverIn={() => setHovered(true)}
      onHoverOut={() => setHovered(false)}
      style={box}
      className={multiline === true ? "py-2.5" : "justify-center"}
    >
      <TextInput
        ref={(node) => {
          own.current = node;
          if (typeof ref === "function") ref(node);
          else if (ref !== null && ref !== undefined) ref.current = node;
        }}
        accessibilityLabel={label}
        accessibilityLabelledBy={`${id}-label`}
        accessibilityHint={message}
        aria-invalid={invalid}
        editable={editable}
        multiline={multiline}
        textAlignVertical={multiline === true ? "top" : "center"}
        placeholderTextColor={c["ink-subtle"]}
        onFocus={(e) => {
          setFocused(true);
          onFocus?.(e);
        }}
        onBlur={(e) => {
          setFocused(false);
          onBlur?.(e);
        }}
        style={[
          {
            fontFamily: fontFor("body", 400),
            fontSize: 15,
            lineHeight: 24,
            color: disabled ? c["ink-inactive"] : c.ink,
            minHeight: multiline === true ? 72 : undefined,
          },
          // The box draws focus; no second browser outline inside it.
          { outlineStyle: "none" } as object,
        ]}
        {...rest}
      />
    </Pressable>
  );
  return (
    <View className={cx(className)} style={{ gap: 6 }}>
      <Text
        variant="small"
        weight={600}
        tone="strong"
        nativeID={`${id}-label`}
        className={cx(hideLabel && "absolute h-px w-px overflow-hidden opacity-0")}
      >
        {label}
      </Text>
      {trailing === undefined ? (
        field
      ) : (
        <View className="flex-row items-center gap-2">
          <View className="flex-1">{field}</View>
          {trailing}
        </View>
      )}
      {message !== undefined ? (
        <View className="flex-row items-center" style={{ gap: 6 }}>
          {invalid ? <Icon icon="warning" size={16} color={c["danger-ink"]} /> : null}
          <Text
            variant="meta"
            weight={invalid ? 600 : 500}
            tone={invalid ? "danger" : "muted"}
            accessibilityLiveRegion={invalid ? "polite" : "none"}
          >
            {message}
          </Text>
        </View>
      ) : null}
    </View>
  );
}

export type TextareaProps = Omit<InputProps, "multiline">;

/** A multi-line {@link Input} (notes, descriptions). */
export function Textarea(props: TextareaProps) {
  return <Input {...props} multiline />;
}

export interface HeadlineInputProps extends Omit<TextInputProps, "style"> {
  /** Accessible name; the placeholder is what is seen. */
  label: string;
  error?: string | null | undefined;
}

/** The name of the thing being made, typed large on a single underline (design "Yeni görev"). */
export function HeadlineInput({ label, error, onFocus, onBlur, ...rest }: HeadlineInputProps) {
  const c = themes[useScheme()];
  const [focused, setFocused] = useState(false);
  const invalid = typeof error === "string" && error.length > 0;
  return (
    <View style={{ gap: 6 }}>
      <TextInput
        accessibilityLabel={label}
        aria-invalid={invalid}
        placeholderTextColor={c["ink-subtle"]}
        onFocus={(e) => {
          setFocused(true);
          onFocus?.(e);
        }}
        onBlur={(e) => {
          setFocused(false);
          onBlur?.(e);
        }}
        style={[
          {
            height: 52,
            borderBottomWidth: 2,
            borderColor: invalid ? c.danger : focused ? c.primary : c["border-strong"],
            fontFamily: fontFor("display", 600),
            fontSize: 24,
            color: c.ink,
            ...webTransition(),
          },
          // The underline draws focus.
          { outlineStyle: "none" } as object,
        ]}
        {...rest}
      />
      {invalid ? (
        <Text variant="meta" tone="danger" accessibilityRole="alert">
          {error}
        </Text>
      ) : null}
    </View>
  );
}
