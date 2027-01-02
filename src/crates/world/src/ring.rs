//! When a timer is asked again. What it is due by, `next(after)`, is the first time later than `after`, so it is the same
//! from every moment on the way there. Only a proof could say so of all of them; these few find what counts from the
//! moment it is asked, and what leaves out a time on the way.

use crate::rng::Rng;

/// What is said of one that gives two times.
pub const ONE_TIME: &str = "a timer is due next at one time, whenever before it is asked: leave out no time on the way, \
                            and count from the beginning of time and not from `after`, as `every` does, \
                            `(after.div(d, floor) + 1) * d`";

/// In so many equal parts of the way it is asked once.
const PARTS: i128 = 8;

/// The moments between `from`, where it was due next at `at`, and then: the last, and one in each part of the way. The two
/// times say where in the part, so every side asks at the same, and other rings ask elsewhere. `is_own`: the program itself
/// has written it. A library has checks of its own, and what it answers with may cost thousands of steps, as `cron` does:
/// it is asked at the last moment alone.
pub fn again(from: i128, at: i128, is_own: bool) -> impl Iterator<Item = i128> {
    let way = at.saturating_sub(from);
    let mut rng = Rng::new((from ^ at.rotate_left(64)) as u64 ^ (at as u64).rotate_left(32));
    let parts = (0..if is_own { PARTS } else { 0 }).filter_map(move |k| {
        let place = |k: i128| way / PARTS * k + way % PARTS * k / PARTS;
        let (first, end) = (from + place(k), from + place(k + 1));
        (first < end).then(|| rng.between(first, end - 1))
    });
    (way > 0).then(|| at - 1).into_iter().chain(parts)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_is_asked_at_the_end_and_in_every_part_of_the_way() {
        let hours: Vec<i128> = again(80, 160, true).collect();
        assert_eq!((hours.len(), hours[0]), (9, 159));
        assert!(hours[1..].iter().zip(0..).all(|(t, k)| (80 + 10 * k..90 + 10 * k).contains(t)), "{hours:?}");
        assert_eq!(hours, again(80, 160, true).collect::<Vec<_>>(), "every side asks at the same");
        assert_ne!(
            hours[1..],
            again(160, 240, true).map(|t| t - 80).collect::<Vec<_>>()[1..],
            "and the next ring elsewhere"
        );
        for (from, at) in [(0, 1), (0, 3), (-5, 2), (7, 7), (9, 7), (0, i128::MAX), (i128::MIN, 0)] {
            assert!(again(from, at, true).all(|t| from <= t && t < at), "{from}..{at}");
        }
        assert_eq!(again(0, 1, true).collect::<Vec<_>>(), [0, 0]);
        assert_eq!(again(9, 7, true).count(), 0);
        assert_eq!(again(i128::MIN, i128::MIN, true).count(), 0, "nothing is before the first of all times");
        assert_eq!(again(80, 160, false).collect::<Vec<_>>(), [159]);
    }
}
