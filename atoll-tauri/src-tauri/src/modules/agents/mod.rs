//! The bridge between the island and the AI agents.
//!
//! Both Claude Code and OpenCode can ask the island for permission to do
//! something and can tell it when they are done. They do that over a tiny
//! HTTP server that only listens on 127.0.0.1 and only answers callers that
//! know the island's secret.

pub mod claude;
pub mod opencode;

use std::collections::HashMap;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};

use atoll_core::features::FeatureSet;
use atoll_core::models::{AgentDecision, AgentNotice, AgentRequest};
use atoll_win::http::{BridgeServer, Responder};

/// The port the bridge listens on.
pub const BRIDGE_PORT: u16 = 47812;

/// How long an agent waits for the user to answer.
pub const ANSWER_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(110);

/// Which agent is asking.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Agent {
    Claude,
    OpenCode,
}

impl Agent {
    /// The name shown on the island.
    pub fn name(self) -> &'static str {
        match self {
            Agent::Claude => "Claude Code",
            Agent::OpenCode => "OpenCode",
        }
    }
}

/// A message from an agent.
pub enum Message {
    /// The agent wants permission to do something.
    Permission {
        request: AgentRequest,
        /// Where the answer goes back to.
        reply: Sender<AgentDecision>,
    },
    /// The agent has something to say.
    Notice(AgentNotice),
}

/// The hub that owns the bridge and the waiting requests.
#[allow(dead_code)]
pub struct AgentHub {
    bridge: Option<BridgeServer>,
    token: String,
    inbox: Receiver<Message>,
    /// The requests the user still has to answer.
    pending: Vec<(String, AgentRequest, Sender<AgentDecision>)>,
    /// The short messages the island shows.
    notices: Vec<AgentNotice>,
    /// The answers the user already gave, by request id.
    answered: HashMap<String, AgentDecision>,
}

#[allow(dead_code)]
impl AgentHub {
    /// Start the bridge.
    pub fn start() -> AgentHub {
        let token = atoll_win::http::load_or_create_token(&atoll_core::paths::bridge_token_file());
        let (sender, inbox) = channel::<Message>();
        let hub = Arc::new(Mutex::new(HubState {
            sender: sender.clone(),
        }));

        let responder_hub = hub.clone();
        let responder: Responder = Arc::new(move |path, body| {
            handle_request(&responder_hub, path, body)
        });

        let bridge = BridgeServer::start(BRIDGE_PORT, &token, responder).ok();
        if bridge.is_none() {
            eprintln!("[atoll] the bridge could not start, the port {BRIDGE_PORT} is busy");
        }

        AgentHub {
            bridge,
            token,
            inbox,
            pending: Vec::new(),
            notices: Vec::new(),
            answered: HashMap::new(),
        }
    }

    /// The secret the agents have to send.
    pub fn token(&self) -> &str {
        &self.token
    }

    /// Whether the bridge is running.
    pub fn is_running(&self) -> bool {
        self.bridge.is_some()
    }

    /// Take the messages that arrived.
    pub fn poll(&mut self) {
        while let Ok(message) = self.inbox.try_recv() {
            match message {
                Message::Permission { request, reply } => {
                    let id = request.id.clone();
                    self.pending.push((id, request, reply));
                }
                Message::Notice(notice) => {
                    self.notices.push(notice);
                    if self.notices.len() > 20 {
                        self.notices.remove(0);
                    }
                }
            }
        }
    }

    /// The requests the user has to answer.
    pub fn pending(&self) -> &[(String, AgentRequest, Sender<AgentDecision>)] {
        &self.pending
    }

    /// The first request the user has to answer.
    pub fn first_pending(&self) -> Option<&AgentRequest> {
        self.pending.first().map(|(_, request, _)| request)
    }

    /// The messages the island shows.
    pub fn notices(&self) -> &[AgentNotice] {
        &self.notices
    }

    /// Take the newest message away.
    pub fn take_notice(&mut self) -> Option<AgentNotice> {
        if self.notices.is_empty() {
            None
        } else {
            Some(self.notices.remove(0))
        }
    }

