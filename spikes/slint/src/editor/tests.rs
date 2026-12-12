use super::doc::*;
use yrs::sync::SyncMessage;
use yrs::types::Attrs;
use yrs::updates::decoder::Decode;
use yrs::{Any, Doc, ReadTxn, Text, Transact, Update, Xml, XmlElementPrelim, XmlFragment, XmlFragmentRef, XmlTextPrelim};

fn el(txn: &mut yrs::TransactionMut, parent: &yrs::XmlElementRef, tag: &str) -> yrs::XmlElementRef { parent.push_back(txn, XmlElementPrelim::empty(tag)) }

/// Heading, marked paragraph with a line break and unknown inline node, list, table, unknown block.
fn sample() -> (Doc, XmlFragmentRef) {
    let doc = new_doc();
    let root = doc.get_or_insert_xml_fragment(PAGE_FIELD);
    let mut txn = doc.transact_mut();
    let h = root.push_back(&mut txn, XmlElementPrelim::empty("heading"));
    h.insert_attribute(&mut txn, "level", Any::Number(2i64.into()));
    h.insert_attribute(&mut txn, "futureAttr", Any::Bool(true));
    h.push_back(&mut txn, XmlTextPrelim::new("Başlık ığüşöç"));
    let p = root.push_back(&mut txn, XmlElementPrelim::empty("paragraph"));
    p.insert_attribute(&mut txn, "blockId", Any::from("b-1"));
    let t = p.push_back(&mut txn, XmlTextPrelim::new("düz "));
    let n = t.len(&txn);
    t.insert_with_attributes(&mut txn, n, "kalın", Attrs::from([("bold".into(), Any::Map(Default::default())), ("futureMark".into(), Any::from("x"))]));
    el(&mut txn, &p, "hardBreak");
    p.push_back(&mut txn, XmlTextPrelim::new("ikinci satır"));
    let m = el(&mut txn, &p, "mention"); m.insert_attribute(&mut txn, "id", Any::from("u1"));
    p.push_back(&mut txn, XmlTextPrelim::new(" son"));
    let list = root.push_back(&mut txn, XmlElementPrelim::empty("bulletList"));
    for text in ["bir", "iki", "üç"] {
        let item = el(&mut txn, &list, "listItem");
        el(&mut txn, &item, "paragraph").push_back(&mut txn, XmlTextPrelim::new(text));
    }
    let table = root.push_back(&mut txn, XmlElementPrelim::empty("table"));
    let cell = { let row = el(&mut txn, &table, "tableRow"); el(&mut txn, &row, "tableCell") };
    cell.insert_attribute(&mut txn, "colspan", Any::Number(1i64.into()));
    el(&mut txn, &cell, "paragraph").push_back(&mut txn, XmlTextPrelim::new("hücre"));
    let f = root.push_back(&mut txn, XmlElementPrelim::empty("futureBlock"));
    f.insert_attribute(&mut txn, "data", Any::from("keep me"));
    drop(txn);
    (doc, root)
}
fn read(doc: &Doc, root: &XmlFragmentRef) -> Vec<Block> { blocks(&doc.transact(), root) }
fn texts(doc: &Doc, root: &XmlFragmentRef) -> Vec<String> { read(doc, root).iter().map(|b| b.text.clone()).collect() }
fn out(doc: &Doc, root: &XmlFragmentRef) -> String { let txn = doc.transact(); dump(&txn, root.children(&txn)) }

#[test]
fn reads_known_and_foreign_blocks() {
    let (doc, root) = sample();
    let b = read(&doc, &root);
    assert_eq!(b.len(), 7);
    assert_eq!(b[0].kind, Kind::Heading(2));
    assert_eq!(b[1].text, "düz kalın\nikinci satır\u{fffc} son");
    assert_eq!(b[3].marker, Marker::Bullet);
    assert_eq!(b[5].kind, Kind::Foreign("table".into()));
    assert_eq!(b[6].kind, Kind::Foreign("futureBlock".into()));
}

#[test]
fn replace_keeps_atoms_and_marks() {
    let (doc, root) = sample();
    let b = read(&doc, &root);
    let at = b[1].text.find("satır").unwrap();
    replace(&mut doc.transact_mut(), &b[1], at..at + "satır".len(), "çizgi", Attrs::new());
    let b = read(&doc, &root);
    assert_eq!(b[1].text, "düz kalın\nikinci çizgi\u{fffc} son");
    // Across the line break: it goes, the mention stays.
    let (from, to) = (b[1].text.find("lın").unwrap(), b[1].text.find("çizgi").unwrap());
    replace(&mut doc.transact_mut(), &b[1], from..to, "X", b[1].marks_at(from));
    let b = read(&doc, &root);
    assert_eq!(b[1].text, "düz kaXçizgi\u{fffc} son");
    assert!(b[1].has_mark(&("düz ".len().."düz kaX".len()), "futureMark"));
    assert!(out(&doc, &root).contains("mention"));
}

