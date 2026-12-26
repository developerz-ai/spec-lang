//! [`Edges`] as text and as JSON.

use super::{Call, Choice, Edges};
use crate::Loaded;
use crate::reply::{Diagnostics, Reply};
use spec_lang_types::Checked;
use spec_lang_wire::{Json, Object};

impl Call {
    fn text(&self) -> String {
        let world: Vec<String> = self.world.iter().map(|(name, v)| format!("{name} = {v}")).collect();
        let world = if world.is_empty() { String::new() } else { format!("  where {}", world.join(", ")) };
        let now = self.now.as_ref().map(|now| format!("  at {now}")).unwrap_or_default();
        format!("{} -> {}{now}{world}", self.asks, self.gives)
    }

    fn json(&self) -> Object {
        let world: Object = self.world.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect();
        Object::new()
            .set("asks", &self.asks)
            .set("gives", &self.gives)
            .set_opt("now", self.now.as_ref())
            .set("world", world)
    }
}

impl Choice {
    fn text(&self) -> String {
        let mut out = format!("  {} `{}`  {}\n", self.kind.as_str(), self.asks, self.at);
        let [holds, fails] =
            if self.is_edge { ["last that holds", "first that does not"] } else { ["holds", "does not"] };
        for (what, call) in [(holds, &self.holds), (fails, &self.fails)] {
            let call = call.as_ref().map_or_else(|| "no call found".to_string(), Call::text);
            out += &format!("    {what:<20} {call}\n");
        }
        out
    }

    fn json(&self) -> Object {
        Object::new()
            .set("kind", self.kind.as_str())
            .set("asks", &self.asks)
            .set("at", &self.at)
            .set_opt("holds", self.holds.as_ref().map(Call::json))
            .set_opt("fails", self.fails.as_ref().map(Call::json))
            .set("edge", self.is_edge)
    }
}

fn calls(n: usize) -> String {
    if n == 1 { "1 call".to_string() } else { format!("{n} calls") }
}

impl Edges {
    pub fn text(&self) -> String {
        let mut out = format!("{}  {}  {}\n", self.decl, self.kind, self.at);
        if self.choices.is_empty() {
            return out + "  it chooses nothing: every call goes one way\n";
        }
        out.extend(self.choices.iter().map(Choice::text));
        out += &format!("  begun from {}, seed {}\n", calls(self.runs as usize), self.seed);
        if !self.out_of_reach.is_empty() {
            let states = self.out_of_reach.join(", ");
            out +=
                &format!("  not in the table: calls that need {states}, which only a test of that module can give\n");
        }
        if let Some(of) = &self.part_of {
            out += &format!("  no table: it is what `{of}` stands for, and its text is the kind's\n");
        }
        if self.drawn {
            out += "  no table: it draws numbers or ids, and a test draws others\n";
        }
        if self.hidden > 0 {
            out += &format!("  not in the table: {} with a value that this module cannot write\n", calls(self.hidden));
        }
        let name = self.decl.rsplit('.').next().unwrap_or(&self.decl);
        for text in &self.table {
            // No declaration stands behind them, and what follows has a `@cases` of its own.
            if !text.contains("\ntest ") {
                out += &format!("\n// rows of `fn {name}`: add them to its `@cases(..)`, or put this before it");
            }
            out += &format!("\n{text}");
        }
        out
    }

    pub fn reply(&self, loaded: &Loaded<Checked>) -> Reply {
        let result = Object::new()
            .set("decl", &self.decl)
            .set("kind", self.kind)
            .set("at", &self.at)
            .set("choices", self.choices.iter().map(Choice::json).collect::<Json>())
            .set("table", &self.table)
            .set_opt("partOf", self.part_of.as_ref())
            .set("drawn", self.drawn)
            .set("outOfReach", &self.out_of_reach)
            .set("hidden", self.hidden)
            .set("runs", self.runs)
            .set("seed", self.seed);
        Reply::about(loaded, "edges", true, result, Diagnostics::default())
    }
}
