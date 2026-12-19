use std::collections::VecDeque;

use serde_json::Value;
use yrs::sync::{Awareness, DefaultProtocol, Message, MessageReader, Protocol, SyncMessage};
use yrs::updates::decoder::{Decode, DecoderV1};
use yrs::updates::encoder::Encode;
use yrs::{Doc, ReadTxn, Transact, Update};

use super::*;
use crate::caret::{Point, Selection};
use crate::commands::Command;
use crate::document::Page;
use crate::fixtures::{Session, p, show};

/// Where frames from the web editor come from: it is not one of the members.
const WEB: usize = usize::MAX;

/// One person with the page open.
struct Member {
    session: Session,
    collab: Collab,
    open: bool,
}

/// The server as `notebooks::collab` is: one document and awareness, fanning changes out.
struct World {
    server: Awareness,
    /// The old (web) editor's copy, when it has the page open: y-prosemirror writes into it.
    web: Option<Doc>,
    members: Vec<Member>,
    to_server: VecDeque<(usize, Vec<u8>)>,
    to_member: VecDeque<(usize, Vec<u8>)>,
}

impl World {
    fn new(tree: Vec<crate::document::Node>) -> Self {
        let page = Page::new();
        page.append(&tree);
        Self::saved(&page.save())
    }

    /// A page as the server keeps it.
    fn saved(state: &[u8]) -> Self {
        let doc = Doc::new();
        let update = Update::decode_v1(state).unwrap();
        doc.transact_mut().apply_update(update).unwrap();
        Self {
            server: Awareness::new(doc),
            web: None,
            members: Vec::new(),
            to_server: VecDeque::new(),
            to_member: VecDeque::new(),
        }
    }

    /// Someone opens the page: an empty editor that the sync fills.
    fn join(&mut self, name: &str) -> usize {
        let session = Session::open(Page::new());
        let me = Me {
            id: format!("{name}-id"),
            name: name.to_owned(),
        };
        let collab = Collab::new(session.editor.page(), me);
        self.members.push(Member {
            session,
            collab,
            open: false,
        });
        let index = self.members.len() - 1;
        self.open(index);
        index
    }

    fn open(&mut self, index: usize) {
        self.members[index].open = true;
        for frame in self.members[index].collab.opened() {
            self.to_server.push_back((index, frame));
        }
        let state_vector = self.server.doc().transact().state_vector();
        self.to_member.push_back((
            index,
            Message::Sync(SyncMessage::SyncStep1(state_vector)).encode_v1(),
        ));
        if let Ok(present) = self.server.update() {
            self.to_member
                .push_back((index, Message::Awareness(present).encode_v1()));
        }
        self.settle();
    }

    /// The socket of `index` drops; the server forgets its cursor.
    fn drop_link(&mut self, index: usize) {
        self.members[index].open = false;
        self.members[index].collab.dropped();
        let client = self.members[index].session.editor.page().doc().client_id();
        self.server.remove_state(client);
        let others: Vec<usize> = self.others(index);
        if let Ok(update) = self.server.update_with_clients([client]) {
            let frame = Message::Awareness(update).encode_v1();
            for other in others {
                self.to_member.push_back((other, frame.clone()));
            }
        }
        self.settle();
    }

    fn others(&self, index: usize) -> Vec<usize> {
        (0..self.members.len())
            .filter(|other| *other != index && self.members[*other].open)
            .collect()
    }

    fn member(&mut self, index: usize) -> &mut Member {
        &mut self.members[index]
    }

    /// Runs a command for `index` and sends what it changed.
    fn run(&mut self, index: usize, command: Command) {
        let member = &mut self.members[index];
        member.session.run(command);
        for frame in member.collab.outgoing() {
            self.to_server.push_back((index, frame));
        }
        self.settle();
    }

    fn typing(&mut self, index: usize, text: &str) {
        for character in text.chars() {
            self.run(index, Command::Insert(character.to_string()));
        }
    }

