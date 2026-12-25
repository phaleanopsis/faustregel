//! faustregel for the Skat engine leaderboard (JSON lines on stdin/stdout, protocol version 1):
//! bidding by [`skat_core::bidding`], card play by the rule bot's decision tree (V4).

pub mod json;
pub mod request;

use json::{quote, Value};
use skat_core::bidding::{choose_game, plan, sure_value, BiddingRules};
use skat_core::setup::hand_strength;
use skat_core::{CardSet, GameType, RuleBot, RuleBotConfig, Suit};
use std::collections::HashMap;

/// Plain and Hand games. The bot never picks a Hand game itself, but others may, and a bidding program has to know
/// one. The house agent plays the rest (Ouvert, announcements).
pub const GAMES: [&str; 6] = [
    "suit-plain",
    "suit-hand",
    "grand-plain",
    "grand-hand",
    "null-plain",
    "null-hand",
];

/// What to do after a message.
pub enum Reply {
    Answer(String),
    /// A notification (or a line that is not JSON): no answer.
    Silent,
    /// `bye`: exit.
    Bye,
}

pub struct Bot {
    name: String,
    /// The game chosen together with the discard, and the ten cards it was chosen for: `declare` no longer shows
    /// the discard. Per table and seat, dropped at the end of the table.
    chosen: HashMap<(String, i64), (GameType, CardSet)>,
}

impl Bot {
    pub fn new(name: &str) -> Bot {
        Bot {
            name: name.into(),
            chosen: HashMap::new(),
        }
    }

    pub fn handle(&mut self, line: &str) -> Reply {
        let Ok(msg) = json::parse(line) else {
            return Reply::Silent;
        };
        let kind = msg.get("type").and_then(Value::as_str).unwrap_or("");
        match kind {
            "bye" => return Reply::Bye,
            "end" => {
                self.chosen.remove(&table(&msg));
            }
            _ => {}
        }
        let Some(id) = msg.get("id").and_then(Value::as_i64) else {
            return Reply::Silent; // start / event / end / unknown notifications
        };
        let answer =
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| self.answer(kind, &msg)))
                .unwrap_or_else(|_| Err("internal error".into()));
        let body = answer.unwrap_or_else(|why| {
            eprintln!("faustregel: {why}");
            // Never lose a game to a bug: the first legal card of the request.
            let legal = request::cards(msg.get("legal")).ok();
            match legal.and_then(|l| l.first().copied()) {
                Some(c) if kind == "play" => format!("\"card\": {}", quote(&c.ascii())),
                _ => format!("\"error\": {}", quote(&why)),
            }
        });
        Reply::Answer(format!("{{\"id\": {id}, {body}}}"))
    }

    fn answer(&mut self, kind: &str, msg: &Value) -> Result<String, String> {
        let rules = BiddingRules::default();
        let number = |key: &str| {
            msg.get(key)
                .and_then(Value::as_i64)
                .and_then(|n| u32::try_from(n).ok())
                .ok_or(format!("missing {key}"))
        };
        Ok(match kind {
            "hello" => format!(
                "\"protocol\": 1, \"name\": {}, \"capabilities\": [\"bidding\", \"play\"], \"games\": [{}]",
                quote(&self.name),
                GAMES.map(quote).join(", ")
            ),
            "bid" => {
                let min = number("min")?;
                if min <= plan(hand(msg, 10)?, &rules).limit {
                    format!("\"bid\": {min}")
                } else {
                    "\"bid\": null".into()
                }
            }
            "hold" => {
                let hold = number("value")? <= plan(hand(msg, 10)?, &rules).limit;
                format!("\"hold\": {hold}")
            }
            "hand_game" => "\"hand_game\": false".into(),
            "discard" => {
                let twelve = hand(msg, 12)?;
                let (game, discard) = choose_game(twelve, number("bid")?, &rules);
                self.chosen.insert(table(msg), (game, twelve - discard));
                let cards: Vec<String> = discard.iter().map(|c| quote(&c.ascii())).collect();
                format!("\"discard\": [{}]", cards.join(", "))
            }
            "declare" => {
                let ten = hand(msg, 10)?;
                let game = match self.chosen.get(&table(msg)) {
                    Some(&(game, cards)) if cards == ten => game,
                    _ => game_for(ten, number("bid")?),
                };
                let hand_game = msg.get("hand_game") == Some(&Value::Bool(true));
                let suffix = if hand_game { "-hand" } else { "" };
                format!("\"game\": {}", quote(&format!("{}{suffix}", game_name(game))))
            }
            "play" => {
                let obs = request::observation(msg)?;
                let legal: CardSet = request::cards(msg.get("legal"))?.into_iter().collect();
                if legal != obs.legal_moves {
                    return Err("legal cards differ from the engine's".into());
                }
                let card = RuleBot::decide_traced_with(&obs, RuleBotConfig::V4).card;
                format!("\"card\": {}", quote(&card.ascii()))
            }
            other => return Err(format!("unsupported request {other}")),
        })
    }
}

fn table(msg: &Value) -> (String, i64) {
    let name = msg.get("table").and_then(Value::as_str).unwrap_or("");
    let seat = msg.get("seat").and_then(Value::as_i64).unwrap_or(-1);
    (name.into(), seat)
}

fn hand(msg: &Value, size: u32) -> Result<CardSet, String> {
    let cards: CardSet = request::cards(msg.get("hand"))?.into_iter().collect();
    if cards.len() == size {
        Ok(cards)
    } else {
        Err(format!("expected {size} cards, got {}", cards.len()))
    }
}

/// A game for ten cards after a discard that was not ours (the program was restarted in between): the game we would
/// bid on if it reaches the bid, else the strongest suit game that does, else the most valuable one.
fn game_for(ten: CardSet, bid: u32) -> GameType {
    let value = |g: GameType| sure_value(ten, g);
    if let Some(g) = plan(ten, &BiddingRules::default()).game {
        if value(g) >= bid {
            return g;
        }
    }
    Suit::ALL
        .into_iter()
        .map(GameType::Suit)
        .max_by_key(|&g| (value(g).min(bid), hand_strength(ten, g)))
        .unwrap()
}

/// The protocol's name of a plain game.
pub fn game_name(game: GameType) -> &'static str {
    match game {
        GameType::Suit(Suit::Diamonds) => "diamonds",
        GameType::Suit(Suit::Hearts) => "hearts",
        GameType::Suit(Suit::Spades) => "spades",
        GameType::Suit(Suit::Clubs) => "clubs",
        GameType::Grand => "grand",
        GameType::Null => "null",
    }
}
