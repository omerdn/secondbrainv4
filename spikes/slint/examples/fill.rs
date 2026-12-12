//! Fills an empty page over `/collab` with headings, marked text, lists and nodes the Slint editor
//! does not know. Usage: TOKEN=… fill <ws://server> <page id> <words>
use futures_util::{SinkExt, StreamExt};
use slint_spike::editor::doc::{PAGE_FIELD, new_doc};
use tokio_tungstenite::tungstenite::{Message as Ws, client::IntoClientRequest};
use yrs::sync::{Message, SyncMessage};
use yrs::types::Attrs;
use yrs::updates::encoder::Encode;
use yrs::{Any, ReadTxn, StateVector, Text, Transact, TransactionMut, Xml, XmlElementPrelim, XmlElementRef, XmlFragment, XmlTextPrelim};

const WORDS: &[&str] = &["ıhlamur", "çiğ", "öğüt", "şişe", "düzenli", "bir", "sabah", "yürüyüşü", "ve", "kahve", "sonra", "İstanbul", "notlar", "için", "küçük", "adımlar"];

fn paragraph(txn: &mut TransactionMut, el: &XmlElementRef, from: usize, words: usize) {
    let text = el.push_back(txn, XmlTextPrelim::new(""));
    for i in 0..words {
        let mut marks = Attrs::new();
        if i % 17 == 5 { marks.insert("bold".into(), Any::Map(Default::default())); }
        if i % 23 == 7 { marks.insert("italic".into(), Any::Map(Default::default())); }
        let at = text.len(txn);
        text.insert_with_attributes(txn, at, &format!("{} ", WORDS[(from + i * 7) % WORDS.len()]), marks);
    }
}

#[tokio::main]
async fn main() {
    let args: Vec<String> = std::env::args().collect();
    let words: usize = args[3].parse().expect("words");
    let doc = new_doc();
    let root = doc.get_or_insert_xml_fragment(PAGE_FIELD);
    let mut txn = doc.transact_mut();
    let (mut count, mut n) = (0, 0);
    while count < words {
        let len = if n % 8 == 0 { 4 } else { 45 };
        match n % 8 {
            0 => { let h = root.push_back(&mut txn, XmlElementPrelim::empty("heading")); h.insert_attribute(&mut txn, "level", Any::Number(if n == 0 { 1i64 } else { 2 }.into())); paragraph(&mut txn, &h, n, len); count += len; }
            3 => {
                let list = root.push_back(&mut txn, XmlElementPrelim::empty("bulletList"));
                for i in 0..3 {
                    let item = list.push_back(&mut txn, XmlElementPrelim::empty("listItem"));
                    let p = item.push_back(&mut txn, XmlElementPrelim::empty("paragraph")); paragraph(&mut txn, &p, n + i, 8); count += 8;
                }
            }
            _ => { let p = root.push_back(&mut txn, XmlElementPrelim::empty("paragraph")); p.insert_attribute(&mut txn, "blockId", Any::from(format!("b-{n}"))); paragraph(&mut txn, &p, n, len); count += len; }
        }
        if n == 4 {
            let table = root.push_back(&mut txn, XmlElementPrelim::empty("table"));
            for r in 0..2 {
                let row = table.push_back(&mut txn, XmlElementPrelim::empty("tableRow"));
                for c in 0..2 {
                    let cell = row.push_back(&mut txn, XmlElementPrelim::empty("tableCell"));
                    for (k, v) in [("colspan", 1i64), ("rowspan", 1)] { cell.insert_attribute(&mut txn, k, Any::Number(v.into())); }
                    let p = cell.push_back(&mut txn, XmlElementPrelim::empty("paragraph"));
                    p.push_back(&mut txn, XmlTextPrelim::new(format!("hücre {r}{c}")));
                }
            }
            let card = root.push_back(&mut txn, XmlElementPrelim::empty("linkPreview"));
            for (k, v) in [("url", "https://example.com/"), ("title", "Örnek bağlantı"), ("site", "example.com")] { card.insert_attribute(&mut txn, k, Any::from(v)); }
        }
        n += 1;
    }
    drop(txn);
    let mut request = format!("{}/collab/{}", args[1], args[2]).into_client_request().expect("url");
    request.headers_mut().insert("Authorization", format!("Bearer {}", std::env::var("TOKEN").expect("TOKEN")).parse().expect("header"));
    let (mut socket, _) = tokio_tungstenite::connect_async(request).await.expect("connect");
    let update = doc.transact().encode_state_as_update_v1(&StateVector::default());
    println!("{count} words, {n} nodes, {} bytes", update.len());
    socket.send(Ws::Binary(Message::Sync(SyncMessage::Update(update)).encode_v1().into())).await.expect("send");
    // The server stores an update before passing it on; wait for that echo.
    let _ = tokio::time::timeout(std::time::Duration::from_secs(3), async { while let Some(Ok(_)) = socket.next().await {} }).await;
    let _ = socket.close(None).await;
}