#[test]
fn split_and_join_round_trip() {
    let (doc, root) = sample();
    let before = read(&doc, &root)[1].clone();
    split(&mut doc.transact_mut(), &before, "düz ka".len());
    let b = read(&doc, &root);
    assert_eq!((b[1].text.as_str(), b[2].text.as_str()), ("düz ka", "lın\nikinci satır\u{fffc} son"));
    assert!(b[2].has_mark(&(0..3), "bold"));
    assert!(join(&mut doc.transact_mut(), &b[1], &b[2]));
    let after = read(&doc, &root)[1].clone();
    assert_eq!((&after.text, &after.spans), (&before.text, &before.spans));
}

#[test]
fn list_split_lift_and_toggle() {
    let (doc, root) = sample();
    let b = read(&doc, &root);
    split(&mut doc.transact_mut(), &b[3], 1);
    assert_eq!(texts(&doc, &root)[2..6], ["bir", "i", "ki", "üç"]);
    let b = read(&doc, &root);
    lift(&mut doc.transact_mut(), &b[4]);
    let b = read(&doc, &root);
    assert_eq!(b[2..6].iter().map(|b| (b.text.as_str(), b.marker.clone())).collect::<Vec<_>>(),
        [("bir", Marker::Bullet), ("i", Marker::Bullet), ("ki", Marker::None), ("üç", Marker::Bullet)]);
    toggle_list(&mut doc.transact_mut(), &b[4], "bulletList");
    assert_eq!(read(&doc, &root)[4].marker, Marker::Bullet);
}

#[test]
fn kind_change_keeps_unknown_attributes() {
    let (doc, root) = sample();
    let b = read(&doc, &root);
    set_kind(&mut doc.transact_mut(), &b[0], &Kind::Paragraph);
    set_kind(&mut doc.transact_mut(), &b[1], &Kind::Heading(1));
    let s = out(&doc, &root);
    assert!(s.contains("futureAttr") && s.contains("b-1") && s.contains("mention"), "{s}");
    let b = read(&doc, &root);
    assert_eq!((b[0].kind.clone(), b[1].kind.clone()), (Kind::Paragraph, Kind::Heading(1)));
}

fn sync(a: &Doc, b: &Doc) {
    for (from, to) in [(a, b), (b, a)] {
        let sv = to.transact().state_vector();
        let update = from.transact().encode_state_as_update_v1(&sv);
        let _ = SyncMessage::Update(update.clone());
        to.transact_mut().apply_update(Update::decode_v1(&update).unwrap()).unwrap();
    }
}

/// Random edits on two copies, synced now and then: both end up equal, and what this editor does
/// not know is byte for byte what it was.
#[test]
fn random_concurrent_edits_converge_and_keep_foreign_nodes() {
    for seed in 0..200u64 {
        let (a, ra) = sample();
        let b = new_doc();
        let rb = b.get_or_insert_xml_fragment(PAGE_FIELD);
        sync(&a, &b);
        let mut state = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
        let mut random = move |n: usize| { state ^= state << 13; state ^= state >> 7; state ^= state << 17; (state % n.max(1) as u64) as usize };
        for step in 0..60 {
            let (doc, root) = if random(2) == 0 { (&a, &ra) } else { (&b, &rb) };
            let all = read(doc, root);
            let editable: Vec<usize> = (0..all.len()).filter(|i| all[*i].editable()).collect();
            if editable.is_empty() { continue; }
            let i = editable[random(editable.len())];
            let block = &all[i];
            let boundary = |r: usize| { let mut o = r; while !block.text.is_char_boundary(o) { o -= 1; } o };
            let (x, y) = (boundary(random(block.text.len() + 1)), boundary(random(block.text.len() + 1)));
            let range = x.min(y)..x.max(y);
            let mut txn = doc.transact_mut();
            match random(9) {
                0..=2 => replace(&mut txn, block, x..x, "ığ", block.marks_at(x)),
                3 => replace(&mut txn, block, range, "ş", block.marks_at(x.min(y))),
                4 => split(&mut txn, block, x),
                5 if i > 0 => { join(&mut txn, &all[i - 1], block); }
                6 => set_mark(&mut txn, block, range, "bold", random(2) == 0),
                7 => set_kind(&mut txn, block, if random(2) == 0 { &Kind::Paragraph } else { &Kind::Heading(3) }),
                8 => toggle_list(&mut txn, block, "bulletList"),
                _ => {}
            }
            drop(txn);
            if step % 7 == 0 { sync(&a, &b); }
        }
        sync(&a, &b);
        assert_eq!(out(&a, &ra), out(&b, &rb), "seed {seed}");
        let s = out(&a, &ra);
        assert!(s.contains("keep me") && s.contains("hücre") && s.contains("colspan"), "seed {seed}: {s}");
    }
}

