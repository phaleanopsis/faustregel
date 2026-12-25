# faustregel

A Skat bot that bids and plays by a small set of hand-written rules. "Faustregel" is German for rule of thumb.
Every decision is a walk through a tree of yes/no questions, shown in full below. There is no neural network and
no game-tree search; the same situation always gives the same card. A few of the rules were found by studying how a
network trained on human games plays.

It is a submission to the [Skat engine leaderboard](https://chrisflav.github.io/skat/) (protocol version 1) for
bidding and card play in suit games, Grand and Null. It always picks up the Skat, so it never plays Hand itself, but
it can play against Hand games. It does not support Ouvert or announced Schneider and Schwarz.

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
  classDef part fill:#fef3c7,stroke:#b45309,color:#111827
```

- **Highest bid:** base value × (matadors + 1) for a suit game or Grand, 23 for Null.
- **Side Ace:** an Ace outside the trump suit. Jacks count twice in the suit-game sum, once as trumps and once as Jacks.
- **Null gap:** how far a suit is from being safe. Compare my cards with the cards I can't see, lowest with lowest,
  second lowest with second lowest, and so on. The gap is the largest number of extra unseen cards below one of
  mine; 0 means nobody can force me to win a trick in that suit.
- **After picking up the Skat** it counts again with the ten cards it would keep and may switch to another game that
  reaches the bid. Grand then needs 6. If a suit game is good enough too, it only plays Null when the gaps add up to 0.

## Card play

The tree is split into six charts. Start with the first one; a yellow box names the chart to go on with.

### Start

```mermaid
flowchart TD
  single_legal{{"Only one legal card?"}}:::question
  play_only["Play it"]:::action
  null_game{{"Null game?"}}:::question
  leading{{"Am I leading?"}}:::question
  is_declarer{{"Am I the declarer?"}}:::question
  single_legal -->|yes| play_only
  single_legal -->|no| null_game
  null_game -->|yes| n_leads
  null_game -->|no| leading
  leading -->|yes| is_declarer
  leading -->|no| partner_secure
  is_declarer -->|yes| d_trumps_out
  is_declarer -->|no| e_cash
  n_leads(["Null"]):::part
  partner_secure(["Following suit, ruffing and discarding"]):::part
  d_trumps_out(["Declarer leads"]):::part
  e_cash(["Defender leads"]):::part
  classDef question fill:#dbeafe,stroke:#2563eb,color:#111827
  classDef action fill:#dcfce7,stroke:#15803d,color:#111827
  classDef part fill:#fef3c7,stroke:#b45309,color:#111827
```

### Declarer leads

```mermaid
flowchart TD
  d_trumps_out{{"Do I have trumps, and may the opponents still have some?"}}:::question
  d_top_trump{{"Is one of my trumps unbeatable?"}}:::question
  d_lead_top_trump["Lead my highest trump"]:::action
  d_majority{{"At least as many trumps as they can have?"}}:::question
  d_pull_trumps["Lead my highest Jack, else my cheapest trump"]:::action
  d_secure_side{{"A side card to cash?"}}:::question
  d_cash_side["Cash the one with the most points"]:::action
  d_has_side{{"Any side cards left?"}}:::question
  d_cheap_side["Lead my cheapest side card"]:::action
  d_high_trump["Lead my highest trump"]:::action
  d_trumps_out -->|yes| d_top_trump
  d_trumps_out -->|no| d_secure_side
  d_top_trump -->|yes| d_lead_top_trump
  d_top_trump -->|no| d_majority
  d_majority -->|yes| d_pull_trumps
  d_majority -->|no| d_secure_side
  d_secure_side -->|yes| d_cash_side
  d_secure_side -->|no| d_has_side
  d_has_side -->|yes| d_cheap_side
  d_has_side -->|no| d_high_trump
  classDef question fill:#dbeafe,stroke:#2563eb,color:#111827
  classDef action fill:#dcfce7,stroke:#15803d,color:#111827
  classDef part fill:#fef3c7,stroke:#b45309,color:#111827
```

### Defender leads

```mermaid
flowchart TD
  e_cash{{"A side card to cash?"}}:::question
  e_cash_play["Cash the one with the most points"]:::action
  e_partner_void{{"Can my partner ruff a suit the declarer may still have?"}}:::question
  e_partner_ruff["Lead my lowest card of it"]:::action
  e_has_side{{"Any side cards left?"}}:::question
  e_partner_middle{{"Does my partner play right after me?"}}:::question
  e_short["Lead my shortest side suit"]:::action
  e_long["Lead my longest side suit"]:::action
  e_cheap_trump["Lead my cheapest trump"]:::action
  e_cash -->|yes| e_cash_play
  e_cash -->|no| e_partner_void
  e_partner_void -->|yes| e_partner_ruff
  e_partner_void -->|no| e_has_side
  e_has_side -->|yes| e_partner_middle
  e_has_side -->|no| e_cheap_trump
  e_partner_middle -->|yes| e_short
  e_partner_middle -->|no| e_long
  classDef question fill:#dbeafe,stroke:#2563eb,color:#111827
  classDef action fill:#dcfce7,stroke:#15803d,color:#111827
  classDef part fill:#fef3c7,stroke:#b45309,color:#111827
```

### Following suit, ruffing and discarding

```mermaid
flowchart TD
  partner_secure{{"Is my partner winning, and likely to stay ahead?"}}:::question
  smear["Give my card with the most points"]:::action
  can_win{{"Do I have a likely winner?"}}:::question
  following{{"Am I following suit?"}}:::question
  take_most["Win with the most points"]:::action
  trick_points{{"Any points in the trick?"}}:::question
  ruff["Ruff"]:::action
  cheapest["Throw my cheapest card"]:::action
  partner_secure -->|yes| smear
  partner_secure -->|no| can_win
  can_win -->|yes| following
  can_win -->|no| cheapest
  following -->|yes| take_most
  following -->|no| trick_points
  trick_points -->|yes| ruff
  trick_points -->|no| cheapest
  classDef question fill:#dbeafe,stroke:#2563eb,color:#111827
  classDef action fill:#dcfce7,stroke:#15803d,color:#111827
  classDef part fill:#fef3c7,stroke:#b45309,color:#111827
```

### Null

```mermaid
flowchart TD
  n_leads{{"Am I leading?"}}:::question
  n_lead_declarer{{"Am I the declarer?"}}:::question
  n_d_lead["Lead a card that is sure to be beaten now"]:::action
  n_e_partner_suit{{"Can I return my partner's suit with a low card?"}}:::question
  n_e_return["Lead my lowest card of it"]:::action
  n_e_lead["Lead the lowest card of my shortest suit"]:::action
  n_leads -->|yes| n_lead_declarer
  n_leads -->|no| n_follows
  n_lead_declarer -->|yes| n_d_lead
  n_lead_declarer -->|no| n_e_partner_suit
  n_e_partner_suit -->|yes| n_e_return
  n_e_partner_suit -->|no| n_e_lead
  n_follows(["Null, not leading"]):::part
  classDef question fill:#dbeafe,stroke:#2563eb,color:#111827
  classDef action fill:#dcfce7,stroke:#15803d,color:#111827
  classDef part fill:#fef3c7,stroke:#b45309,color:#111827
```

### Null, not leading

```mermaid
flowchart TD
  n_follows{{"Am I following suit?"}}:::question
  n_e_escaped{{"Is the declarer already safe in this trick?"}}:::question
  n_e_unload["Play my highest card"]:::action
  n_e_partner_high{{"Is my partner winning with a 9 or higher, and can I go over it?"}}:::question
  n_e_over["Go just over it"]:::action
  n_under{{"Can I stay under the winning card?"}}:::question
  n_duck["Play my highest card below it"]:::action
  n_low["Play my lowest card"]:::action
  n_throw_declarer{{"Am I the declarer?"}}:::question
  n_d_throw["Throw the highest card of my most dangerous suit"]:::action
  n_e_throw["Throw the highest card of my shortest suit"]:::action
  n_follows -->|yes| n_e_escaped
  n_follows -->|no| n_throw_declarer
  n_e_escaped -->|yes| n_e_unload
  n_e_escaped -->|no| n_e_partner_high
  n_e_partner_high -->|yes| n_e_over
  n_e_partner_high -->|no| n_under
  n_under -->|yes| n_duck
  n_under -->|no| n_low
  n_throw_declarer -->|yes| n_d_throw
  n_throw_declarer -->|no| n_e_throw
  classDef question fill:#dbeafe,stroke:#2563eb,color:#111827
  classDef action fill:#dcfce7,stroke:#15803d,color:#111827
  classDef part fill:#fef3c7,stroke:#b45309,color:#111827
```

### What the short labels leave out


| Label | Exact rule |
| --- | --- |
| A side card to cash? (declarer) | Suit game: any side card. Grand: the highest card left of its suit, from the longest suit. |
| A side card to cash? (defender) | Suit game: a card that holds in at least 60% of the sampled deals, or the highest of a suit nobody has played yet, unless the declarer is known to be void. Grand: the highest card left of its suit. |
| At least as many trumps as they can have? | In Grand I also need at least two Jacks. |
| Likely to stay ahead, likely winner | Declarer: any card that beats the trick so far. Defender: a card that no opponent still to play beats in at least 60% of the sampled deals. Defenders use a Jack only if the trick already has 10 points or more. |
| Lead my shortest or longest side suit | The old rule "Freund kurz, Feind lang" (friend short, enemy long). I avoid suits the declarer can ruff. I lead my lowest card, or the highest below the Ten if the suit has been played before. |
| Ruff | The declarer ruffs with the trump Ten or Ace if that wins. Otherwise, the weakest trump that wins, keeping Aces and Tens. |
| Cheapest card | Never an Ace or Ten while there is another card. Then side cards before trumps, and fewest points first. |
| Lead a card that is sure to be beaten now | Null declarer: the highest card with at most one lower and at least three higher cards still out. If there is none, the card with the fewest lower cards out. |
| Most dangerous suit | The suit with the largest Null gap. |
| Return my partner's suit | With a 7, 8 or 9, if the declarer may still have the suit. |

**Sampled deals:** a defender in a suit game deals the unseen cards 100 times at random, always in line with what the play has
shown, for example who is out of a suit. The random numbers depend only on what the player has seen.

## Code

| Path | Contents |
| --- | --- |
| `crates/skat-core/src/rule_bot.rs`, `rule_bot/null.rs` | the card-play rules |
| `crates/skat-core/src/bidding.rs` | the bidding rules |
| `crates/skat-core/src/sampler.rs` | the sampled deals |
| `crates/skat-core/src/` (the rest) | the rules of Skat: cards, tricks, legal moves, scoring |
| `crates/faustregel/` | the leaderboard protocol |

Labels and comments on the rules in the code are partly German: they come from a desktop program that shows each decision.
