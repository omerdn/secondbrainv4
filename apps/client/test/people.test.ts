import type { AccessPreview } from "@secondbrain/api-types";

import { mergePreviews, searchFriends, toggled } from "@/lib/people";

const friend = (user_id: string, display_name: string) => ({ user_id, display_name });

describe("friend picker model (UX13)", () => {
  it("searches names without case or surrounding spaces, Turkish letters included", () => {
    const friends = [friend("u1", "İpek"), friend("u2", "Can"), friend("u3", "Ilgın")];
    expect(searchFriends(friends, "").map((f) => f.user_id)).toEqual(["u1", "u2", "u3"]);
    expect(searchFriends(friends, "  ipek ").map((f) => f.user_id)).toEqual(["u1"]);
    expect(searchFriends(friends, "ılg").map((f) => f.user_id)).toEqual(["u3"]);
    expect(searchFriends(friends, "zz")).toEqual([]);
  });

  it("toggles a choice in and out", () => {
    expect(toggled([], "u1")).toEqual(["u1"]);
    expect(toggled(["u1", "u2"], "u1")).toEqual(["u2"]);
  });
});

describe("one warning for several people (UX13, V7)", () => {
  const page = (viewers: string[]): AccessPreview["items"][number] => ({
    item_id: "p1",
    kind: "page",
    title: "Plan",
    new_viewers: viewers,
  });

  it("lists each object and person once, with every new viewer", () => {
    const merged = mergePreviews([
      { items: [page(["u3"])], people: [{ id: "u3", display_name: null }] },
      {
        items: [
          page(["u4"]),
          { item_id: "p2", kind: "page", title: "Notlar", new_viewers: ["u4"] },
        ],
        people: [{ id: "u4", display_name: null }],
      },
    ]);
    expect(merged.items).toEqual([
      page(["u3", "u4"]),
      { item_id: "p2", kind: "page", title: "Notlar", new_viewers: ["u4"] },
    ]);
    expect(merged.people.map((p) => p.id)).toEqual(["u3", "u4"]);
  });

  it("keeps a name the server gave over a missing one", () => {
    const merged = mergePreviews([
      { items: [], people: [{ id: "u5", display_name: null }] },
      { items: [], people: [{ id: "u5", display_name: "Ece" }] },
    ]);
    expect(merged.people).toEqual([{ id: "u5", display_name: "Ece" }]);
  });

  it("has nothing to warn about when no answer has anything", () => {
    expect(
      mergePreviews([
        { items: [], people: [] },
        { items: [], people: [] },
      ]),
    ).toEqual({
      items: [],
      people: [],
    });
  });
});
