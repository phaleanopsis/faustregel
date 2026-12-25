//! Simple bidding: is this hand worth a game, which one, and how high?
//!
//! Like the rule bot's card play it is a short chain of yes/no questions about things a player counts at a glance
//! (trumps, Jacks, Aces, gaps in Null). The limits were set by letting the rule bot (V4) play hundreds of thousands
//! of such hands (`examples/bidding_table.rs`).
//!
//! [`plan`] looks at ten cards and gives the highest bid; [`auction`] finds the declarer; [`choose_game`] picks
//! game and discard after the Skat was picked up. Hand games, Ouvert and announcements are not considered.

use crate::card::{Card, Rank, Suit};
use crate::cards::CardSet;
use crate::deal::Deal;
use crate::position::Position;
use crate::rule_bot::null::null_gap;
use crate::rule_bot::TreeNode;
use crate::rules::{Contract, GameType};
use crate::scoring::{matadors, GameResult};
use crate::setup::{best_discard, hand_strength, Setup};

/// What a player counts in ten cards.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HandCount {
    pub jacks: u32,
    /// The best trump suit and the number of trumps with it (Jacks included).
    pub suit: Suit,
    pub trumps: u32,
    /// Aces outside the trump suit.
    pub side_aces: u32,
    pub aces: u32,
    /// Tens with the Ace of the same suit.
    pub covered_tens: u32,
    /// Sum of the Null gaps of all suits (see [`crate::rule_bot::null`]): 0 = nobody can force me to take a trick.
    pub null_gap: u32,
}

impl HandCount {
    /// `known`: cards that nobody can hold any more (the discard).
    pub fn new(hand: CardSet, known: CardSet) -> HandCount {
        let strength = |s: Suit| hand_strength(hand, GameType::Suit(s));
        let suit = Suit::ALL.into_iter().max_by_key(|&s| strength(s)).unwrap();
        let has = |s: Suit, r: Rank| hand.contains(Card::new(s, r));
        let count =
            |f: &dyn Fn(Suit) -> bool| Suit::ALL.into_iter().filter(|&s| f(s)).count() as u32;
        let unseen = CardSet::ALL - hand - known;
        HandCount {
            jacks: (hand & CardSet::JACKS).len(),
            suit,
            trumps: (hand & GameType::Suit(suit).trumps()).len(),
            side_aces: count(&|s| s != suit && has(s, Rank::Ace)),
            aces: count(&|s| has(s, Rank::Ace)),
            covered_tens: count(&|s| has(s, Rank::Ace) && has(s, Rank::Ten)),
            null_gap: Suit::ALL
                .into_iter()
                .map(|s| null_gap(hand & CardSet::of_suit(s), unseen & CardSet::of_suit(s)))
                .sum(),
        }
    }
}

/// All values that can be bid, lowest first: 18, 20, 22, 23, 24, 27, …
pub fn bid_values() -> Vec<u32> {
    let mut v: Vec<u32> = [(9, 18), (10, 18), (11, 18), (12, 18), (24, 11)]
        .into_iter()
        .flat_map(|(base, most)| (2..=most).map(move |m| base * m))
        .chain([23, 35, 46, 59])
        .collect();
    v.sort_unstable();
    v.dedup();
    v
}

/// The value the declarer can count on without Schneider: base × (matadors + 1).
pub fn sure_value(cards: CardSet, game: GameType) -> u32 {
    let base = Contract::new(game, false).base_value();
    matadors(cards, game).map_or(base, |m| base * (m.count + 1))
}

/// Who declares and what they bid, given the highest value each player would play for (0 = never). Middlehand
/// bids to Forehand, then Rearhand to the winner; the one who listens holds an equal value. If both others pass,
/// Forehand needs 18. `None`: nobody plays.
pub fn auction(limits: [u32; 3]) -> Option<(Position, u32)> {
    let values = bid_values();
    let duel = |listener: Option<Position>, caller: Position, bid: u32| {
        let holds = |p: Position, v: u32| limits[p.index()] >= v;
        let mut now = bid;
        for &v in values.iter().filter(|&&v| v > bid) {
            if !holds(caller, v) {
                return (listener, now);
            }
            now = v;
            if !listener.is_some_and(|l| holds(l, v)) {
                return (Some(caller), now);
            }
        }
        (listener, now)
    };
    let (first, bid) = duel(Some(Position::Forehand), Position::Middlehand, 0);
    let (winner, bid) = duel(first, Position::Rearhand, bid);
    match (winner?, bid) {
        (p, 0) => (limits[p.index()] >= 18).then_some((p, 18)),
        (p, bid) => Some((p, bid)),
    }
}

