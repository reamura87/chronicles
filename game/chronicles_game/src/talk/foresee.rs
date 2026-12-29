//! Whoever listens begins to think before the other one is done. When the
//! player stops typing for a moment, the voice is given the line as it stands.
//! If it is then sent as it is, the answer is on its way already; if they go
//! on writing, it is forgotten again.
use super::*;

/// Seconds the hands rest before the line is taken for whole.
const RESTS: f32 = 0.35;
/// Fewer letters than this are hardly a line.
const LEAST: usize = 3;

#[derive(Default)]
pub(super) struct Foresight {
    /// How many letters there were, a mark of which, and since when.
    line: (usize, u64),
    rests: f32,
    /// What was asked for that line.
    asked: Option<(String, Ticket)>,
}

impl Foresight {
    /// The answer that has been begun, if it is the one to this very moment.
    pub fn met(&mut self, moment: &str) -> Option<Ticket> {
        let (thought, ticket) = self.asked.take()?;
        if thought == moment {
            return Some(ticket);
        }
        self.asked = Some((thought, ticket));
        None
    }

    fn forget(&mut self, speech: &Speech) {
        if let Some((_, ticket)) = self.asked.take() {
            speech.cancel(ticket);
        }
    }
}

impl Session {
    pub(super) fn foresee(&mut self, society: &chronicles_mind::Society, speech: &Speech, dt: f32) {
        let line = self.input.trim();
        let open = self.waiting.is_none()
            && !self.leaving
            && !self.ended
            && line.chars().count() >= LEAST
            && !line.starts_with('/');
        let now = (line.len(), if open { hash_str(line) } else { 0 });
        if now != self.foresight.line {
            self.foresight.line = now;
            self.foresight.rests = 0.;
            self.foresight.forget(speech);
            return;
        }
        if !open || self.foresight.asked.is_some() {
            return;
        }
        let before = self.foresight.rests;
        self.foresight.rests += dt;
        // Once for every line.
        if before >= RESTS || self.foresight.rests < RESTS {
            return;
        }
        if !matches!(speech.state(), VoiceState::Ready(_)) {
            return;
        }
        let moment = self.conversation.prepare(society, line).moment;
        let ticket = speech.ask(Conversation::system(), &self.conversation.dossier, &moment);
        self.foresight.asked = ticket.map(|t| (moment, t));
    }
}
