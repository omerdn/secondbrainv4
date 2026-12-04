import { Button, Input, Sheet, SplitLayout, Text } from "@secondbrain/ui";
import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { View } from "react-native";

import { TagSelect } from "@/lib/tags";

import { type TitleError, titleError } from "./model";

/** Asks for a name: a new notebook or page, or a new name for one. What was typed stays if
 * saving fails. */
export function NameSheet({
  visible,
  title,
  submitLabel,
  initial = "",
  saving,
  failed,
  withTags = false,
  onClose,
  onSubmit,
}: {
  visible: boolean;
  title: string;
  submitLabel: string;
  initial?: string;
  saving: boolean;
  failed: boolean;
  /** Offers tags to attach once created (PRD E8); not when renaming. */
  withTags?: boolean;
  onClose: () => void;
  onSubmit: (name: string, tagIds: string[]) => void;
}) {
  const { t } = useTranslation();
  const [name, setName] = useState(initial);
  const [error, setError] = useState<TitleError | null>(null);
  const [tagIds, setTagIds] = useState<string[]>([]);
  useEffect(() => {
    if (visible) {
      setName(initial);
      setTagIds([]);
      setError(null);
    }
  }, [visible, initial]);
  const submit = () => {
    const problem = titleError(name);
    setError(problem);
    if (problem === null) onSubmit(name.trim(), withTags ? tagIds : []);
  };

  return (
    <Sheet
      visible={visible}
      onClose={onClose}
      title={title}
      closeLabel={t("tags.close")}
      size={withTags ? "wide" : "default"}
      footer={<Button title={submitLabel} loading={saving} disabled={saving} onPress={submit} />}
    >
      <View className="gap-3">
        <SplitLayout
          main={
            <Input
              label={t("notebooks.name")}
              value={name}
              error={error === null ? undefined : t(`notebooks.errors.${error}`)}
              onChangeText={setName}
              onSubmitEditing={submit}
            />
          }
          aside={withTags ? <TagSelect value={tagIds} onChange={setTagIds} /> : null}
        />
        {failed ? (
          <Text tone="danger" accessibilityRole="alert">
            {t("notebooks.saveFailed")}
          </Text>
        ) : null}
      </View>
    </Sheet>
  );
}