    fn select(&mut self, index: usize, anchor: Point, focus: Point) {
        let member = &mut self.members[index];
        member.session.selection = Selection::new(anchor, focus);
        let selection = member.session.selection;
        if let Some(frame) = member
            .collab
            .select(&member.session.blocks, Some(selection))
        {
            self.to_server.push_back((index, frame));
        }
        self.settle();
    }

    /// Delivers everything on the way.
    fn settle(&mut self) {
        while self.deliver() {}
    }

    /// Delivers the next frame on the way; `false` when there was none.
    fn deliver(&mut self) -> bool {
        if let Some((from, frame)) = self.to_server.pop_front() {
            if from == WEB || self.members[from].open {
                self.serve(from, &frame);
            }
        } else if let Some((to, frame)) = self.to_member.pop_front() {
            let member = &mut self.members[to];
            if !member.open {
                return true;
            }
            let received = member.collab.receive(&frame);
            // The selection stays on its letters, as the view keeps it.
            let session = &mut member.session;
            let anchored = Anchored::new(session.editor.page(), &session.blocks, session.selection);
            for update in &received.updates {
                session.blocks = session.editor.receive(update).unwrap();
            }
            if !received.updates.is_empty() {
                session.selection = anchored
                    .and_then(|anchored| anchored.resolve(session.editor.page(), &session.blocks))
                    .map(|(anchor, focus)| Selection::new(anchor, focus))
                    .unwrap_or_else(|| crate::editor::clamp(&session.blocks, session.selection));
            }
            for reply in received.replies {
                self.to_server.push_back((to, reply));
            }
            // What the editor mended goes out, as the live page sends it.
            if !received.updates.is_empty() {
                for frame in self.members[to].collab.outgoing() {
                    self.to_server.push_back((to, frame));
                }
            }
        } else {
            return false;
        }
        true
    }

    fn serve(&mut self, from: usize, frame: &[u8]) {
        let mut decoder = DecoderV1::from(frame);
        let messages: Vec<Message> = MessageReader::new(&mut decoder)
            .map(Result::unwrap)
            .collect();
        for message in messages {
            match message {
                Message::Sync(SyncMessage::SyncStep2(update) | SyncMessage::Update(update)) => {
                    let decoded = Update::decode_v1(&update).unwrap();
                    self.server
                        .doc()
                        .transact_mut()
                        .apply_update(decoded)
                        .unwrap();
                    if let Some(web) = self.web.as_ref().filter(|_| from != WEB) {
                        let decoded = Update::decode_v1(&update).unwrap();
                        web.transact_mut().apply_update(decoded).unwrap();
                    }
                    let forward = Message::Sync(SyncMessage::Update(update)).encode_v1();
                    for other in self.others(from) {
                        self.to_member.push_back((other, forward.clone()));
                    }
                }
                Message::Awareness(update) => {
                    let forward = Message::Awareness(update.clone()).encode_v1();
                    self.server.apply_update(update).unwrap();
                    for other in self.others(from) {
                        self.to_member.push_back((other, forward.clone()));
                    }
                }
                other => {
                    if let Some(reply) = DefaultProtocol
                        .handle_message(&mut self.server, other)
                        .unwrap()
                    {
                        self.to_member.push_back((from, reply.encode_v1()));
                    }
                }
            }
        }
    }

    fn page(&mut self, index: usize) -> String {
        show(self.members[index].session.editor.tree())
    }

    fn server_page(&self) -> String {
        let state = self
            .server
            .doc()
            .transact()
            .encode_state_as_update_v1(&yrs::StateVector::default());
        show(&Page::open(&state).unwrap().read())
    }
}

#[test]
fn a_page_opens_and_edits_reach_everyone() {
    let mut world = World::new(vec![p("merhaba")]);
    let ayşe = world.join("Ayşe");
    let ali = world.join("Ali");
    assert_eq!(world.page(ayşe), "p\"merhaba\"");
    assert!(world.member(ayşe).collab.is_synced());

    world.member(ayşe).session.caret(0, "merhaba".len());
    world.typing(ayşe, " dünya");
    assert_eq!(world.page(ali), "p\"merhaba dünya\"");
    assert_eq!(world.server_page(), "p\"merhaba dünya\"");
}

