//! A `play` request of the leaderboard protocol → our engine's [`Observation`].
//!
//! The request is self-contained (hand, legal cards, contract, all tricks, the put-away Skat
//! for the declarer), so the player needs no state between messages. Seats are the same as
//! ours: 0 = Vorhand, 1 = Mittelhand, 2 = Hinterhand.

use crate::json::Value;
use skat_core::{Card, CardSet, Contract, GameType, Observation, Position, Suit, Trick};

/// Game types we play: plain suit games, and suit Hand games for robustness. Grand, Null,
/// announcements and Ouvert are not ours (the handshake declares `suit-plain` only).
pub fn parse_game(name: &str) -> Result<Contract, String> {
    let (kind, hand) = match name.strip_suffix("-hand") {
        Some(k) => (k, true),
        None => (name, false),
    };
    let suit = match kind {
        "diamonds" => Suit::Diamonds,
        "hearts" => Suit::Hearts,
        "spades" => Suit::Spades,
        "clubs" => Suit::Clubs,
        _ => return Err(format!("unsupported game {name:?}")),
    };
    Ok(Contract::new(GameType::Suit(suit), hand))
}

fn card(v: &Value) -> Result<Card, String> {
    let s = v.as_str().ok_or("card is not a string")?;
    s.parse::<Card>()
        .map_err(|e| format!("bad card {s:?}: {e:?}"))
}

pub fn cards(v: Option<&Value>) -> Result<Vec<Card>, String> {
    v.and_then(Value::as_array)
        .ok_or("missing card list")?
        .iter()
        .map(card)
        .collect()
}

fn seat(v: Option<&Value>) -> Result<Position, String> {
    match v.and_then(Value::as_i64) {
        Some(i @ 0..=2) => Ok(Position::from_index(i as usize)),
        _ => Err("bad seat".into()),
    }
}

/// The observation of the player to move. Errors on anything inconsistent (the caller then
/// falls back to a legal card from the request).
pub fn observation(msg: &Value) -> Result<Observation, String> {
    let player = seat(msg.get("seat"))?;
    let declarer = seat(msg.get("declarer"))?;
    let contract = parse_game(
        msg.get("game")
            .and_then(Value::as_str)
            .ok_or("missing game")?,
    )?;
    let gt = contract.game_type;
    let hand: CardSet = cards(msg.get("hand"))?.into_iter().collect();

    let mut plays = Vec::new();
    let mut completed_tricks = Vec::new();
    for t in msg
        .get("tricks")
        .and_then(Value::as_array)
        .ok_or("missing tricks")?
    {
        let leader = seat(t.get("leader"))?;
        let cs = cards(t.get("cards"))?;
        let cs: [Card; 3] = cs
            .try_into()
            .map_err(|_| "a completed trick needs 3 cards")?;
        let winner = leader.offset(gt.trick_winner(cs));
        plays.extend(cs.iter().enumerate().map(|(i, &c)| (leader.offset(i), c)));
        completed_tricks.push(Trick {
            leader,
            cards: cs,
            winner,
        });
    }
    let mut current_trick = Vec::new();
    if let Some(t) = msg.get("trick").filter(|t| !t.is_null()) {
        let leader = seat(t.get("leader"))?;
        let cs = cards(t.get("cards"))?;
        if cs.len() > 2 {
            return Err("the open trick has 3 cards".into());
        }
        current_trick.extend(cs.iter().enumerate().map(|(i, &c)| (leader.offset(i), c)));
        if leader.offset(cs.len()) != player {
            return Err("not this seat's turn".into());
        }
    }
    plays.extend(current_trick.iter().copied());

    let skat = if player == declarer && !contract.hand {
        match msg.get("skat").filter(|s| !s.is_null()) {
            Some(s) => Some(cards(Some(s))?.into_iter().collect::<CardSet>()),
            None => return Err("the declarer's Skat is missing".into()),
        }
    } else {
        None
    };
    let lead = current_trick.first().map(|&(_, c)| c);
    let legal_moves = gt.legal_moves(hand, lead);
    if hand.len() as usize + plays.iter().filter(|(p, _)| *p == player).count() != 10 {
        return Err("hand and played cards do not add up to 10".into());
    }
    Ok(Observation {
        player,
        declarer,
        contract,
        hand,
        skat,
        plays,
        completed_tricks,
        current_trick,
        to_move: Some(player),
        legal_moves,
    })
}
