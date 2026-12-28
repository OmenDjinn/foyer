//! Which extension answer is still wanted (phase 4 spec 3.7, ledger r27-DM-11).
//!
//! The host takes a [`Ticket`] when it issues a request for the selected game: the game key and a
//! generation number that grows with every request. An answer travels with its ticket; the app
//! applies it only when [`AnswerGate::is_current`] says yes: the ticket is the newest one issued
//! **and** its key is the key the app shows now. So an answer for game A that arrives after the
//! user moved to game B is dropped, and of two answers for the same game only the one of the
//! newest request is applied, whatever order they arrive in.

use std::sync::atomic::{AtomicU64, Ordering};

/// The request an answer belongs to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ticket {
    /// Grows with every issued request (1, 2, ...).
    pub generation: u64,
    /// The game key the request was issued for.
    pub key: String,
}

/// The generation counter of one kind of request (the selection's metadata).
#[derive(Debug, Default)]
pub struct AnswerGate {
    newest: AtomicU64,
}

impl AnswerGate {
    pub fn new() -> AnswerGate {
        AnswerGate::default()
    }

    /// Take the ticket of a new request; every older ticket stops being current.
    pub fn issue(&self, key: &str) -> Ticket {
        Ticket {
            generation: self.newest.fetch_add(1, Ordering::SeqCst) + 1,
            key: key.to_string(),
        }
    }

    /// Is an answer with ticket `t` still wanted, now that the app shows `shown_key` (the key of
    /// the selected game, `None` when nothing is selected)? Only the newest ticket, for the key
    /// shown now.
    pub fn is_current(&self, t: &Ticket, shown_key: Option<&str>) -> bool {
        t.generation == self.newest.load(Ordering::SeqCst) && shown_key == Some(t.key.as_str())
    }

    /// The generation of the newest ticket (0 before the first).
    pub fn newest(&self) -> u64 {
        self.newest.load(Ordering::SeqCst)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_newest_ticket_for_the_shown_key_is_current() {
        let g = AnswerGate::new();
        let a = g.issue("g1-a");
        assert!(g.is_current(&a, Some("g1-a")));
        assert!(!g.is_current(&a, Some("g1-b")), "another game is shown");
        assert!(!g.is_current(&a, None), "nothing is shown");
        let b = g.issue("g1-b");
        assert!(
            !g.is_current(&a, Some("g1-a")),
            "a newer request was issued"
        );
        assert!(g.is_current(&b, Some("g1-b")));
        assert_eq!(g.newest(), 2);
    }
}
