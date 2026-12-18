//! `Y4`: players and link previews are cards; a press opens only a safe link; nodes keep every
//! attribute the web editor wrote; a card goes in where the web editor puts it.

use super::*;
use crate::blocks::blocks;
use crate::caret::Point;
use crate::fixtures::{Session, li, p, show, ul, with};

fn embed(url: &str, provider: &str) -> Node {
    let mut element = Element::new(Kind::Embed);
    element.attributes.insert(
        "src".to_owned(),
        Value::from("https://www.youtube-nocookie.com/embed/abc"),
    );
    element
        .attributes
        .insert("provider".to_owned(), Value::from(provider));
    element
        .attributes
        .insert("url".to_owned(), Value::from(url));
    Node::Element(element)
}

fn link_card(url: &str, image: &str) -> Node {
    let mut element = Element::new(Kind::LinkPreview);
    for (name, value) in [
        ("url", url),
        ("title", "Bir sayfa"),
        ("description", "Açıklaması"),
        ("site", ""),
        ("image", image),
    ] {
        element
            .attributes
            .insert(name.to_owned(), Value::from(value));
    }
    Node::Element(element)
}

#[test]
fn players_and_link_previews_are_cards() {
    let page = blocks(&[
        embed("https://www.youtube.com/watch?v=abc", "youtube"),
        link_card("https://routune.dev/yazi", "https://routune.dev/kapak.png"),
        p("metin"),
    ]);
    let player = page[0].card.as_ref().unwrap();
    assert_eq!(player.player.as_deref(), Some("youtube"));
    assert_eq!(player.url, "https://www.youtube.com/watch?v=abc");
    assert_eq!(player.source(), "YouTube");
    let link = page[1].card.as_ref().unwrap();
    assert_eq!(
        (link.title.as_str(), link.description.as_str()),
        ("Bir sayfa", "Açıklaması")
    );
    assert_eq!(link.source(), "routune.dev");
    assert_eq!(link.image, "https://routune.dev/kapak.png");
    assert!(!page[0].is_text() && !page[1].is_text());
    assert!(page[2].card.is_none());
}

#[test]
fn a_card_opens_and_shows_only_safe_addresses() {
    let page = blocks(&[
        link_card("javascript:alert(1)", "http://insecure.example/x.png"),
        embed("file:///etc/passwd", "youtube"),
        link_card("https://a.dev", "data:image/png;base64,AAAA"),
    ]);
    let cards: Vec<_> = page
        .iter()
        .map(|block| block.card.clone().unwrap())
        .collect();
    assert_eq!(cards[0].url, "");
    assert_eq!(cards[0].image, "");
    assert_eq!(cards[1].url, "");
    assert_eq!(cards[2].image, "");
}

#[test]
fn a_page_with_cards_keeps_every_attribute() {
    let tree = vec![
        embed("https://open.spotify.com/track/x", "spotify"),
        link_card("https://a.dev", "https://a.dev/p.png"),
        p("sonra"),
    ];
    let mut session = Session::new(tree.clone());
    session.after("sonra");
    session.run(crate::commands::Command::Insert("!".to_owned()));
    let after = session.editor.tree();
    assert_eq!(after[..2], tree[..2]);
}

#[test]
fn previews_make_the_web_editors_nodes() {
    let player = node_of(&Preview::Embed {
        url: "https://youtu.be/abc".to_owned(),
        provider: client_core::contracts::notebooks::Provider::Youtube,
        embed_url: "https://www.youtube-nocookie.com/embed/abc".to_owned(),
        title: Some("Şarkı".to_owned()),
        image: Some("https://i.ytimg.com/vi/abc/hqdefault.jpg".to_owned()),
    })
    .unwrap();
    let Node::Element(player) = &player else {
        panic!()
    };
    assert_eq!(player.kind, Kind::Embed);
    let mut names: Vec<_> = player.attributes.keys().cloned().collect();
    names.sort();
    // The details are asked again, not written: the web editor's node has only its addresses.
    assert_eq!(names, ["provider", "src", "url"]);
    assert_eq!(player.text_attribute("provider"), Some("youtube"));
    let link = node_of(&Preview::Link {
        url: "https://a.dev".to_owned(),
        title: Some("A".to_owned()),
        description: None,
        image: None,
        site_name: Some("A site".to_owned()),
    })
    .unwrap();
    let Node::Element(link) = &link else { panic!() };
    assert_eq!(link.kind, Kind::LinkPreview);
    assert_eq!(link.text_attribute("site"), Some("A site"));
    assert_eq!(link.text_attribute("description"), None);
    let details = details(&Preview::Embed {
        url: String::new(),
        provider: client_core::contracts::notebooks::Provider::Spotify,
        embed_url: String::new(),
        title: Some("t".to_owned()),
        image: Some("http://not-https/x.jpg".to_owned()),
    });
    assert_eq!(
        details,
        Details {
            title: Some("t".to_owned()),
            image: None
        }
    );
}

fn card() -> Node {
    link_card("https://a.dev", "")
}

#[test]
fn a_card_goes_where_the_web_editor_puts_it() {
    use crate::commands::Command;
    // In place of an empty paragraph; a card at the end gets a paragraph after it.
    let mut session = Session::new(vec![p("a"), p("")]);
    session.caret(1, 0);
    session.run(Command::Card(card()));
    assert_eq!(show(session.editor.tree()), "p\"a\" linkPreview[] p\"\"");
    assert_eq!(session.selection.focus, Point::new(2, 0));
    // After the text at its end; splitting it in the middle.
    let mut session = Session::new(vec![p("başsonu"), p("x")]);
    session.caret(0, "baş".len());
    session.run(Command::Card(card()));
    assert_eq!(
        show(session.editor.tree()),
        "p\"baş\" linkPreview[] p\"sonu\" p\"x\""
    );
    assert_eq!(session.selection.focus, Point::new(2, 0));
    // A list item's first paragraph stays first.
    let mut session = Session::new(vec![ul(vec![li(vec![p("madde")])])]);
    session.caret(0, 0);
    session.run(Command::Card(card()));
    assert_eq!(
        show(session.editor.tree()),
        "ul[li[p\"madde\" linkPreview[] p\"\"]]"
    );
    let _ = with;
}
