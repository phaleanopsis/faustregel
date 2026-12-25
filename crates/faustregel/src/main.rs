//! Speaks the leaderboard protocol on stdin/stdout (one JSON object per line); logs go to stderr.

use faustregel::{Bot, Reply};
use std::io::{BufRead, Write};

fn main() {
    let mut bot = Bot::new("faustregel");
    let mut out = std::io::stdout().lock();
    for line in std::io::stdin().lock().lines() {
        let Ok(line) = line else { break };
        match bot.handle(&line) {
            Reply::Answer(answer) => {
                let _ = writeln!(out, "{answer}");
                let _ = out.flush();
            }
            Reply::Silent => {}
            Reply::Bye => break,
        }
    }
}
