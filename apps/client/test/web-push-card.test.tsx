import { ApiProvider } from "@secondbrain/api-client/react";
import { QueryClient } from "@tanstack/react-query";
import { fireEvent, render, screen } from "@testing-library/react-native";

import { WebPushCard } from "@/features/notifications/WebPushCard";
import type * as WebPush from "@/lib/web-push";
import { PushUnavailableError } from "@/lib/web-push";

import { fakeServer, json } from "./support/api";

const mockSubscribe = jest.fn<Promise<unknown>, [string]>();

jest.mock("@/lib/web-push", () => {
  const actual = jest.requireActual<typeof WebPush>("@/lib/web-push");
  return {
    ...actual,
    webPushSupported: () => true,
    webPushState: () => Promise.resolve("off"),
    subscribe: (key: string) => mockSubscribe(key),
  };
});

async function setup() {
  const server = fakeServer({
    "GET /notifications/push/key": () => json(200, { public_key: "AQID" }),
  });
  const queryClient = new QueryClient({ defaultOptions: { queries: { retry: false } } });
  await render(
    <ApiProvider api={server.api} queryClient={queryClient} idempotencyKey={() => "key"}>
      <WebPushCard />
    </ApiProvider>,
  );
}

// T4.2.4, GB-61: a browser without a push service says so instead of "try again".
describe("WebPushCard", () => {
  it("says the browser cannot push when subscribing fails", async () => {
    mockSubscribe.mockRejectedValueOnce(new PushUnavailableError("AbortError"));
    await setup();
    await fireEvent.press(await screen.findByText("Aç"));
    expect(await screen.findByText(/Bu tarayıcı anlık bildirimleri desteklemiyor/u)).toBeTruthy();
    expect(screen.queryByText("Değiştirilemedi. Tekrar dene.")).toBeNull();
    expect(mockSubscribe).toHaveBeenCalledWith("AQID");
  });

  it("keeps the retry message for other failures", async () => {
    mockSubscribe.mockRejectedValueOnce(new Error("network"));
    await setup();
    await fireEvent.press(await screen.findByText("Aç"));
    expect(await screen.findByText("Değiştirilemedi. Tekrar dene.")).toBeTruthy();
  });
});
