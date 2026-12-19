//! Resilience and compatibility (`Y3`, T8.6.11): random edits by several people at once, links
//! that drop, apps that close, and the old (web) editor on the same page. Every page here is made
//! up (`fixtures::pages`, `tests/fixtures/web-page.bin`): none comes from live data.

use std::collections::BTreeSet;

use proptest::prelude::*;
use yrs::XmlElementPrelim;

use super::*;
use crate::document::{Kind, Node, PAGE_FIELD};
use crate::fixtures::{aim, commands, pages, schema_errors};

/// A page the web editor's own pieces made (`tests/fixtures/make-page.cjs`).
const WEB_PAGE: &[u8] = include_bytes!("../../../tests/fixtures/web-page.bin");

/// How many people share the page in the generated runs.
const PEOPLE: usize = 3;

/// One thing that happens to the page or to someone's app.
#[derive(Clone, Debug)]
enum Step {
    /// Someone edits; what changed is on its way but not yet delivered.
    Edit {
        who: usize,
        block: usize,
        offset: usize,
        length: usize,
        command: Command,
    },
    /// The next frame on the way arrives.
    Deliver,
    /// Everything on the way arrives.
    Settle,
    /// Someone's link drops; they go on typing.
    Drop(usize),
    /// Someone's link comes back.
    Back(usize),
    /// Someone's app closes: what it had not sent is gone, and it opens the page afresh.
    Close(usize),
}

fn steps() -> impl Strategy<Value = Vec<Step>> {
    let who = 0..PEOPLE;
    let step = prop_oneof![
        8 => (who.clone(), 0usize..40, 0usize..40, 0usize..12, commands()).prop_map(
            |(who, block, offset, length, command)| Step::Edit {
                who,
                block,
                offset,
                length,
                command,
            }
        ),
        4 => Just(Step::Deliver),
        1 => Just(Step::Settle),
        1 => who.clone().prop_map(Step::Drop),
        1 => who.clone().prop_map(Step::Back),
        1 => who.prop_map(Step::Close),
    ];
    prop::collection::vec(step, 1..60)
}

impl World {
    /// The app of `index` closes and is opened again: an empty editor, its link not yet up.
    fn close(&mut self, index: usize) {
        if self.members[index].open {
            self.drop_link(index);
        }
        // Frames it had not sent die with it; those already at the server stay there.
        self.to_server.retain(|(from, _)| *from != index);
        self.to_member.retain(|(to, _)| *to != index);
        let me = self.members[index].collab.me.clone();
        let session = Session::open(Page::new());
        let collab = Collab::new(session.editor.page(), me);
        self.members[index] = Member {
            session,
            collab,
            open: false,
        };
    }

    /// Everyone online and everything delivered.
    fn gather(&mut self) {
        for index in 0..self.members.len() {
            if !self.members[index].open {
                self.open(index);
            }
        }
        self.settle();
    }

    /// The server's document, as its update.
    fn server_state(&self) -> Vec<u8> {
        self.server
            .doc()
            .transact()
            .encode_state_as_update_v1(&yrs::StateVector::default())
    }

    /// The web editor's changes go to the server, as y-websocket sends them.
    fn web_sends(&mut self) {
        let Some(web) = &self.web else { return };
        let known = self.server.doc().transact().state_vector();
        let update = web.transact().encode_state_as_update_v1(&known);
        let frame = Message::Sync(SyncMessage::Update(update)).encode_v1();
        self.to_server.push_back((WEB, frame));
    }
}

/// Whether `later` holds every change `earlier` held.
fn holds(later: &yrs::StateVector, earlier: &yrs::StateVector) -> bool {
    earlier
        .iter()
        .all(|(client, clock)| later.get(client) >= *clock)
}

