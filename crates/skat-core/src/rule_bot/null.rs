//! Null: the declarer must not take a single trick, so everything is upside down. Nine rules of its own.
//!
//! **Gap** of a suit (for the declarer): compare my cards with the unseen ones from below, lowest with
//! lowest, second lowest with second lowest, and so on. If mine is always lower, nobody can ever force me to
//! win a trick in this suit (gap 0, "safe"). Otherwise the gap is the largest number of unseen cards too many
//! below one of my cards. ♥7 ♥9 ♥B against ♥8 ♥10 ♥D ♥K ♥A: 7 < 8, 9 < 10, J < Q, safe.
//!
//! A version with 15 rules was only 1 to 2 percentage points better in each role on real human Nulls; the user
//! prefers few rules. What the rules left out were: the partner's void suits, separate rules for sure and for risky
//! leads, and for safe and dangerous suits when throwing away.

use super::*;

/// How far a suit is from being safe, see the module text. Both sets hold cards of one suit.
pub(crate) fn null_gap(mine: CardSet, theirs: CardSet) -> u32 {
    // Within a suit the cards are ordered by index in Null.
    mine.iter()
        .enumerate()
        .take(theirs.len() as usize) // no unseen card is left for the others
        .map(|(i, c)| {
            let below = theirs.iter().filter(|&x| x < c).count();
            below.saturating_sub(i) as u32
        })
        .max()
        .unwrap_or(0)
}

const NINE: u8 = Rank::Nine as u8;

impl Ctx<'_> {
    pub(super) fn null_play(&self, t: &mut Tracer) -> Card {
        let declarer = self.k.is_declarer();
        let who = format!("Alleinspieler: {}", de::pos(self.k.declarer()));
        let Some((winner, best)) = self.k.current_winner() else {
            t.ask("n_leads", true, "");
            return if t.ask("n_lead_declarer", declarer, who) {
                t.act("n_d_lead", self.null_declarer_lead())
            } else {
                self.null_defender_lead(t)
            };
        };
        t.ask("n_leads", false, "");
        let lead = self.eff(self.k.current_trick()[0].1);
        let follows = self.eff(self.legal.lowest().unwrap()) == lead;
        if !t.ask("n_follows", follows, de::suit(lead)) {
            return if t.ask("n_throw_declarer", declarer, who) {
                let pick = self.legal.iter().max_by_key(|&c| {
                    let s = self.eff(c);
                    let gap = null_gap(self.mine(s), self.k.unseen_in(s));
                    (gap, c.rank() as u8, Reverse(c.index()))
                });
                t.act("n_d_throw", pick.unwrap())
            } else {
                let pick = self.legal.iter().max_by_key(|&c| {
                    let len = self.mine(self.eff(c)).len();
                    (Reverse(len), c.rank() as u8, Reverse(c.index()))
                });
                t.act("n_e_throw", pick.unwrap())
            };
        }
        let lies = format!("vorn: {} mit {}", de::pos(winner), de::card(best));
        let decl = self.k.declarer();
        let done = self.k.current_trick().iter().any(|&(p, _)| p == decl);
        if t.ask("n_e_escaped", done && winner != decl, lies.clone()) {
            return t.act("n_e_unload", self.gt.highest(self.legal).unwrap());
        }
        let over = self.filter(self.legal, |c| c > best);
        let partner_high = Some(winner) == self.k.partner() && best.rank() as u8 >= NINE;
        if t.ask(
            "n_e_partner_high",
            partner_high && !over.is_empty(),
            lies.clone(),
        ) {
            return t.act("n_e_over", self.gt.lowest(over).unwrap());
        }
        let under = self.filter(self.legal, |c| c < best);
        if t.ask("n_under", !under.is_empty(), lies) {
            return t.act("n_duck", self.gt.highest(under).unwrap());
        }
        t.act("n_low", self.gt.lowest(self.legal).unwrap())
    }

    /// The highest card with at most one lower and at least three higher cards out; if there is none, the one with
    /// the fewest lower cards out. Never one that nobody can beat, if possible.
    fn null_declarer_lead(&self) -> Card {
        let unseen = self.k.unseen();
        let pick = self.legal.iter().min_by_key(|&c| {
            let below = (self.gt.weaker_in_suit(c) & unseen).len();
            let above = (self.gt.stronger_in_suit(c) & unseen).len();
            let now = below <= 1 && above >= 3;
            let order = if now { 7 - c.rank() as u32 } else { below };
            (above == 0, !now, order, c.index())
        });
        pick.unwrap()
    }

    fn null_defender_lead(&self, t: &mut Tracer) -> Card {
        let decl = self.k.declarer();
        let back = self.obs.completed_tricks.iter().rev().find_map(|trick| {
            let s = self.eff(trick.cards[0]);
            let low = self.gt.lowest(self.mine(s))?;
            (Some(trick.leader) == self.k.partner()
                && !self.k.is_void(decl, s)
                && low.rank() as u8 <= NINE)
                .then_some(low)
        });
        if t.ask(
            "n_e_partner_suit",
            back.is_some(),
            back.map_or(String::new(), de::card),
        ) {
            return t.act("n_e_return", back.unwrap());
        }
        let pick = self.legal.iter().min_by_key(|&c| {
            let s = self.eff(c);
            let void = self.k.is_void(decl, s);
            (void, self.mine(s).len(), c.rank() as u8, c.index())
        });
        t.act("n_e_lead", pick.unwrap())
    }
}
