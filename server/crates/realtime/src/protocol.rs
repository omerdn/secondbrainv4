//! Messages on `/ws` (ARCHITECTURE §10.1). The types are shared with the client in
//! [`contracts::ws`].

pub use contracts::ws::{
    Channel, ClientMessage, ErrorCode, Event, InvalidChannel, ServerMessage, UnsubscribeReason,
};
