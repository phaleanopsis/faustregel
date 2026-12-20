//! Our bots for the Skat engine leaderboard (JSON lines on stdin/stdout, protocol version 1):
//! the rule bot V4 and the human-imitation network, card play (`play`) in plain suit games.
//! See `league/README.md`.

pub mod json;
pub mod net;
pub mod request;

use json::{quote, Value};
use skat_core::{RuleBot, RuleBotConfig};

pub enum Brain {
    RulesV4,
    Net(Box<net::Net>),
}

/// What to do after a message.
pub enum Reply {
    Answer(String),
    /// A notification (or a line that is not JSON): no answer.
    Silent,
    /// `bye`: exit.
    Bye,
}

pub struct Bot {
    pub name: String,
    pub author: Option<String>,
    pub brain: Brain,
    /// Adds the network's 32 logits to every answer (only for `league/check.py`).
    pub debug_logits: bool,
}

impl Bot {
    pub fn handle(&self, line: &str) -> Reply {
        let Ok(msg) = json::parse(line) else {
            return Reply::Silent; // not JSON: nothing we could answer
        };
        let kind = msg.get("type").and_then(Value::as_str).unwrap_or("");
        if kind == "bye" {
            return Reply::Bye;
        }
        let Some(id) = msg.get("id").and_then(Value::as_i64) else {
            return Reply::Silent; // start / event / end / unknown notifications
        };
        let body = match kind {
            "hello" => {
                let author = self
                    .author
                    .as_deref()
                    .map(|a| format!(", \"author\": {}", quote(a)))
                    .unwrap_or_default();
                format!(
                    "\"protocol\": 1, \"name\": {}{author}, \"capabilities\": [\"play\"], \"games\": [\"suit-plain\"]",
                    quote(&self.name)
                )
            }
            "play" => self.play(&msg),
            other => format!(
                "\"error\": {}",
                quote(&format!("unsupported request {other}"))
            ),
        };
        Reply::Answer(format!("{{\"id\": {id}, {body}}}"))
    }

    fn play(&self, msg: &Value) -> String {
        let decided = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| self.decide(msg)));
        match decided {
            Ok(Ok((card, logits))) => {
                let extra = match logits {
                    Some(l) if self.debug_logits => {
                        format!(
                            ", \"logits\": [{}]",
                            l.iter()
                                .map(|x| format!("{x:.6}"))
                                .collect::<Vec<_>>()
                                .join(", ")
                        )
                    }
                    _ => String::new(),
                };
                format!("\"card\": {}{extra}", quote(&card))
            }
            failed => {
                // Never lose a game to a bug: fall back to the first legal card of the request.
                let why = match failed {
                    Ok(Err(e)) => e,
                    _ => "panic".to_string(),
                };
                eprintln!("fallback: {why}");
                match request::cards(msg.get("legal"))
                    .ok()
                    .and_then(|l| l.first().copied())
                {
                    Some(c) => format!("\"card\": {}", quote(&c.ascii())),
                    None => format!("\"error\": {}", quote(&why)),
                }
            }
        }
    }

    fn decide(&self, msg: &Value) -> Result<(String, Option<Vec<f32>>), String> {
        let obs = request::observation(msg)?;
        let legal = request::cards(msg.get("legal"))?;
        if legal.iter().copied().collect::<skat_core::CardSet>() != obs.legal_moves {
            return Err("legal cards differ from the engine's".into());
        }
        if obs.legal_moves.len() == 1 {
            return Ok((obs.legal_moves.lowest().unwrap().ascii(), None));
        }
        match &self.brain {
            Brain::RulesV4 => Ok((
                RuleBot::decide_traced_with(&obs, RuleBotConfig::V4)
                    .card
                    .ascii(),
                None,
            )),
            Brain::Net(n) => n.decide(&obs).map(|(c, l)| (c.ascii(), Some(l))),
        }
    }
}