/// The words of a page, each token once: what the no-loss runs check.
fn letters(world: &World) -> String {
    show(&Page::open(&world.server_state()).unwrap().read())
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(48))]

    /// Three people edit a made-up page at once, links drop and apps close at random: once all
    /// are back, everyone has the server's page, it keeps to the schema, and the server never
    /// lost a change it had taken.
    #[test]
    fn random_edits_by_many_reach_one_page(start in pages(), steps in steps()) {
        let mut world = World::new(start);
        for name in ["Ayşe", "Ali", "Can"] {
            world.join(name);
        }
        let mut taken = world.server.doc().transact().state_vector();
        for step in steps {
            match step {
                Step::Edit { who, block, offset, length, command } => {
                    let member = world.member(who);
                    // A page is edited once it has been loaded, as in the app.
                    if !member.collab.is_synced() && !member.open {
                        continue;
                    }
                    aim(&mut member.session, block, offset, length);
                    member.session.later();
                    member.session.run(command);
                    for frame in member.collab.outgoing() {
                        world.to_server.push_back((who, frame));
                    }
                }
                Step::Deliver => {
                    world.deliver();
                }
                Step::Settle => world.settle(),
                Step::Drop(who) => {
                    if world.member(who).open {
                        world.drop_link(who);
                    }
                }
                Step::Back(who) => {
                    if !world.member(who).open {
                        world.open(who);
                    }
                }
                Step::Close(who) => world.close(who),
            }
            let now = world.server.doc().transact().state_vector();
            prop_assert!(holds(&now, &taken), "the server lost changes it had taken");
            taken = now;
        }
        world.gather();
        let server = world.server_page();
        for index in 0..PEOPLE {
            prop_assert_eq!(&world.page(index), &server);
        }
        let tree = Page::open(&world.server_state()).unwrap().read();
        let errors = schema_errors(&tree);
        prop_assert!(errors.is_empty(), "{:?} in {}", errors, server);
    }

    /// Nothing the server confirmed is lost, nor what was typed while a link was down and came
    /// back: only what an app had not yet sent when it closed. Each person types marked words.
    #[test]
    fn what_was_confirmed_is_never_lost(
        start in pages(),
        steps in prop::collection::vec((0..PEOPLE, 0usize..40, any::<bool>(), 0u8..6), 1..50),
    ) {
        let mut world = World::new(start);
        for name in ["Ayşe", "Ali", "Can"] {
            world.join(name);
        }
        // Words the server has, and words typed that it has not yet, by who typed them.
        let mut confirmed = BTreeSet::new();
        let mut unsent: Vec<BTreeSet<String>> = vec![BTreeSet::new(); PEOPLE];
        for (number, (who, block, at_end, event)) in steps.into_iter().enumerate() {
            match event {
                0 if world.member(who).open => world.drop_link(who),
                0 | 1 if !world.member(who).open => world.open(who),
                1 => {
                    world.close(who);
                    // Only what had not reached the server goes with the app.
                    unsent[who].clear();
                }
                2 | 3 => {
                    world.deliver();
                }
                _ => {
                    let member = world.member(who);
                    if !member.collab.is_synced() && !member.open {
                        continue;
                    }
                    let session = &mut member.session;
                    let text_blocks: Vec<usize> = (0..session.blocks.len())
                        .filter(|index| session.blocks[*index].is_text())
                        .collect();
                    let Some(&target) = text_blocks.get(block % text_blocks.len().max(1)) else {
                        continue;
                    };
                    // At either end of a block, so no word lands inside another.
                    let offset = if at_end { session.blocks[target].text.len() } else { 0 };
                    session.caret(target, offset);
                    session.later();
                    let word = format!("q{number}w");
                    session.run(Command::Insert(word.clone()));
                    unsent[who].insert(word);
                    for frame in member.collab.outgoing() {
                        world.to_server.push_back((who, frame));
                    }
                }
            }
            let on_server = letters(&world);
            eprintln!("STEP {number} who={who} ev={event} server={on_server} | {} | {} | {}", world.page(0), world.page(1), world.page(2));
            for words in &mut unsent {
                words.retain(|word| {
                    let there = on_server.contains(word.as_str());
                    if there {
                        confirmed.insert(word.clone());
                    }
                    !there
                });
            }
            for word in &confirmed {
                prop_assert!(on_server.contains(word.as_str()), "{} was lost: {}", word, on_server);
            }
        }
        world.gather();
        let page = letters(&world);
        for word in confirmed.iter().chain(unsent.iter().flatten()) {
            prop_assert!(page.contains(word.as_str()), "{} was lost: {}", word, page);
        }
        for index in 0..PEOPLE {
            prop_assert_eq!(&world.page(index), &world.server_page());
        }
    }
}

