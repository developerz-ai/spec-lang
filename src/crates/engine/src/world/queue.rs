//! What waits to be delivered, in the order it was asked for.

use super::Item;
use spec_lang_world::table::Table;

/// Its first of each lane is at hand, however many wait.
#[derive(Clone, Debug, Default)]
pub struct Queue {
    /// By their number among all that were ever asked for.
    items: Table<u64, Item>,
    /// The numbers of those that are the first of their lane.
    first: Table<u64, ()>,
    /// How many were ever asked for.
    asked: u64,
}

impl Queue {
    pub fn len(&self) -> usize {
        self.items.len()
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    /// In how many lanes something waits.
    pub fn lanes(&self) -> usize {
        self.first.len()
    }

    /// The commit that asked for the last one.
    pub fn last_commit(&self) -> Option<u64> {
        self.items.last().map(|(_, item)| item.commit)
    }

    pub fn push(&mut self, item: Item) {
        if !self.has_lane(&item) {
            self.first.insert(self.asked, ());
        }
        self.items.insert(self.asked, item);
        self.asked += 1;
    }

    /// Whether something waits in the lane of `item`. Those of one commit stand together, for commits are numbered in their
    /// order.
    fn has_lane(&self, item: &Item) -> bool {
        self.items.values().rev().take_while(|i| i.commit == item.commit).any(|i| i.to == item.to)
    }

    /// The first of the `n`-th lane.
    pub fn first_of(&self, n: usize) -> Option<&Item> {
        self.items.get(self.first.nth(n)?.0)
    }

    /// The same, and it waits no more: the next of its lane is its first.
    pub fn take(&mut self, n: usize) -> Option<Item> {
        let number = *self.first.nth(n)?.0;
        self.first.remove(&number);
        let item = self.items.remove(&number)?;
        let mut of_commit = self.items.beginning(|k| *k < number).take_while(|(_, i)| i.commit == item.commit);
        if let Some(next) = of_commit.find(|(_, i)| i.to == item.to).map(|(next, _)| *next) {
            self.first.insert(next, ());
        }
        Some(item)
    }

    /// Nothing waits any more.
    pub fn clear(&mut self) {
        *self = Queue { asked: self.asked, ..Queue::default() };
    }
}
