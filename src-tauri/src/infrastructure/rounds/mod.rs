//! Mail read on its own, and what a person did told to the server on its own.
//!
//! `schedule` reads every account on a timer and `pushes` tells the servers what was just done. The
//! rest answers what the two of them ask or say: whose turn has passed (`awake`), which accounts wait
//! before signing in again (`refused_sign_ins`), how far a round has got (`progress`), what the window
//! hears first (`inbox_first`), when to ring about it (`bell`), and work a burst of asking runs once
//! more (`one_behind`).

pub mod awake;
pub mod bell;
pub mod inbox_first;
pub mod one_behind;
pub mod progress;
pub mod pushes;
pub mod refused_sign_ins;
pub mod schedule;
