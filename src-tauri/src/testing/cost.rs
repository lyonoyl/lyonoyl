//! How a cost grows with what it reads, the measure the tests that bound a cost by a text's length
//! share.
//!
//! A time in seconds is a claim about one machine: the same work takes three times as long on a
//! slower processor, or on a fast one busy with the rest of the suite. How much longer a text sixteen
//! times as long takes is a claim about the work, and it holds on both.

use std::hint::black_box;
use std::time::{Duration, Instant};

/// How many times longer the second text timed is than the first.
pub(crate) const LONGER: usize = 16;

/// The most a text `LONGER` times as long may cost, as a multiple of what the shorter one costs, for
/// the cost to follow the length. Read a bounded number of times a character, the longer text costs
/// about sixteen times as much; read again for every character before it, two hundred and
/// fifty-six. Sixty-four lies between the two with room on either side, for a longer text that no
/// longer fits a cache the shorter one did.
pub(crate) const AS_THE_LENGTH: f64 = 64.0;

/// How many times the two texts are timed: at least so many, and at most so many while the longer
/// one still looks as if it cost more than its length.
const LEAST_ROUNDS: usize = 3;
const MOST_ROUNDS: usize = 24;

/// How a test makes a text about `units` long, for `growth` to time.
pub(crate) type Maker = fn(usize) -> String;

/// How many times as long `read` takes over `make(units * LONGER)` as over `make(units)`.
///
/// The shorter text is read `LONGER` times for every time the longer one is, so that where the cost
/// follows the length the two take as long as each other. A machine busy with something else gives a
/// test a turn and then makes it wait: timed once, the shorter text fits inside its turn and the
/// longer one pays for the waits as well, and work that follows the length looks as if it did not.
///
/// The two are timed in turn, a few times each, and each counts at its fastest: a first read pays
/// for warming up, and a moment the machine spent elsewhere only ever makes a read slower. With the
/// machine full, such a moment can fall on every one of a few, so a cost that looks too great is
/// timed again before it is believed: one that is grows as much at its fastest.
pub(crate) fn growth<T>(make: impl Fn(usize) -> T, read: impl Fn(&T), units: usize) -> f64 {
    let short = make(units);
    let long = make(units * LONGER);
    let (mut short_took, mut long_took) = (Duration::MAX, Duration::MAX);
    let mut grew = f64::INFINITY;
    for round in 1..=MOST_ROUNDS {
        short_took = short_took.min(timed(&read, &short, LONGER));
        long_took = long_took.min(timed(&read, &long, 1));
        grew = long_took.as_secs_f64() * LONGER as f64
            / short_took.as_secs_f64().max(f64::MIN_POSITIVE);
        if round >= LEAST_ROUNDS && grew < AS_THE_LENGTH {
            break;
        }
    }
    grew
}

/// How long reading a text this many times over takes.
fn timed<T>(read: &impl Fn(&T), text: &T, times: usize) -> Duration {
    let began = Instant::now();
    for _ in 0..times {
        read(black_box(text));
    }
    began.elapsed()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn work_that_follows_the_length_grows_as_the_length() {
        let grew = growth(
            |units| vec![1_u64; units],
            |numbers| {
                black_box(numbers.iter().sum::<u64>());
            },
            1 << 14,
        );

        assert!(grew < AS_THE_LENGTH, "{grew}");
    }

    #[test]
    fn work_that_reads_everything_again_for_each_one_grows_past_the_length() {
        // Every number compared with every other: what the bound is there to refuse.
        let grew = growth(
            |units| (0..units as u64).collect::<Vec<_>>(),
            |numbers| {
                let mut same = 0_u64;
                for one in numbers {
                    for other in numbers {
                        same += u64::from(one == other);
                    }
                }
                black_box(same);
            },
            1 << 9,
        );

        assert!(grew > AS_THE_LENGTH, "{grew}");
    }
}
