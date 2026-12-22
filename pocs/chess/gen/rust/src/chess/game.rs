//! Module `chess.game`, printed by spec-lang. Each item names its declaration and where it is written; rebuild with `spec-lang build`, do not edit.

use crate::rt::{self, Opt, R, Show};
use crate::machine::Machine;

/// a move and the position it was played in, so taking it back is putting that position on the board again
///
/// Record `chess.game.Ply`, `chess/game.slg:12`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Ply {
    pub before: crate::chess::position::Position,
    pub r#move: crate::chess::moves::Move,
}

impl Show for Ply {
    fn show(&self) -> String {
        rt::show::record(
            "Ply",
            &[("before", self.before.show()), ("move", self.r#move.show())],
        )
    }
}

impl Ply {
    /// Builds one, checking every field in order; a field left out (`None`) takes its default.
    pub fn new(
        before: crate::chess::position::Position,
        r#move: crate::chess::moves::Move,
    ) -> R<Self> {
        rt::claim(crate::conform::lawful(&before)?, "field `before`")?;
        Ok(Ply { before, r#move })
    }
}

/// Constant `chess.game.opening`, `chess/game.slg:15`.
pub fn opening() -> R<&'static crate::chess::position::Position> {
    static KEPT: std::sync::OnceLock<crate::chess::position::Position> = std::sync::OnceLock::new();
    rt::memo::once(
        &KEPT,
        || { crate::chess::fen::read(crate::chess::fen::OPENING_TEXT) },
    )
}

/// every position of the game, the one on the board last
///
/// Fn `chess.game.line`, `chess/game.slg:21`.
pub fn line(m: &mut Machine) -> R<Vec<crate::chess::position::Position>> {
    let tmp1 = rt::list::map(
        &m.world.past,
        |it: &Ply| -> R<crate::chess::position::Position> { Ok(it.before.clone()) },
    )?;
    Ok(rt::list::concat(&tmp1, std::slice::from_ref(&m.world.current)))
}

/// Fn `chess.game.verdict`, `chess/game.slg:24`.
pub fn verdict(m: &mut Machine) -> R<crate::chess::ending::Verdict> {
    let tmp1 = m.world.claimed.clone();
    Ok(
        match &tmp1 {
            Opt::Some(claim) => {
                crate::chess::ending::Verdict::Draw {
                    by: claim.to_owned(),
                }
            }
            Opt::None => crate::chess::ending::judge(&line(m)?)?,
        },
    )
}

/// what the side to move may play; nothing once the game is over
///
/// Fn `chess.game.choices`, `chess/game.slg:29`.
pub fn choices(m: &mut Machine) -> R<Vec<crate::chess::moves::Move>> {
    Ok(
        if verdict(m)? == crate::chess::ending::Verdict::Open {
            crate::chess::moves::legal(&m.world.current)?
        } else {
            Vec::<crate::chess::moves::Move>::new()
        },
    )
}

/// a game may start anywhere the rules make sense
///
/// Rule `chess.game.set_up`, `chess/game.slg:32`.
///
/// One atomic step: on a refusal or any halt the world goes back to what it was before the call.
pub fn set_up(m: &mut Machine, p: &crate::chess::position::Position) -> R<()> {
    rt::undo::atomic(
        m,
        |m| {
            rt::claim(crate::conform::lawful(p)?, "argument `p` of chess.game.set_up")?;
            let tmp1 = p.to_owned();
            rt::claim(crate::conform::lawful(&tmp1)?, "a write to chess.game.current")?;
            m.set_current(tmp1);
            m.set_past(Vec::<Ply>::new());
            rt::claim(
                crate::conform::option_claim(&Opt::None)?,
                "a write to chess.game.claimed",
            )?;
            m.set_claimed(Opt::None);
            Ok(())
        },
    )
}

/// one move by the side to move; the other side is next
///
/// Rule `chess.game.play`, `chess/game.slg:40`.
///
/// One atomic step: on a refusal or any halt the world goes back to what it was before the call.
pub fn play(m: &mut Machine, r#move: &crate::chess::moves::Move) -> R<()> {
    rt::undo::atomic(
        m,
        |m| {
            rt::guard(
                rt::catch(|| Ok(verdict(m)? == crate::chess::ending::Verdict::Open)),
                "GameOver",
            )?;
            rt::guard(
                crate::chess::moves::allowed(&m.world.current, r#move),
                "Illegal",
            )?;
            let tmp1 = Ply::new(m.world.current.clone(), r#move.to_owned())?;
            m.push_past(tmp1);
            let tmp2 = crate::chess::moves::after(&m.world.current, r#move)?;
            rt::claim(crate::conform::lawful(&tmp2)?, "a write to chess.game.current")?;
            m.set_current(tmp2);
            Ok(())
        },
    )
}

/// the last move never happened; what it ended is open again, a claimed draw too
///
/// Rule `chess.game.take_back`, `chess/game.slg:48`.
///
/// One atomic step: on a refusal or any halt the world goes back to what it was before the call.
pub fn take_back(m: &mut Machine) -> R<()> {
    rt::undo::atomic(
        m,
        |m| {
            if !(rt::int::count(m.world.past.len()) > 0) {
                return Err(rt::fail("NothingToTakeBack", Vec::new()));
            }
            let tmp1 = rt::list::last(&m.world.past)?.before.clone();
            rt::claim(crate::conform::lawful(&tmp1)?, "a write to chess.game.current")?;
            m.set_current(tmp1);
            let tmp2 = rt::int::count(m.world.past.len()) - 1;
            let tmp3 = m.world.past.clone();
            let tmp4 = rt::list::remove(&tmp3, tmp2)?;
            m.set_past(tmp4);
            rt::claim(
                crate::conform::option_claim(&Opt::None)?,
                "a write to chess.game.claimed",
            )?;
            m.set_claimed(Opt::None);
            Ok(())
        },
    )
}

/// 9.2.1 and 9.3: a third repetition or fifty quiet moves end nothing by themselves, the player to move must say so: of the position on the board, or of the one a move would lead to, which then is not played
///
/// Rule `chess.game.claim_draw`, `chess/game.slg:57`.
///
/// One atomic step: on a refusal or any halt the world goes back to what it was before the call.
pub fn claim_draw(
    m: &mut Machine,
    before: Option<Opt<crate::chess::moves::Move>>,
) -> R<crate::chess::ending::Reason> {
    rt::undo::atomic(
        m,
        |m| {
            let before = before.unwrap_or_default();
            rt::guard(
                rt::catch(|| Ok(verdict(m)? == crate::chess::ending::Verdict::Open)),
                "GameOver",
            )?;
            let result: crate::chess::ending::Reason = {
                let mut seen: Vec<crate::chess::position::Position> = line(m)?;
                if before != Opt::None {
                    let r#move: crate::chess::moves::Move = match before.clone() {
                        Opt::Some(x) => x,
                        Opt::None => return Err(rt::fail("Illegal", vec![])),
                    };
                    if !crate::chess::moves::allowed(&m.world.current, &r#move)? {
                        return Err(rt::fail("Illegal", vec![]));
                    }
                    let tmp1 = crate::chess::moves::after(&m.world.current, &r#move)?;
                    seen.push(tmp1);
                }
                let claim: crate::chess::ending::Reason = match rt::handled(
                    crate::chess::ending::claimable(&seen),
                )? {
                    Some(Opt::Some(x)) => x,
                    _ => return Err(rt::fail("NothingToClaim", vec![])),
                };
                let tmp2 = Opt::Some(claim.clone());
                rt::claim(
                    crate::conform::option_claim(&tmp2)?,
                    "a write to chess.game.claimed",
                )?;
                m.set_claimed(tmp2);
                claim.clone()
            };
            rt::claim(
                crate::conform::claim(&result)?,
                "the result of chess.game.claim_draw",
            )?;
            Ok(result)
        },
    )
}
