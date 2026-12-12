import { ApiError } from "@secondbrain/api-client";
import { useApi, useIdempotentMutation } from "@secondbrain/api-client/react";
import { useMutation } from "@tanstack/react-query";
import { Button, Card, Input, Text } from "@secondbrain/ui";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { View } from "react-native";

import { useSession } from "./session";
import { fromApiError, MIN_PASSWORD_CHARS, MAX_PASSWORD_CHARS, username } from "./validation";

/**
 * The account in Settings (PRD HS6, AK6): the username, which can be changed (the old one stays
 * the user's for 30 days), the e-mail address, a password change and sign-out.
 */
export function AccountCard() {
  const { t } = useTranslation();
  const { state, signOut } = useSession();
  if (state.status !== "signedIn") return null;
  return (
    <Card className="gap-4">
      <View className="gap-1">
        <Text variant="small" weight={600}>
          {t("settings.account")}
        </Text>
        <Text variant="section">@{state.user.username}</Text>
        <Text tone="muted">{state.user.email}</Text>
      </View>
      <UsernameForm current={state.user.username} />
      <PasswordForm />
      <Button
        title={t("auth.session.signOut")}
        variant="dangerOutline"
        className="self-start"
        onPress={() => void signOut()}
      />
    </Card>
  );
}

function UsernameForm({ current }: { current: string }) {
  const { t } = useTranslation();
  const api = useApi();
  const { updateUser } = useSession();
  const [name, setName] = useState(current);
  const [checked, setChecked] = useState<string | undefined>();
  const [saved, setSaved] = useState(false);
  const change = useIdempotentMutation(
    (value: string, idempotencyKey: string) =>
      api.me.update({ username: value }, { idempotencyKey }),
    {
      onSuccess: (user) => {
        updateUser(user);
        setName(user.username);
        setSaved(true);
      },
    },
  );
  const serverError = change.isError ? fromApiError(change.error, "other") : null;
  const error = checked ?? serverError?.fields.username ?? serverError?.form ?? undefined;
  const unchanged = name.trim() === current;
  const submit = () => {
    const problem = username(name);
    setChecked(problem);
    if (problem === undefined && !unchanged) change.mutate(name.trim());
  };
  return (
    <View className="gap-2">
      <Input
        label={t("settings.username.label")}
        hint={t("settings.username.hint")}
        value={name}
        onChangeText={(value) => {
          setName(value);
          setChecked(undefined);
          setSaved(false);
          change.reset();
        }}
        autoCapitalize="none"
        autoCorrect={false}
        error={error}
        onSubmitEditing={submit}
      />
      {saved ? <Text tone="success">{t("settings.username.saved")}</Text> : null}
      <Button
        title={t("settings.username.save")}
        variant="secondary"
        className="self-start"
        loading={change.isPending}
        disabled={change.isPending || unchanged}
        onPress={submit}
      />
    </View>
  );
}

function PasswordForm() {
  const { t } = useTranslation();
  const api = useApi();
  const [current, setCurrent] = useState("");
  const [next, setNext] = useState("");
  const [checked, setChecked] = useState<{ current?: string; next?: string }>({});
  const [saved, setSaved] = useState(false);
  const change = useMutation({
    mutationFn: (body: { current_password: string; new_password: string }) =>
      api.auth.changePassword(body),
    onSuccess: () => {
      setCurrent("");
      setNext("");
      setSaved(true);
    },
  });
  const serverFields = change.error instanceof ApiError ? change.error.fields : {};
  const currentError =
    checked.current ??
    (serverFields.current_password !== undefined ? t("settings.password.wrong") : undefined);
  const nextError =
    checked.next ??
    (serverFields.new_password !== undefined ? t("auth.validation.passwordShort") : undefined);
  const failed =
    change.isError && currentError === undefined && nextError === undefined
      ? t("settings.password.failed")
      : null;
  const submit = () => {
    const problems = {
      current: current.length === 0 ? t("auth.validation.required") : undefined,
      next:
        next.length === 0
          ? t("auth.validation.required")
          : [...next].length < MIN_PASSWORD_CHARS
            ? t("auth.validation.passwordShort")
            : [...next].length > MAX_PASSWORD_CHARS
              ? t("auth.validation.passwordLong")
              : undefined,
    };
    setChecked(problems);
    if (problems.current === undefined && problems.next === undefined) {
      change.mutate({ current_password: current, new_password: next });
    }
  };
  const edited = () => {
    setChecked({});
    setSaved(false);
    change.reset();
  };
  return (
    <View className="gap-2">
      <Text variant="small" weight={600}>
        {t("settings.password.title")}
      </Text>
      <Input
        label={t("settings.password.current")}
        value={current}
        onChangeText={(value) => {
          setCurrent(value);
          edited();
        }}
        secureTextEntry
        autoComplete="current-password"
        error={currentError}
      />
      <Input
        label={t("settings.password.new")}
        value={next}
        onChangeText={(value) => {
          setNext(value);
          edited();
        }}
        secureTextEntry
        autoComplete="new-password"
        error={nextError}
        onSubmitEditing={submit}
      />
      {saved ? <Text tone="success">{t("settings.password.saved")}</Text> : null}
      {failed === null ? null : <Text tone="danger">{failed}</Text>}
      <Button
        title={t("settings.password.save")}
        variant="secondary"
        className="self-start"
        loading={change.isPending}
        disabled={change.isPending}
        onPress={submit}
      />
    </View>
  );
}
