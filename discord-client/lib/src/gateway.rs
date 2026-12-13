//! Discord gateway abstraction (Phase 07A architecture).
//!
//! The future official integration (OAuth2 + REST + Gateway
//! WebSocket, within Discord's developer policies) will
//! implement this trait against the real service. This phase
//! ships only [`LocalGateway`], which records messages
//! locally and returns synthetic ids — no network calls, no
//! user tokens, no self-bots, no private endpoints, and no
//! secrets embedded in the binary. The UI talks only to this
//! trait, so swapping in the real gateway later does not
//! touch the interface code.

/// Sends a message to a channel and returns the server-side
/// (or local) message id.
pub trait DiscordGateway {
    fn send_message(&mut self, channel: &str, content: &str) -> Result<String, String>;
}

/// Local-only gateway used until the official OAuth2/REST/
/// Gateway integration lands. Messages are marked as demo
/// data in the UI.
#[derive(Default)]
pub struct LocalGateway {
    sent: usize,
}

impl LocalGateway {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn sent_count(&self) -> usize {
        self.sent
    }
}

impl DiscordGateway for LocalGateway {
    fn send_message(&mut self, _channel: &str, _content: &str) -> Result<String, String> {
        self.sent += 1;
        Ok(format!("local-{}", self.sent))
    }
}