/// The best two cards to put away for Null: the smallest gaps, then the highest cards.
pub fn null_discard(cards12: CardSet) -> (CardSet, u32) {
    let v = cards12.to_vec();
    let mut best = (CardSet::EMPTY, u32::MAX, 0);
    for i in 0..v.len() {
        for j in i + 1..v.len() {
            let d = CardSet::single(v[i]).with(v[j]);
            let gap = HandCount::new(cards12 - d, d).null_gap;
            let high = v[i].rank() as u32 + v[j].rank() as u32;
            if gap < best.1 || gap == best.1 && high > best.2 {
                best = (d, gap, high);
            }
        }
    }
    (best.0, best.1)
}

/// The best discard for `game`.
pub fn discard_for(cards12: CardSet, game: GameType) -> CardSet {
    match game {
        GameType::Null => null_discard(cards12).0,
        _ => best_discard(cards12, game).0,
    }
}

/// The limits of the questions.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BiddingRules {
    /// Suit game: trumps + Jacks + side Aces (a Jack counts twice, it is a trump as well).
    pub suit: u32,
    /// The same with at least six trumps.
    pub suit_long: u32,
    /// Grand: Jacks + Aces + Tens with their Ace, with at least one Jack.
    pub grand: u32,
    /// Grand after the Skat: higher, because the two extra cards are already counted.
    pub grand_after: u32,
    /// Null: at most this sum of gaps.
    pub null: u32,
    /// Null after the Skat, if a suit game reaches its limit as well.
    pub null_over_suit: u32,
}

impl Default for BiddingRules {
    fn default() -> BiddingRules {
        BiddingRules {
            suit: 8,
            suit_long: 7,
            grand: 5,
            grand_after: 6,
            null: 2,
            null_over_suit: 0,
        }
    }
}

/// The questions of [`plan`] as a tree (German, like [`crate::rule_bot::DECISION_TREE`]).
#[rustfmt::skip]
pub const BIDDING_TREE: &[TreeNode] = &[
    TreeNode { id: "b_grand", text: "Stark genug für Grand?", help: "Buben + Asse + Zehnen mit Ass derselben Farbe: mindestens 5, und mindestens ein Bube.", yes: Some("b_play_grand"), no: Some("b_suit") },
    TreeNode { id: "b_play_grand", text: "Grand reizen", help: "Bis zum Wert des Grands reizen: 24 × (Spitzen + 1).", yes: None, no: None },
    TreeNode { id: "b_suit", text: "Stark genug für Farbe?", help: "Trümpfe (mit Buben) + Buben + Asse außerhalb der Trumpffarbe: mindestens 8, ab 6 Trümpfen mindestens 7. Zum Beispiel 5 Trümpfe mit 2 Buben und 1 Ass, oder 6 Trümpfe mit 1 Buben.", yes: Some("b_play_suit"), no: Some("b_null") },
    TreeNode { id: "b_play_suit", text: "Farbspiel reizen", help: "Bis zum Wert des Farbspiels reizen: Grundwert × (Spitzen + 1).", yes: None, no: None },
    TreeNode { id: "b_null", text: "Sicher genug für Null?", help: "Summe der Lücken über alle Farben höchstens 2. (Lücke: meine Karten einer Farbe von unten mit den übrigen verglichen, kleinste gegen kleinste; wie viele fremde Karten zu viel darunter liegen.)", yes: Some("b_play_null"), no: Some("b_pass") },
    TreeNode { id: "b_play_null", text: "Null reizen", help: "Bis 23 reizen.", yes: None, no: None },
    TreeNode { id: "b_pass", text: "Passen", help: "Kein Spiel ist stark genug.", yes: None, no: None },
];

/// What ten cards are worth.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Plan {
    /// The game in mind, `None` = pass. The Skat may change it.
    pub game: Option<GameType>,
    /// The highest value to bid (0 = pass).
    pub limit: u32,
    /// The action reached in [`BIDDING_TREE`].
    pub node: &'static str,
}