    /// Answer a request.
    pub fn decide(&mut self, id: &str, decision: AgentDecision) {
        if let Some(index) = self.pending.iter().position(|(key, _, _)| key == id) {
            let (_, _, reply) = self.pending.remove(index);
            self.answered.insert(id.to_string(), decision);
            let _ = reply.send(decision);
        }
    }

    /// Answer the request that is on top.
    pub fn decide_first(&mut self, decision: AgentDecision) {
        if let Some((id, _, _)) = self.pending.first().cloned() {
            self.decide(&id, decision);
        }
    }

    /// The answer that was given for a request, if the agent asks again.
    pub fn answer(&self, id: &str) -> Option<AgentDecision> {
        self.answered.get(id).copied()
    }
}

/// The part of the hub the bridge thread shares with the main thread.
struct HubState {
    sender: Sender<Message>,
}

/// Handle a call from an agent.
fn handle_request(hub: &Arc<Mutex<HubState>>, path: &str, body: serde_json::Value) -> Option<String> {
    match path {
        "/permission" => {
            let agent = parse_agent(&body);
            let request = AgentRequest {
                id: body
                    .get("id")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string(),
                tool: body
                    .get("action")
                    .and_then(|v| v.as_str())
                    .unwrap_or("tool")
                    .to_string(),
                details: describe(body.get("resources"), body.get("message")),
                project: body
                    .get("project")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string(),
            };
            // The island shows the request and waits for the user.
            let (reply_tx, reply_rx) = channel::<AgentDecision>();
            {
                let state = hub.lock().unwrap_or_else(|e| e.into_inner());
                let _ = state.sender.send(Message::Permission {
                    request,
                    reply: reply_tx,
                });
            }
            // Wait for the user, but not forever.
            let decision = match reply_rx.recv_timeout(ANSWER_TIMEOUT) {
                Ok(decision) => decision,
                Err(_) => AgentDecision::Deny,
            };
            Some(
                serde_json::json!({
                    "decision": decision.as_str(),
                    "agent": agent.name(),
                })
                .to_string(),
            )
        }
        "/notify" => {
            let notice = AgentNotice {
                kind: body
                    .get("kind")
                    .and_then(|v| v.as_str())
                    .unwrap_or("info")
                    .to_string(),
                title: body
                    .get("title")
                    .and_then(|v| v.as_str())
                    .unwrap_or("OpenCode")
                    .to_string(),
                message: body
                    .get("message")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string(),
                project: body
                    .get("project")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string(),
            };
            let state = hub.lock().unwrap_or_else(|e| e.into_inner());
            let _ = state.sender.send(Message::Notice(notice));
            Some("{}".to_string())
        }
        _ => None,
    }
}

/// Which agent is calling.
fn parse_agent(body: &serde_json::Value) -> Agent {
    match body.get("agent").and_then(|v| v.as_str()).unwrap_or("") {
        "claude" => Agent::Claude,
        _ => Agent::OpenCode,
    }
}

/// Make a short text out of what the agent wants to do.
fn describe(resources: Option<&serde_json::Value>, message: Option<&serde_json::Value>) -> String {
    let mut text = String::new();
    if let Some(list) = resources.and_then(|v| v.as_array()) {
        for item in list {
            if let Some(value) = item.as_str() {
                if !text.is_empty() {
                    text.push('\n');
                }
                text.push_str(value);
            }
        }
    }
    if text.is_empty() {
        if let Some(message) = message.and_then(|v| v.as_str()) {
            text = message.to_string();
        }
    }
    if text.chars().count() > 600 {
        text = text.chars().take(600).collect::<String>() + "…";
    }
    text
}

/// Create the module when the bridge or one of the agents is switched on.
pub fn build(features: &FeatureSet) -> Option<AgentHub> {
    use atoll_core::features::FeatureId as F;
    let wanted = features.is_enabled(F::AiBridge)
        || features.is_enabled(F::ClaudeCode)
        || features.is_enabled(F::OpenCode);
    if !wanted {
        return None;
    }
    Some(AgentHub::start())
}