#[test]
fn typing_at_the_same_time_in_one_paragraph_keeps_both() {
    let mut world = World::new(vec![p("ab")]);
    let ayşe = world.join("Ayşe");
    let ali = world.join("Ali");
    world.member(ayşe).session.caret(0, 1);
    world.member(ali).session.caret(0, 2);
    // Neither has seen the other's letter yet.
    world.member(ayşe).session.run(Command::Insert("x".into()));
    world.member(ali).session.run(Command::Insert("y".into()));
    for index in [ayşe, ali] {
        for frame in world.member(index).collab.outgoing() {
            world.to_server.push_back((index, frame));
        }
    }
    world.settle();
    assert_eq!(world.page(ayşe), "p\"axby\"");
    assert_eq!(world.page(ali), "p\"axby\"");
}

#[test]
fn what_was_typed_while_the_link_was_down_goes_out_when_it_is_back() {
    let mut world = World::new(vec![p("bir")]);
    let ayşe = world.join("Ayşe");
    let ali = world.join("Ali");
    world.drop_link(ayşe);

    world.member(ayşe).session.caret(0, "bir".len());
    world.typing(ayşe, " iki");
    world.member(ali).session.caret(0, 0);
    world.typing(ali, "0 ");
    assert_eq!(world.page(ali), "p\"0 bir\"");

    world.open(ayşe);
    assert_eq!(world.page(ayşe), "p\"0 bir iki\"");
    assert_eq!(world.page(ali), "p\"0 bir iki\"");
    assert_eq!(world.server_page(), "p\"0 bir iki\"");
}

#[test]
fn undo_takes_back_only_ones_own_typing_and_others_see_it() {
    let mut world = World::new(vec![p("not: ")]);
    let ayşe = world.join("Ayşe");
    let ali = world.join("Ali");
    world.member(ayşe).session.caret(0, "not: ".len());
    world.typing(ayşe, "kendi");
    world.member(ali).session.caret(0, "not: kendi".len());
    world.typing(ali, " başkası");
    world.run(ayşe, Command::Undo);
    assert_eq!(world.page(ayşe), "p\"not:  başkası\"");
    assert_eq!(world.page(ali), "p\"not:  başkası\"");
    // Ali's letters are not Ayşe's to undo.
    world.run(ayşe, Command::Undo);
    assert_eq!(world.page(ayşe), "p\"not:  başkası\"");
    world.run(ayşe, Command::Redo);
    assert_eq!(world.page(ali), "p\"not: kendi başkası\"");
}

#[test]
fn others_see_a_selection_where_it_is_and_it_moves_with_their_letters() {
    let mut world = World::new(vec![p("baş"), p("ikinci satır")]);
    let ayşe = world.join("Ayşe");
    let ali = world.join("Ali");
    world.select(ayşe, Point::new(1, 1), Point::new(1, "ikinci".len()));

    let blocks = world.member(ali).session.blocks.clone();
    let peers = world.member(ali).collab.peers(&blocks);
    assert_eq!(peers.len(), 1);
    assert_eq!(peers[0].name, "Ayşe");
    assert_eq!(peers[0].id.as_deref(), Some("Ayşe-id"));
    assert_eq!(peers[0].color, cursor_color("Ayşe-id"));
    assert_eq!(
        peers[0].selection,
        Some((Point::new(1, 1), Point::new(1, "ikinci".len())))
    );

    // Ali types in front of it: the selection stays on the same letters.
    world.member(ali).session.caret(1, 0);
    world.typing(ali, "ğ");
    let blocks = world.member(ali).session.blocks.clone();
    let peers = world.member(ali).collab.peers(&blocks);
    assert_eq!(
        peers[0].selection,
        Some((Point::new(1, "ği".len()), Point::new(1, "ğikinci".len())))
    );

    // Gone with the link.
    world.drop_link(ayşe);
    let blocks = world.member(ali).session.blocks.clone();
    assert!(world.member(ali).collab.peers(&blocks).is_empty());
}

