import { useIdempotentMutation, useApi } from "@secondbrain/api-client/react";
import type { DateFormat } from "@secondbrain/api-types";
import { Button, Card, SegmentedControl, Text } from "@secondbrain/ui";
import { useTranslation } from "react-i18next";
import { type Href, useRouter } from "expo-router";
import { View } from "react-native";

import { AccountDeletionCard, DataExportCard } from "@/features/account";
import { ThemeSetting } from "@/features/appearance";
import { AccountCard, useSession } from "@/features/auth";
import { Screen } from "@/features/shell";
import { DATE_FORMATS, formatDayAs } from "@/lib/dates";
import { LANGUAGES, type Language, resolveLanguage } from "@/lib/i18n";
import { ModuleSwitches } from "@/lib/modules";

/** A day whose parts cannot be confused (31 > 12), to show each date format. */
const DATE_EXAMPLE = "2026-12-31";

/** Settings, shown in the settings modal (PRD UX6): account with username and password
 * (HS6, T7.7.14), language (T0.4.7), theme (T7.6.16), date format (T7.7.10), add-on modules (M1). */
export function SettingsScreen() {
  const { t } = useTranslation();
  const api = useApi();
  const { state, updateUser } = useSession();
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
      <AccountCard />
      <Card className="gap-3">
        <Text variant="small" weight={600}>
          {t("settings.language")}
        </Text>
        <SegmentedControl
          label={t("settings.language")}
          segments={LANGUAGES.map((language) => ({
            value: language,
            label: t(`settings.languages.${language}`),
          }))}
          // The choice moves at once; a failed save puts it back.
          value={(setLocale.isPending ? setLocale.variables : current) ?? "tr"}
          onChange={(language) => {
            if (current !== language && !setLocale.isPending) setLocale.mutate(language);
          }}
        />
        {setLocale.isError ? <Text tone="danger">{t("settings.languageFailed")}</Text> : null}
      </Card>
      {state.status === "signedIn" ? (
        <Card className="gap-3">
          <View className="gap-1">
            <Text variant="small" weight={600}>
              {t("settings.dateFormat.title")}
            </Text>
            <Text variant="meta" tone="muted">
              {t("settings.dateFormat.hint")}
            </Text>
          </View>
          <SegmentedControl
            label={t("settings.dateFormat.title")}
            segments={DATE_FORMATS.map((format) => ({
              value: format,
              label: formatDayAs(DATE_EXAMPLE, format),
            }))}
            value={setDateFormat.isPending ? setDateFormat.variables : state.user.date_format}
            onChange={(format) => {
              if (dateFormat !== format && !setDateFormat.isPending) setDateFormat.mutate(format);
            }}
          />
          {setDateFormat.isError ? (
            <Text tone="danger">{t("settings.dateFormat.failed")}</Text>
          ) : null}
        </Card>
      ) : null}
      <ThemeSetting />
      <Card className="gap-2">
        <Text variant="small" weight={600}>
          {t("settings.legal")}
        </Text>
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
