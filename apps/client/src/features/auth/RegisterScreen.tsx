import { useApi } from "@secondbrain/api-client/react";
import type { RegisterRequest } from "@secondbrain/api-types";
import { Button, Input } from "@secondbrain/ui";
import { useMutation } from "@tanstack/react-query";
import { useRouter } from "expo-router";
import { useState } from "react";
import { View } from "react-native";
import { useTranslation } from "react-i18next";

import { platformLabel } from "@/lib/app-info";

import { AuthScaffold, FormMessage } from "./AuthScaffold";
import { ConsentCheckbox, acceptancesOf, consentHref, useLegalDocuments } from "./legal";
import { ProviderButtons } from "./ProviderButtons";
import { useSession } from "./session";
import { type FieldErrors, fromApiError, hasErrors, validateRegister } from "./validation";

/** E-mail + password registration with a username (HS1, AK6); the account is signed in right away. */
export function RegisterScreen() {
  const { t } = useTranslation();
  const api = useApi();
  const session = useSession();
  const router = useRouter();

  const [username, setUsername] = useState("");
  const [email, setEmail] = useState("");
  const [password, setPassword] = useState("");
  const [errors, setErrors] = useState<FieldErrors>({});
  const [formError, setFormError] = useState<string | null>(null);
  const [accepted, setAccepted] = useState(false);
  const [consentError, setConsentError] = useState<string | null>(null);
  const documents = useLegalDocuments();
  const register = useMutation({
    mutationFn: (body: RegisterRequest) => api.auth.register(body),
  });

  const submit = async () => {
    const found = validateRegister({ email, password, username });
    setErrors(found);
    setFormError(null);
    setConsentError(accepted ? null : t("auth.legal.required"));
    if (hasErrors(found) || !accepted || !documents.data) return;
    try {
      const response = await register.mutateAsync({
        accepted_legal: acceptancesOf(documents.data),
        username: username.trim(),
        email: email.trim(),
        password,
        client: session.client,
        device: platformLabel(),
      });
      await session.signedIn(response);
    } catch (error) {
      const mapped = fromApiError(error, "register");
      setErrors(mapped.fields);
      setFormError(mapped.form);
    }
  };

  return (
    <AuthScaffold title={t("auth.register.title")}>
      <Input
        label={t("auth.username")}
        value={username}
        onChangeText={setUsername}
        error={errors.username}
        hint={t("auth.usernameHint")}
        autoCapitalize="none"
        autoCorrect={false}
        maxLength={30}
        autoComplete="username-new"
        textContentType="nickname"
      />
      <Input
        label={t("auth.email")}
        value={email}
        onChangeText={setEmail}
        error={errors.email}
        autoCapitalize="none"
        autoComplete="email"
        keyboardType="email-address"
        textContentType="username"
        inputMode="email"
      />
      <Input
        label={t("auth.password")}
        value={password}
        onChangeText={setPassword}
        error={errors.password}
        hint={t("auth.passwordHint")}
        secureTextEntry
        autoComplete="new-password"
        textContentType="newPassword"
        onSubmitEditing={() => void submit()}
      />
      {documents.data ? (
        <ConsentCheckbox
          documents={documents.data}
          checked={accepted}
          onChange={setAccepted}
          error={consentError}
        />
      ) : null}
      <FormMessage message={formError} />
      <Button
        title={t("auth.register.submit")}
        loading={register.isPending}
        onPress={() => void submit()}
      />
      <ProviderButtons
        onSignedIn={session.signedIn}
        onConsent={(ticket) => router.push(consentHref(ticket))}
        onError={setFormError}
        disabled={register.isPending}
      />
      <View className="items-center">
        <Button
          title={`${t("auth.register.haveAccount")} ${t("auth.register.toLogin")}`}
          variant="ghost"
          onPress={() => router.replace("/login")}
        />
      </View>
    </AuthScaffold>
  );
}