#[test]
fn a_cursor_in_an_empty_paragraph_and_after_a_line_break_is_found() {
    let mut world = World::new(vec![p("")]);
    let ayşe = world.join("Ayşe");
    let ali = world.join("Ali");
    world.select(ayşe, Point::new(0, 0), Point::new(0, 0));
    let blocks = world.member(ali).session.blocks.clone();
    assert_eq!(
        world.member(ali).collab.peers(&blocks)[0].selection,
        Some((Point::new(0, 0), Point::new(0, 0)))
    );

    world.member(ali).session.caret(0, 0);
    world.typing(ali, "a");
    world.run(ali, Command::HardBreak);
    world.select(ayşe, Point::new(0, 2), Point::new(0, 2));
    let blocks = world.member(ali).session.blocks.clone();
    assert_eq!(
        world.member(ali).collab.peers(&blocks)[0].selection,
        Some((Point::new(0, 2), Point::new(0, 2)))
    );
}

#[test]
fn cursors_are_in_the_web_editors_form() {
    let mut world = World::new(vec![p("abc")]);
    let ayşe = world.join("Ayşe");
    world.select(ayşe, Point::new(0, 1), Point::new(0, 2));
    let client = world.member(ayşe).session.editor.page().doc().client_id();
    let state: Value =
        serde_json::from_str(&world.server.state::<Value>(client).unwrap().to_string()).unwrap();
    assert_eq!(state["user"]["name"], "Ayşe");
    assert_eq!(state["user"]["id"], "Ayşe-id");
    assert_eq!(state["user"]["color"], cursor_color("Ayşe-id"));
    let anchor = &state["cursor"]["anchor"];
    // `Y.relativePositionToJSON`: a position inside the text, leaning left.
    assert!(anchor["item"]["client"].is_number(), "{anchor}");
    assert!(anchor["item"]["clock"].is_number(), "{anchor}");
    assert_eq!(anchor["assoc"], -1);
}

#[test]
fn a_selection_stays_on_its_letters_while_others_type() {
    let page = Page::new();
    page.append(&[p("abc")]);
    let blocks = crate::blocks::blocks(&page.read());
    let selection = Selection::caret(Point::new(0, 2));
    let anchored = Anchored::new(&page, &blocks, selection).unwrap();

    let other = Page::open(&page.save()).unwrap();
    {
        let root = other
            .doc()
            .get_or_insert_xml_fragment(crate::document::PAGE_FIELD);
        let mut txn = other.doc().transact_mut();
        let Some(XmlOut::Element(paragraph)) = root.get(&txn, 0) else {
            panic!("a paragraph")
        };
        let Some(XmlOut::Text(text)) = paragraph.get(&txn, 0) else {
            panic!("its text")
        };
        text.insert(&mut txn, 0, "xyz");
    }
    let state = page.doc().transact().state_vector();
    let missing = other.doc().transact().encode_state_as_update_v1(&state);
    page.apply(&missing).unwrap();
    let blocks = crate::blocks::blocks(&page.read());
    assert_eq!(
        anchored.resolve(&page, &blocks),
        Some((Point::new(0, 5), Point::new(0, 5)))
    );
}

#[test]
fn the_cursor_colour_is_the_web_editors() {
    // `cursorColor("11111111-2222-3333-4444-555555555555")` in `collab.ts`.
    assert_eq!(
        cursor_color("11111111-2222-3333-4444-555555555555"),
        "#2563eb"
    );
    assert!(is_color(&cursor_color("başka")));
}

#[test]
fn nothing_goes_out_while_the_link_is_down() {
    let mut world = World::new(vec![p("a")]);
    let ayşe = world.join("Ayşe");
    world.drop_link(ayşe);
    world.member(ayşe).session.caret(0, 1);
    world.member(ayşe).session.run(Command::Insert("b".into()));
    assert!(world.member(ayşe).collab.outgoing().is_empty());
    assert!(!world.member(ayşe).collab.is_synced());
}

mod resilience;