/// The web editor and the new one edit the same page at once: the page stays the same for both,
/// and what only the web editor knows (nodes this editor does not, the server's line attributes,
/// embeds and cards) comes through the new editor's edits unchanged.
#[test]
fn the_old_and_the_new_editor_share_a_page() {
    let mut world = World::saved(WEB_PAGE);
    let web = Doc::with_options(yrs::Options {
        offset_kind: yrs::OffsetKind::Utf16,
        ..yrs::Options::default()
    });
    web.transact_mut()
        .apply_update(Update::decode_v1(WEB_PAGE).unwrap())
        .unwrap();
    world.web = Some(web);
    let ayşe = world.join("Ayşe");
    let ali = world.join("Ali");
    let before = Page::open(WEB_PAGE).unwrap().read();

    // A newer web editor adds a block this one does not know.
    {
        let web = world.web.as_ref().unwrap();
        let root = web.get_or_insert_xml_fragment(PAGE_FIELD);
        let mut txn = web.transact_mut();
        let end = root.len(&txn);
        root.insert(&mut txn, end, XmlElementPrelim::empty("callout"));
    }
    world.web_sends();
    world.settle();

    // Everyone types in the second block at once: the web editor at its start.
    world.member(ayşe).session.caret(1, 0);
    world.member(ayşe).session.run(Command::Insert("A".into()));
    let ayşe_sends = world.member(ayşe).collab.outgoing();
    world.drop_link(ali);
    world.member(ali).session.caret(1, 0);
    world.typing(ali, "B");
    {
        let web = world.web.as_ref().unwrap();
        let root = web.get_or_insert_xml_fragment(PAGE_FIELD);
        let mut txn = web.transact_mut();
        let Some(XmlOut::Element(block)) = root.get(&txn, 1) else {
            panic!("no second block");
        };
        let Some(XmlOut::Text(text)) = block.get(&txn, 0) else {
            panic!("no text in the second block");
        };
        text.insert(&mut txn, 0, "W");
    }
    for frame in ayşe_sends {
        world.to_server.push_back((ayşe, frame));
    }
    world.web_sends();
    // The new editors edit around the blocks they do not know.
    world.member(ayşe).session.caret(0, 0);
    world.typing(ayşe, "1 ");
    world.gather();

    let server = world.server_page();
    assert_eq!(world.page(ayşe), server);
    assert_eq!(world.page(ali), server);
    let web = Page::open(
        &world
            .web
            .as_ref()
            .unwrap()
            .transact()
            .encode_state_as_update_v1(&yrs::StateVector::default()),
    )
    .unwrap();
    assert_eq!(show(&web.read()), server);

    let after = Page::open(&world.server_state()).unwrap().read();
    let second = show(std::slice::from_ref(&after[1]));
    for letter in ["A", "B", "W"] {
        assert!(second.contains(letter), "{letter} is missing: {second}");
    }
    // Every block but the two typed in is as the web editor wrote it, attributes and all.
    assert_eq!(after.len(), before.len() + 1);
    for index in 2..before.len() {
        assert_eq!(after[index], before[index], "block {index} changed");
    }
    let Node::Element(last) = after.last().unwrap() else {
        panic!("the last node is not a block");
    };
    assert_eq!(last.kind, Kind::Unknown("callout".to_owned()));
}

