import { useIdempotentMutation, useApi } from "@secondbrain/api-client/react";
import type { DateFormat } from "@secondbrain/api-types";
import { Button, Card, Text } from "@secondbrain/ui";
import { useTranslation } from "react-i18next";
import { type Href, useRouter } from "expo-router";
import { View } from "react-native";

import { AccountDeletionCard, DataExportCard } from "@/features/account";
import { ThemeSetting } from "@/features/appearance";
import { useSession } from "@/features/auth";
import { Screen } from "@/features/shell";
import { DATE_FORMATS, formatDayAs } from "@/lib/dates";
import { LANGUAGES, type Language, resolveLanguage } from "@/lib/i18n";
import { ModuleSwitches } from "@/lib/modules";

/** A day whose parts cannot be confused (31 > 12), to show each date format. */
const DATE_EXAMPLE = "2026-12-31";

/** Settings (more arrive with profile editing): account, language (T0.4.7), theme
 * (T7.6.16), date format (T7.7.10), add-on modules
 * (M1), sign-out. */
export default function Settings() {
  const { t } = useTranslation();
  const api = useApi();
  const { state, signOut, updateUser } = useSession();
  const router = useRouter();
  const current = state.status === "signedIn" ? resolveLanguage(state.user.locale) : null;
  const setLocale = useIdempotentMutation(
    (locale: Language, idempotencyKey: string) => api.me.update({ locale }, { idempotencyKey }),
    { onSuccess: updateUser },
  );
  const dateFormat = state.status === "signedIn" ? state.user.date_format : null;
  const setDateFormat = useIdempotentMutation(
    (date_format: DateFormat, idempotencyKey: string) =>
      api.me.update({ date_format }, { idempotencyKey }),
    { onSuccess: updateUser },
  );

  return (
    <Screen title={t("nav.settings")} width="form">
      {state.status === "signedIn" ? (
        <Card className="gap-3">
          <View className="gap-1">
            <Text variant="label">{t("settings.account")}</Text>
            <Text variant="heading">{state.user.display_name}</Text>
            <Text tone="muted">@{state.user.username}</Text>
            <Text tone="muted">{state.user.email}</Text>
          </View>
          <Button
            title={t("auth.session.signOut")}
            variant="dangerOutline"
            className="self-start"
            onPress={() => void signOut()}
          />
        </Card>
      ) : null}
      <Card className="gap-3">
        <Text variant="label">{t("settings.language")}</Text>
        <View className="flex-row gap-2" accessibilityRole="radiogroup">
          {LANGUAGES.map((language) => (
            <Button
              key={language}
              title={t(`settings.languages.${language}`)}
              variant={current === language ? "primary" : "secondary"}
              accessibilityRole="radio"
              accessibilityState={{ checked: current === language }}
              loading={setLocale.isPending && setLocale.variables === language}
              onPress={() => {
                if (current !== language) setLocale.mutate(language);
              }}
            />
          ))}
        </View>
        {setLocale.isError ? <Text tone="danger">{t("settings.languageFailed")}</Text> : null}
      </Card>
      {state.status === "signedIn" ? (
        <Card className="gap-3">
          <View className="gap-1">
            <Text variant="label">{t("settings.dateFormat.title")}</Text>
            <Text variant="caption" tone="muted">
              {t("settings.dateFormat.hint")}
            </Text>
          </View>
          <View className="flex-row flex-wrap gap-2" accessibilityRole="radiogroup">
            {DATE_FORMATS.map((format) => (
              <Button
                key={format}
                title={formatDayAs(DATE_EXAMPLE, format)}
                variant={dateFormat === format ? "primary" : "secondary"}
                accessibilityRole="radio"
                accessibilityState={{ checked: dateFormat === format }}
                loading={setDateFormat.isPending && setDateFormat.variables === format}
                onPress={() => {
                  if (dateFormat !== format) setDateFormat.mutate(format);
                }}
              />
            ))}
          </View>
          {setDateFormat.isError ? (
            <Text tone="danger">{t("settings.dateFormat.failed")}</Text>
          ) : null}
        </Card>
      ) : null}
      <ThemeSetting />
      <Card className="gap-2">
        <Text variant="label">{t("settings.legal")}</Text>
        <View className="flex-row flex-wrap gap-2">
          {(["privacy", "kvkk", "terms"] as const).map((kind) => {
            const href = `/legal/${kind}` as Href;
            return (
              <Button
                key={kind}
                title={t(`settings.legalDocs.${kind}`)}
                variant="ghost"
                size="sm"
                onPress={() => {
                  router.push(href);
                }}
              />
            );
          })}
        </View>
      </Card>
      {state.status === "signedIn" ? <ModuleSwitches /> : null}
      {state.status === "signedIn" ? <DataExportCard /> : null}
      {state.status === "signedIn" ? <AccountDeletionCard /> : null}
    </Screen>
  );
}
