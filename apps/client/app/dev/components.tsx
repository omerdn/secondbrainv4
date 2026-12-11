import {
  Avatar,
  Badge,
  Button,
  Card,
  Checkbox,
  type CheckState,
  ConfirmDialog,
  Dialog,
  Drawer,
  EmptyState,
  FilterPill,
  IconButton,
  Input,
  Menu,
  SegmentedControl,
  Select,
  Sheet,
  Switch,
  TagChip,
  Text,
  Textarea,
  useMenu,
  useToast,
} from "@secondbrain/ui";
import { Redirect } from "expo-router";
import { useState } from "react";
import { ScrollView, View } from "react-native";
import { SafeAreaView } from "react-native-safe-area-context";

/**
 * Development-only gallery of the base components (T0.4.3), used to check them on web and
 * mobile. Production builds redirect to the home screen.
 */
export default function ComponentGallery() {
  if (!__DEV__) {
    return <Redirect href="/" />;
  }
  return <Gallery />;
}

function Section({ title, children }: { title: string; children: React.ReactNode }) {
  return (
    <View className="gap-3">
      <Text variant="heading">{title}</Text>
      {children}
    </View>
  );
}

function Gallery() {
  const toast = useToast();
  const [sheetOpen, setSheetOpen] = useState(false);
  const [email, setEmail] = useState("");
  const [selected, setSelected] = useState(false);
  const [check, setCheck] = useState<CheckState>("mixed");
  const [on, setOn] = useState(true);
  const [view, setView] = useState<"pano" | "takvim" | "liste">("pano");
  const [pill, setPill] = useState("hafta");
  const [column, setColumn] = useState<string | null>("gelen");
  const [dialog, setDialog] = useState<"none" | "window" | "confirm" | "drawer">("none");
  const menu = useMenu();

  return (
    <SafeAreaView className="flex-1 bg-background">
      <ScrollView contentContainerClassName="gap-8 p-4">
        <Text variant="title">Components</Text>

        <Section title="Text">
          <Text>Body text</Text>
          <Text tone="muted">Muted text</Text>
          <Text variant="caption" tone="danger">
            Danger caption
          </Text>
        </Section>

        <Section title="Text">
          <Text variant="display">Günaydın</Text>
          <Text variant="page">Görevler</Text>
          <Text variant="section">Bu hafta</Text>
          <Text variant="item">Haftalık raporu gönder</Text>
          <Text variant="small" tone="muted">
            Yardımcı metin
          </Text>
          <Text variant="eyebrow">Etiket</Text>
        </Section>

        <Section title="Button">
          <View className="flex-row flex-wrap gap-2">
            <Button title="Görev ekle" onPress={() => toast.show({ message: "Primary pressed" })} />
            <Button title="Düzenle" variant="secondary" />
            <Button title="Vazgeç" variant="quiet" />
            <Button title="Tamamla" variant="soft" />
            <Button title="Sil" variant="danger" />
            <Button title="Çöpe at" variant="dangerQuiet" />
            <Button title="Kaydet" loading loadingTitle="Kaydediliyor…" />
            <Button title="Görev ekle" disabled />
            <Button title="Küçük" size="sm" />
          </View>
          <View className="flex-row flex-wrap gap-2">
            <IconButton icon="search" label="Ara" />
            <IconButton icon="notifications" label="Bildirimler" />
            <View ref={menu.anchorRef} collapsable={false}>
              <IconButton icon="more" label="Kart seçenekleri" onPress={menu.show} />
            </View>
          </View>
        </Section>

        <Section title="Selection">
          <Checkbox
            checked={check}
            onChange={(next) => setCheck(next)}
            label="Alt adımlar (kısmen)"
          />
          <Checkbox checked={false} onChange={() => undefined} label="Devre dışı" disabled />
          <Switch value={on} onChange={setOn} label="Zil sesi" />
          <SegmentedControl
            label="Görünüm"
            value={view}
            onChange={setView}
            segments={[
              { value: "pano", label: "Pano" },
              { value: "takvim", label: "Takvim" },
              { value: "liste", label: "Liste" },
            ]}
          />
          <View className="flex-row flex-wrap gap-2">
            {[
              ["hafta", "Bu hafta"],
              ["geciken", "Gecikenler"],
              ["bana", "Bana atanan"],
            ].map(([key, label]) => (
              <FilterPill
                key={key}
                label={label!}
                selected={pill === key}
                onPress={() => setPill(key!)}
              />
            ))}
          </View>
          <View className="flex-row flex-wrap gap-2">
            <Badge label="3" />
            <Badge label="Görev" tone="gorev" />
            <Badge label="Rutin" tone="rutin" />
            <Badge label="Hedef" tone="hedef" />
            <Badge label="Not" tone="not" />
            <Badge label="Gecikti" tone="danger" />
          </View>
          <Select
            label="Sütun"
            value={column}
            onChange={setColumn}
            options={[
              { value: "gelen", label: "Gelen kutusu" },
              { value: "suruyor", label: "Sürüyor" },
              { value: "bitti", label: "Bitti" },
            ]}
          />
        </Section>

        <Section title="Overlays">
          <View className="flex-row flex-wrap gap-2">
            <Button title="Pencere" variant="secondary" onPress={() => setDialog("window")} />
            <Button title="Onay" variant="secondary" onPress={() => setDialog("confirm")} />
            <Button title="Çekmece" variant="secondary" onPress={() => setDialog("drawer")} />
            <Button
              title="Geri al bildirimi"
              variant="secondary"
              onPress={() =>
                toast.show({
                  message: "Haftalık raporu gönder tamamlandı",
                  tone: "success",
                  action: { label: "Geri al", onPress: () => undefined },
                })
              }
            />
          </View>
        </Section>

        <Section title="Input">
          <Input
            label="E-mail"
            hint="Used for sign-in"
            value={email}
            onChangeText={setEmail}
            autoCapitalize="none"
            keyboardType="email-address"
          />
          <Input label="Display name" error="must not be blank" />
          <Input label="Disabled" value="Değiştirilemez" editable={false} />
          <Textarea label="Notlar" placeholder="Bir not ekle" />
        </Section>

        <Section title="Card">
          <Card>
            <Text>Static card</Text>
          </Card>
          <Card onPress={() => toast.show({ message: "Card pressed" })} accessibilityLabel="Open">
            <Text>Pressable card</Text>
          </Card>
        </Section>

        <Section title="Avatar">
          <View className="flex-row items-center gap-3">
            <Avatar name="Ada Lovelace" size="sm" />
            <Avatar name="ilker şahin" />
            <Avatar name="Broken Image" url="https://invalid.example/none.png" size="lg" />
          </View>
        </Section>

        <Section title="TagChip">
          <View className="flex-row flex-wrap gap-2">
            <TagChip label="health" />
            <TagChip
              label="selectable"
              selected={selected}
              onPress={() => setSelected((s) => !s)}
            />
            <TagChip label="sprint" teamColor="#1e3a8a" />
            <TagChip label="design" teamColor="#fde047" onRemove={() => undefined} />
          </View>
        </Section>

        <Section title="Sheet & Toast">
          <View className="flex-row flex-wrap gap-2">
            <Button title="Open sheet" variant="secondary" onPress={() => setSheetOpen(true)} />
            <Button
              title="Error toast"
              variant="secondary"
              onPress={() => toast.show({ message: "Something went wrong", tone: "danger" })}
            />
            <Button
              title="Success toast"
              variant="secondary"
              onPress={() => toast.show({ message: "Saved", tone: "success" })}
            />
          </View>
        </Section>

        <Section title="EmptyState">
          <Card>
            <EmptyState
              title="No tasks yet"
              description="Tasks you create or are assigned to show up here."
              action={{ title: "Create task", onPress: () => toast.show({ message: "Create" }) }}
            />
          </Card>
        </Section>
      </ScrollView>

      <Sheet
        visible={sheetOpen}
        onClose={() => setSheetOpen(false)}
        title="Filters"
        footer={
          <>
            <Button title="Cancel" variant="ghost" onPress={() => setSheetOpen(false)} />
            <Button title="Apply" onPress={() => setSheetOpen(false)} />
          </>
        }
      >
        <Text tone="muted">Sheet content goes here.</Text>
      </Sheet>
      <Menu
        visible={menu.open}
        onClose={menu.hide}
        anchorRef={menu.anchorRef}
        label="Kart seçenekleri"
        entries={[
          { label: "Aç", shortcut: "↵", onPress: () => undefined },
          { label: "Yarına taşı", onPress: () => undefined },
          "separator",
          { label: "Çöpe at", shortcut: "⌫", danger: true, onPress: () => undefined },
        ]}
      />
      <Dialog
        visible={dialog === "window"}
        onClose={() => setDialog("none")}
        title="Yeni görev"
        subtitle="Gelen kutusuna eklenecek"
        closeLabel="Pencereyi kapat"
        footer={
          <>
            <Button title="Vazgeç" variant="quiet" onPress={() => setDialog("none")} />
            <Button title="Görev ekle" onPress={() => setDialog("none")} />
          </>
        }
      >
        <Input label="Başlık" placeholder="Görev adı" />
      </Dialog>
      <ConfirmDialog
        visible={dialog === "confirm"}
        onCancel={() => setDialog("none")}
        onConfirm={() => setDialog("none")}
        title="“Sürüyor” sütunu silinsin mi?"
        message="İçindeki 1 görev Gelen kutusuna taşınır. Bu işlem geri alınamaz."
        confirmLabel="Sütunu sil"
        cancelLabel="Vazgeç"
      />
      <Drawer
        visible={dialog === "drawer"}
        onClose={() => setDialog("none")}
        title="Görev detayı"
        closeLabel="Paneli kapat"
        header={
          <Text variant="small" tone="muted">
            Görevler / Sürüyor
          </Text>
        }
      >
        <Text variant="page">Haftalık raporu gönder</Text>
      </Drawer>
    </SafeAreaView>
  );
}
