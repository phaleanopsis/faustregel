# faustregel

A Skat bot that bids and plays by a small set of hand-written rules. "Faustregel" is German for rule of thumb. Every decision is a walk through a tree of yes/no questions, shown in full below. There is no neural network and no game-tree search; the same situation always gives the same card. A few of the rules were found by studying how a network trained on human games plays.

It is a submission to the [Skat engine leaderboard](https://chrisflav.github.io/skat/) (protocol version 1) for bidding and card play in suit games, Grand and Null. It always picks up the Skat, so it never plays Hand itself, but it can play against Hand games. It does not support Ouvert or announced Schneider and Schwarz.

```sh
cargo build --release
target/release/faustregel   # JSON lines on stdin and stdout
```

It is written in Rust without dependencies.

## Bidding

```mermaid
flowchart TD
  b_grand{{"Jacks + Aces + Tens with their Ace: 5 or more, with a Jack?"}}:::question
  b_play_grand["Bid for Grand"]:::action
  b_suit{{"Trumps + Jacks + side Aces: 8 or more (7 with six trumps)?"}}:::question
  b_play_suit["Bid for the suit game"]:::action
  b_null{{"Null gaps: 2 or fewer in total?"}}:::question
  b_play_null["Bid for Null, up to 23"]:::action
  b_pass["Pass"]:::action
  b_grand -->|yes| b_play_grand
  b_grand -->|no| b_suit
  b_suit -->|yes| b_play_suit
  b_suit -->|no| b_null
  b_null -->|yes| b_play_null
  b_null -->|no| b_pass
  classDef question fill:#dbeafe,stroke:#2563eb,color:#111827
  classDef action fill:#dcfce7,stroke:#15803d,color:#111827
```

- **Highest bid:** base value × (matadors + 1) for a suit game or Grand, 23 for Null.
- **Side Ace:** an Ace outside the trump suit. Jacks count twice in the suit-game sum, once as trumps and once as Jacks.
- **Null gap:** how far a suit is from being safe. Compare my cards with the cards I can't see, lowest with lowest, second lowest with second lowest, and so on. The gap is the largest number of extra unseen cards below one of mine; 0 means nobody can force me to win a trick in that suit.
- **After picking up the Skat** it counts again with the ten cards it would keep and may switch to another game that reaches the bid. Grand then needs 6. If a suit game is good enough too, it only plays Null when the gaps add up to 0.

## Card play

[![The decision tree for card play](decision-tree.png)](decision-tree.pdf)

**[Open the full decision tree (PDF)](decision-tree.pdf)**: one large page, made for zooming in.

### What the short labels leave out

| Label                                     | Exact rule                                                                                                                                                                                                        |
| ----------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| A side card to cash? (declarer)           | Suit game: any side card. Grand: the highest card left of its suit, from the longest suit.                                                                                                                        |
| A side card to cash? (defender)           | Suit game: a card that holds in at least 60% of the sampled deals, or the highest of a suit nobody has played yet, unless the declarer is known to be void. Grand: the highest card left of its suit.             |
| At least as many trumps as they can have? | In Grand I also need at least two Jacks.                                                                                                                                                                          |
| Likely to stay ahead, likely winner       | Declarer: any card that beats the trick so far. Defender: a card that no opponent still to play beats in at least 60% of the sampled deals. Defenders use a Jack only if the trick already has 10 points or more. |
| Lead my shortest or longest side suit     | The old rule "Freund kurz, Feind lang" (friend short, enemy long). I avoid suits the declarer can ruff. I lead my lowest card, or the highest below the Ten if the suit has been played before.                   |
| Ruff                                      | The declarer ruffs with the trump Ten or Ace if that wins. Otherwise, the weakest trump that wins, keeping Aces and Tens.                                                                                         |
| Cheapest card                             | Never an Ace or Ten while there is another card. Then side cards before trumps, and fewest points first.                                                                                                          |
| Lead a card that is sure to be beaten now | Null declarer: the highest card with at most one lower and at least three higher cards still out. If there is none, the card with the fewest lower cards out.                                                     |
| Most dangerous suit                       | The suit with the largest Null gap.                                                                                                                                                                               |
| Return my partner's suit                  | With a 7, 8 or 9, if the declarer may still have the suit.                                                                                                                                                        |

**Sampled deals:** a defender in a suit game deals the unseen cards 100 times at random, always in line with what the play has shown, for example who is out of a suit. The random numbers depend only on what the player has seen.

## Code

| Path                                                       | Contents                                               |
| ---------------------------------------------------------- | ------------------------------------------------------ |
| `crates/skat-core/src/rule_bot.rs`, `rule_bot/null.rs` | the card-play rules                                    |
| `crates/skat-core/src/bidding.rs`                        | the bidding rules                                      |
| `crates/skat-core/src/sampler.rs`                        | the sampled deals                                      |
| `crates/skat-core/src/` (the rest)                       | the rules of Skat: cards, tricks, legal moves, scoring |
| `crates/faustregel/`                                     | the leaderboard protocol                               |

Labels and comments on the rules in the code are partly German: they come from a desktop program that shows each decision.