impl BiddingRules {
    fn grand_ok(&self, c: &HandCount, limit: u32) -> bool {
        c.jacks > 0 && c.jacks + c.aces + c.covered_tens >= limit
    }

    fn suit_ok(&self, c: &HandCount) -> bool {
        let limit = if c.trumps >= 6 {
            self.suit_long
        } else {
            self.suit
        };
        c.trumps + c.jacks + c.side_aces >= limit
    }
}

/// Which game to bid for with ten cards, and how high.
pub fn plan(hand: CardSet, rules: &BiddingRules) -> Plan {
    let c = HandCount::new(hand, CardSet::EMPTY);
    let (game, node) = if rules.grand_ok(&c, rules.grand) {
        (GameType::Grand, "b_play_grand")
    } else if rules.suit_ok(&c) {
        (GameType::Suit(c.suit), "b_play_suit")
    } else if c.null_gap <= rules.null {
        (GameType::Null, "b_play_null")
    } else {
        return Plan {
            game: None,
            limit: 0,
            node: "b_pass",
        };
    };
    Plan {
        game: Some(game),
        limit: sure_value(hand, game),
        node,
    }
}

/// Game and discard after picking up the Skat, for a bid of `bid`: the same counts, now of the ten cards that are
/// left, with [`BiddingRules::grand_after`] for Grand. A game worth less than the bid is only chosen if there is no other.
pub fn choose_game(cards12: CardSet, bid: u32, rules: &BiddingRules) -> (GameType, CardSet) {
    let enough = |g: GameType| sure_value(cards12, g) >= bid;
    let count = |d: CardSet| HandCount::new(cards12 - d, d);
    let grand = best_discard(cards12, GameType::Grand).0;
    if enough(GameType::Grand) && rules.grand_ok(&count(grand), rules.grand_after) {
        return (GameType::Grand, grand);
    }
    let suit = Suit::ALL
        .into_iter()
        .map(GameType::Suit)
        .filter(|&g| enough(g))
        .map(|g| (g, best_discard(cards12, g)))
        .max_by_key(|&(_, (_, score))| score)
        .map(|(g, (d, _))| (g, d));
    let suit_ok = suit.is_some_and(|(_, d)| rules.suit_ok(&count(d)));
    let (null, gap) = null_discard(cards12);
    let most = if suit_ok {
        rules.null_over_suit
    } else {
        rules.null
    };
    if enough(GameType::Null) && gap <= most {
        return (GameType::Null, null);
    }
    suit.unwrap_or_else(|| {
        // Overbid for every suit game: the most valuable game, which needs the fewest extra levels.
        if enough(GameType::Grand) {
            return (GameType::Grand, grand);
        }
        let g = Suit::ALL
            .into_iter()
            .map(GameType::Suit)
            .max_by_key(|&g| sure_value(cards12, g))
            .unwrap();
        (g, best_discard(cards12, g).0)
    })
}

/// Bidding, Skat and discard with the same rules for all three players → the setup and the bid. `None`: all pass.
pub fn bid_setup(deal: &Deal, rules: &BiddingRules) -> Option<(Setup, u32)> {
    bid_setup_with(deal, [rules; 3])
}

/// The same with rules for each seat.
pub fn bid_setup_with(deal: &Deal, rules: [&BiddingRules; 3]) -> Option<(Setup, u32)> {
    let limits = Position::ALL.map(|p| plan(deal.hand(p), rules[p.index()]).limit);
    let (declarer, bid) = auction(limits)?;
    let (game, discard) = choose_game(
        deal.hand(declarer) | deal.skat,
        bid,
        rules[declarer.index()],
    );
    let setup = Setup {
        declarer,
        contract: Contract::new(game, false),
        discard: Some(discard),
    };
    Some((setup, bid))
}

/// The declarer's score if they bid `bid`: a game worth less than that is lost, whatever the cards, and counts as
/// the lowest multiple of its base value that reaches the bid. → (won, declarer's score)
pub fn score_with_bid(result: &GameResult, bid: u32) -> (bool, i32) {
    if result.game_value >= bid {
        return (result.declarer_won, result.declarer_score);
    }
    let base = result.contract.base_value();
    let value = bid.div_ceil(base) * base;
    (false, -2 * value as i32 - 50)
}