/// Two whole editors (caret, layout, undo) against each other.
#[test]
fn two_editors_converge_and_never_lose_their_caret() {
    use super::{core::Core, layout::{Motion, Typesetter}};
    use std::sync::{Arc, Mutex};
    for seed in 1..80u64 {
        let queues: [Arc<Mutex<Vec<Vec<u8>>>>; 2] = Default::default();
        let mut editors = [0, 1].map(|i| { let q = queues[i].clone(); Core::new(Typesetter::new(parley::FontContext::new()), move |m| q.lock().unwrap().push(m)) });
        let (doc, _) = sample();
        let start = yrs::updates::encoder::Encode::encode_v1(&yrs::sync::Message::Sync(SyncMessage::Update(doc.transact().encode_state_as_update_v1(&Default::default()))));
        for e in &mut editors { e.receive(&start); }
        let mut state = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
        let mut random = move |n: usize| { state ^= state << 13; state ^= state >> 7; state ^= state << 17; (state % n as u64) as usize };
        for step in 0..150 {
            let i = random(2);
            let e = &mut editors[i];
            match random(16) {
                0..=4 => e.insert("ığ"), 5 => e.enter(), 6 | 7 => e.backspace(), 8 => e.delete_forward(),
                9 => e.motion([Motion::Left, Motion::Right, Motion::WordLeft, Motion::LineEnd][random(4)], random(2) == 0),
                10 => e.vertical(if random(2) == 0 { -10.0 } else { 10.0 }, random(3) == 0),
                11 => e.toggle_mark("bold"), 12 => e.toggle_kind(Kind::Heading(2)), 13 => e.toggle_list("bulletList"),
                14 => e.undo(random(2) == 0), _ => e.insert("iki\nsatır"),
            }
            for e in &editors { let b = &e.blocks; if !b.is_empty() { assert!(b[e.focus.block].text.is_char_boundary(e.focus.offset), "seed {seed} step {step}"); } assert_eq!(b.len(), e.laid.len()); }
            if random(4) == 0 { for (from, to) in [(0, 1), (1, 0)] { for m in std::mem::take(&mut *queues[from].lock().unwrap()) { editors[to].receive(&m); } } }
        }
        for (from, to) in [(0, 1), (1, 0)] { for m in std::mem::take(&mut *queues[from].lock().unwrap()) { editors[to].receive(&m); } }
        let dumps = [0, 1].map(|i| { let d = editors[i].doc(); let r = d.get_or_insert_xml_fragment(PAGE_FIELD); out(d, &r) });
        assert_eq!(dumps[0], dumps[1], "seed {seed}");
    }
}

/// The platform's keyboard edits its own copy of the block; every step must leave ours equal to it.
#[test]
fn platform_field_edits_are_mirrored() {
    use super::{core::{Core, Mirror}, layout::Typesetter};
    let mut e = Core::new(Typesetter::new(parley::FontContext::new()), |_| {});
    let field = |text: &str, cursor: usize| Mirror { text: text.into(), anchor: cursor, cursor };
    let mut old = e.mirror();
    // Composing, growing, autocorrect on space, a suggestion that replaces a word in the middle, deleting.
    for (text, cursor) in [("t", 1), ("te", 2), ("teh", 3), ("the ", 4), ("the ığ", 8), ("the ağ", 7), ("they ağ", 4), ("they ağ", 8), ("they", 4), ("", 0)] {
        let new = field(text, cursor);
        e.field_changed(&old, &new);
        assert_eq!(e.mirror(), new, "after {text:?}");
        old = new;
    }
    // Enter: the new block starts empty-handed, and the next word lands in it, not in the old one.
    e.insert("bir iki");
    let at = e.mirror();
    e.field_changed(&at, &field("bir iki", 4));
    e.enter();
    assert_eq!(e.mirror(), field("iki", 0));
    e.field_changed(&field("iki", 0), &field("ve iki", 3));
    assert_eq!(e.blocks.iter().map(|b| b.text.as_str()).collect::<Vec<_>>(), ["bir ", "ve iki"]);
    assert_eq!(e.mirror().cursor, 3);
}
