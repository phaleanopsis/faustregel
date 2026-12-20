# faustregel

Rule-based card play (our rule bot V4): a hand-written decision tree, win chances from 100 sampled card distributions, refined with patterns learned from human play.

A submission to the Skat engine leaderboard: card play (`play`) in plain suit games, protocol version 1 (JSON lines on stdin/stdout). Pure Rust, no dependencies.

```sh
cargo build --release
target/release/league-bot --bot v4 --name faustregel
```