/// An app that closes with words it had not sent loses only those words: what it sent before is
/// on the server, and it opens the page with them.
#[test]
fn an_app_that_closes_keeps_what_it_had_sent() {
    let mut world = World::new(vec![crate::fixtures::p("bir")]);
    let ayşe = world.join("Ayşe");
    let ali = world.join("Ali");
    world.member(ayşe).session.caret(0, "bir".len());
    world.typing(ayşe, " iki");
    // Typed, and the app closes before it goes out.
    world
        .member(ayşe)
        .session
        .run(Command::Insert(" üç".into()));
    let unsent = world.member(ayşe).collab.outgoing();
    for frame in unsent {
        world.to_server.push_back((ayşe, frame));
    }
    world.close(ayşe);
    world.settle();
    assert_eq!(world.server_page(), "p\"bir iki\"");
    assert_eq!(world.page(ali), "p\"bir iki\"");

    world.open(ayşe);
    assert_eq!(world.page(ayşe), "p\"bir iki\"");
    world.member(ayşe).session.caret(0, "bir iki".len());
    world.typing(ayşe, " dört");
    assert_eq!(world.page(ali), "p\"bir iki dört\"");
}

/// Two people typing into one empty paragraph at once each make a text of their own in it.
/// Typing there afterwards goes into those texts and takes nothing out of them, so no word is
/// lost or written twice (found by the random runs above).
#[test]
fn typing_where_two_texts_meet_loses_and_repeats_nothing() {
    let mut world = World::new(vec![crate::fixtures::p(""), crate::fixtures::p("")]);
    let ayşe = world.join("Ayşe");
    let ali = world.join("Ali");
    let can = world.join("Can");
    for (who, word) in [(ayşe, "bir"), (ali, "iki")] {
        let session = &mut world.member(who).session;
        session.caret(1, 0);
        session.run(Command::Insert(word.into()));
    }
    for who in [ayşe, ali] {
        for frame in world.member(who).collab.outgoing() {
            world.to_server.push_back((who, frame));
        }
    }
    world.settle();
    let both = world.server_page();
    assert!(
        both == "p\"\" p\"biriki\"" || both == "p\"\" p\"ikibir\"",
        "{both}"
    );

    // Again at once: one at the start, one at the end, one where the texts meet.
    let middle = 3;
    let ends = [(ayşe, 0, "x"), (ali, 6, "y"), (can, middle, "z")];
    for (who, offset, letter) in ends {
        let session = &mut world.member(who).session;
        session.caret(1, offset);
        session.run(Command::Insert(letter.into()));
    }
    for (who, _, _) in ends {
        for frame in world.member(who).collab.outgoing() {
            world.to_server.push_back((who, frame));
        }
    }
    world.settle();
    let page = world.server_page();
    let first = &both[6..9];
    let second = &both[9..12];
    assert_eq!(page, format!("p\"\" p\"x{first}z{second}y\""));
    for who in [ayşe, ali, can] {
        assert_eq!(world.page(who), page);
    }
}

/// Two people taking out a list's items at once leave a list with none; the editor that sees it
/// takes it out, for everyone, as the web editor does.
#[test]
fn a_list_left_with_no_items_is_taken_out() {
    use crate::fixtures::{li, ol};
    let mut world = World::new(vec![
        crate::fixtures::p("önce"),
        ol(vec![
            li(vec![crate::fixtures::p("")]),
            li(vec![crate::fixtures::p("son")]),
        ]),
    ]);
    let ayşe = world.join("Ayşe");
    let ali = world.join("Ali");
    // Ayşe turns the last item into a heading; Ali joins the empty first item to the paragraph.
    world.member(ayşe).session.caret(2, 0);
    world.member(ayşe).session.run(Command::Heading(1));
    world.member(ali).session.caret(0, "önce".len());
    world.member(ali).session.run(Command::Delete {
        forward: true,
        to: None,
    });
    for who in [ayşe, ali] {
        for frame in world.member(who).collab.outgoing() {
            world.to_server.push_back((who, frame));
        }
    }
    world.settle();
    assert_eq!(world.server_page(), "p\"önce\" h1\"son\"");
    assert_eq!(world.page(ayşe), world.server_page());
    assert_eq!(world.page(ali), world.server_page());
    // The mending is not Ali's or Ayşe's to undo.
    assert!(!world.member(ali).session.run(Command::Undo) || world.page(ali).contains("h1"));
}
