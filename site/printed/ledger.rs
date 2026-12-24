//! Module `ledger`, printed by spec-lang. Each item names its declaration and where it is written; rebuild with `spec-lang build`, do not edit.

use crate::rt::{self, Int, R, Show};
use crate::machine::Machine;

/// Sum `ledger.Person`, `ledger.slg:3`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Person {
    Ana,
    Bob,
    Cleo,
}

impl Show for Person {
    fn show(&self) -> String {
        match self {
            Person::Ana => "Ana".to_string(),
            Person::Bob => "Bob".to_string(),
            Person::Cleo => "Cleo".to_string(),
        }
    }
}

/// Type `ledger.Cents`, `ledger.slg:4`.
/// Checked against `Int where self >= 0` wherever a value of it is given.
pub type Cents = Int;

/// The claim `self >= 0`.
pub fn cents_holds(self_: Int) -> R<bool> {
    Ok(self_ >= 0)
}

/// an account starts with what its owner brings
///
/// Rule `ledger.open`, `ledger.slg:8`.
///
/// One atomic step: nothing can end it after its first write.
pub fn open(m: &mut Machine, who: &Person, amount: Int) -> R<()> {
    rt::claim(crate::conform::cents(&amount)?, "argument `amount` of ledger.open")?;
    if m.world.balance.contains_key(who) {
        return Err(rt::fail("AlreadyOpen", vec![]));
    }
    let tmp1 = who.to_owned();
    m.set_balance_at(tmp1, amount);
    Ok(())
}

/// money moves between two accounts, or not at all
///
/// Rule `ledger.transfer`, `ledger.slg:15`.
///
/// One atomic step: on a refusal or any halt the world goes back to what it was before the call.
pub fn transfer(m: &mut Machine, from: &Person, to: &Person, amount: Int) -> R<()> {
    rt::undo::atomic(
        m,
        |m| {
            rt::claim(
                crate::conform::cents(&amount)?,
                "argument `amount` of ledger.transfer",
            )?;
            if !(m.world.balance.contains_key(from) && m.world.balance.contains_key(to))
            {
                return Err(rt::fail("NoAccount", vec![]));
            }
            if *from == *to {
                return Err(rt::fail("SameAccount", vec![]));
            }
            rt::guard(
                rt::catch(|| Ok(*rt::list::map_at(&m.world.balance, from)? >= amount)),
                "Insufficient",
            )?;
            let sender: Int = *rt::list::map_at(&m.world.balance, from)?;
            let receiver: Int = *rt::list::map_at(&m.world.balance, to)?;
            let tmp1 = rt::int::sub(sender, amount)?;
            let tmp2 = from.to_owned();
            rt::claim(crate::conform::cents(&tmp1)?, "a write to ledger.balance")?;
            m.set_balance_at(tmp2, tmp1);
            let tmp3 = rt::int::add(receiver, amount)?;
            let tmp4 = to.to_owned();
            rt::claim(crate::conform::cents(&tmp3)?, "a write to ledger.balance")?;
            m.set_balance_at(tmp4, tmp3);
            Ok(())
        },
    )
}

/// Test `ledger.ana_pays_bob`, `ledger.slg:31`.
pub fn ana_pays_bob(m: &mut Machine) -> R<()> {
    open(m, &Person::Ana, 100)?;
    open(m, &Person::Bob, 0)?;
    transfer(m, &Person::Ana, &Person::Bob, 30)?;
    let tmp1 = rt::settle(Ok(m.world.balance.clone()))?;
    rt::expect_value(tmp1, rt::map_of(vec![(Person::Ana, 70), (Person::Bob, 30)]))?;
    Ok(())
}

/// Test `ledger.nobody_overdraws`, `ledger.slg:38`.
pub fn nobody_overdraws(m: &mut Machine) -> R<()> {
    open(m, &Person::Ana, 100)?;
    open(m, &Person::Bob, 0)?;
    let tmp1 = rt::settle(transfer(m, &Person::Ana, &Person::Bob, 101))?;
    rt::expect_fail(tmp1, "Insufficient", vec![])?;
    transfer(m, &Person::Ana, &Person::Bob, 100)?;
    let tmp2 = rt::settle(
        rt::catch(|| Ok(*rt::list::map_at(&m.world.balance, &Person::Ana)?)),
    )?;
    rt::expect_value(tmp2, 0)?;
    Ok(())
}

/// Test `ledger.only_accounts_take_part`, `ledger.slg:46`.
pub fn only_accounts_take_part(m: &mut Machine) -> R<()> {
    open(m, &Person::Ana, 100)?;
    let tmp1 = rt::settle(open(m, &Person::Ana, 5))?;
    rt::expect_fail(tmp1, "AlreadyOpen", vec![])?;
    let tmp2 = rt::settle(transfer(m, &Person::Ana, &Person::Cleo, 1))?;
    rt::expect_fail(tmp2, "NoAccount", vec![])?;
    Ok(())
}

/// a transfer neither makes money nor loses it
///
/// Law `ledger.money_is_conserved`, `ledger.slg:27`.
pub fn money_is_conserved(_m: &mut Machine, t: crate::machine::Trace) -> R<bool> {
    rt::list::all(
        &t.steps,
        |it: &crate::machine::Step| -> R<bool> {
            Ok(
                rt::list::sum(&it.after.balance.values().cloned().collect::<Vec<_>>())?
                    == rt::list::sum(
                        &it.before.balance.values().cloned().collect::<Vec<_>>(),
                    )?,
            )
        },
    )
}
