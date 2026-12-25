//! Every value a world, a call or a constant holds, by the type it stands at: what a draw takes again.

use crate::rt::{Int, Opt, R};
use crate::machine::Machine;
use crate::rt::draw::Seen;
use crate::machine::{Event, World};
use std::collections::{BTreeMap, BTreeSet};

/// The values of each type of which one may be drawn again.
#[derive(Clone, Debug, Default)]
pub struct Typed {
    /// `Cell`
    pub cell: Vec<crate::sheet::cell::Cell>,
    /// `Text`
    pub text: Vec<String>,
    /// `Content`
    pub content: Vec<crate::sheet::content::Content>,
    /// `Expr`
    pub expr: Vec<crate::sheet::formula::Expr>,
    /// `Near`
    pub near: Vec<crate::sheet::tests::corner::Near>,
    /// `Move`
    pub r#move: Vec<crate::sheet::book::Move>,
    /// `Line`
    pub line: Vec<crate::sheet::cell::Line>,
    /// `Spot`
    pub spot: Vec<crate::sheet::tests::corner::Spot>,
    /// `Typed`
    pub typed: Vec<crate::sheet::tests::corner::Typed>,
    /// `RowNo`
    pub row_no: Vec<Int>,
    /// `ColNo`
    pub col_no: Vec<Int>,
    /// `Typing`
    pub typing: Vec<crate::sheet::tests::circles::Typing>,
    /// `0..<24`
    pub range_0_24_open: Vec<Int>,
    /// `Literal`
    pub literal: Vec<crate::sheet::number::Literal>,
    /// `Unsigned`
    pub unsigned: Vec<crate::sheet::number::Literal>,
    /// `Ref`
    pub r#ref: Vec<crate::sheet::formula::Ref>,
    /// `Area`
    pub area: Vec<crate::sheet::formula::Corners>,
    /// `Op`
    pub op: Vec<crate::sheet::formula::Op>,
    /// `Stranger`
    pub stranger: Vec<String>,
    /// `Name`
    pub name: Vec<String>,
    /// `1..=5`
    pub range_1_5: Vec<Int>,
    /// `1..=4`
    pub range_1_4: Vec<Int>,
    /// `Row`
    pub row: Vec<Vec<String>>,
    /// `Value`
    pub value: Vec<crate::sheet::value::Value>,
    /// `Block`
    pub block: Vec<crate::sheet::cell::Block>,
    /// `1..=3`
    pub range_1_3: Vec<Int>,
    /// `-2..=2`
    pub range_minus2_2: Vec<Int>,
    /// `0..<3`
    pub range_0_3_open: Vec<Int>,
    /// `1..=10000`
    pub range_1_10000: Vec<Int>,
    /// `1..=702`
    pub range_1_702: Vec<Int>,
    /// `-999999999999999999..=999999999999999999`
    pub range_minus999999999999999999_999999999999999999: Vec<Int>,
    /// `0..=18`
    pub range_0_18: Vec<Int>,
    /// `Literal where self.digits >= 0`
    pub literal_where5: Vec<crate::sheet::number::Literal>,
    /// `Corners where in_order(self)`
    pub corners_where2: Vec<crate::sheet::formula::Corners>,
    /// `Text where is_stranger(self)`
    pub text_where1: Vec<String>,
    /// `Text where is_name(self)`
    pub text_where0: Vec<String>,
    /// `List[Text] where self.size >= 1`
    pub list_text_where6: Vec<Vec<String>>,
    /// `Number`
    pub number: Vec<crate::sheet::number::Number>,
    /// `Trouble`
    pub trouble: Vec<crate::sheet::value::Trouble>,
    /// `Corners`
    pub corners: Vec<crate::sheet::formula::Corners>,
    /// `Top`
    pub top: Vec<Int>,
    /// `Under`
    pub under: Vec<Int>,
    /// `Change`
    pub change: Vec<crate::sheet::book::Change>,
    /// `-1000000000000000000..=1000000000000000000`
    pub range_minus1000000000000000000_1000000000000000000: Vec<Int>,
    /// `1..=1000000000000000000`
    pub range_1_1000000000000000000: Vec<Int>,
}

/// Every value a world holds.
pub fn world(world: &World, seen: &mut Seen<Typed>) {
    see_map_cell_content(&world.cells, seen);
    see_map_cell_value(&world.values, seen);
    see_map_block_set_cell(&world.readers, seen);
    see_list_edit(&world.past, seen);
    see_list_edit(&world.future, seen);
}

/// Every value the arguments of a call hold.
pub fn event(event: &Event, seen: &mut Seen<Typed>) {
    match event {
        Event::Settle { changed: x0 } => {
            see_set_cell(x0, seen);
        }
        Event::Go { r#move: x0 } => {
            see_move(x0, seen);
        }
        Event::Put { at: x0, typed: x1 } => {
            see_cell(x0, seen);
            see_text(x1, seen);
        }
        Event::Open { rows: x0 } => {
            see_list_list_text(x0, seen);
        }
        Event::SheetBookInsert { line: x0 } => {
            see_line(x0, seen);
        }
        Event::SheetBookDelete { line: x0 } => {
            see_line(x0, seen);
        }
        Event::Run { input: x0, words: x1 } => {
            see_text(x0, seen);
            see_list_text(x1, seen);
        }
        Event::Play { spot: x0, what: x1 } => {
            see_spot(x0, seen);
            see_typed(x1, seen);
        }
        Event::SheetTestsCornerInsert { near: x0 } => {
            see_near(x0, seen);
        }
        Event::SheetTestsCornerDelete { near: x0 } => {
            see_near(x0, seen);
        }
        _ => {}
    }
}

/// Every value the constants of `sheet.laws.readers_and_history_fit_the_cells` hold.
pub fn law_0(_m: &mut Machine, seen: &mut Seen<Typed>) -> R<()> {
    let c0 = crate::sheet::cell::LAST_ROW;
    see_row_no(&c0, seen);
    let c1 = crate::sheet::cell::LAST_COL;
    see_col_no(&c1, seen);
    let c2 = crate::sheet::cell::ALPHABET.to_string();
    see_text(&c2, seen);
    let c3 = crate::sheet::command::TYPED_WORD.to_string();
    see_text(&c3, seen);
    let c4 = crate::sheet::content::LONGEST;
    see_int(&c4, seen);
    let c6 = crate::sheet::formula::all_ops()?.to_owned();
    see_list_op(&c6, seen);
    let c7 = crate::sheet::formula::PERCENT_STRENGTH;
    see_int(&c7, seen);
    let c8 = crate::sheet::formula::NEGATION_STRENGTH;
    see_int(&c8, seen);
    let c10 = crate::sheet::number::LIMIT;
    see_int(&c10, seen);
    let c11 = crate::sheet::number::zero()?.to_owned();
    see_number(&c11, seen);
    let c12 = crate::sheet::number::one()?.to_owned();
    see_number(&c12, seen);
    let c13 = crate::sheet::number::hundred()?.to_owned();
    see_number(&c13, seen);
    let c14 = crate::sheet::number::DECIMALS_SHOWN;
    see_int(&c14, seen);
    let c15 = crate::sheet::reader::long_marks()?.to_owned();
    see_list_text(&c15, seen);
    let c16 = crate::sheet::reader::short_marks()?.to_owned();
    see_list_text(&c16, seen);
    let c17 = crate::sheet::writer::LEAF_STRENGTH;
    see_int(&c17, seen);
    Ok(())
}

/// Every value the constants of `sheet.laws.worth_what_it_should_be` hold.
pub fn law_1(_m: &mut Machine, seen: &mut Seen<Typed>) -> R<()> {
    let c0 = crate::sheet::cell::LAST_ROW;
    see_row_no(&c0, seen);
    let c1 = crate::sheet::cell::LAST_COL;
    see_col_no(&c1, seen);
    let c2 = crate::sheet::cell::ALPHABET.to_string();
    see_text(&c2, seen);
    let c3 = crate::sheet::command::TYPED_WORD.to_string();
    see_text(&c3, seen);
    let c4 = crate::sheet::content::LONGEST;
    see_int(&c4, seen);
    let c6 = crate::sheet::formula::all_ops()?.to_owned();
    see_list_op(&c6, seen);
    let c7 = crate::sheet::formula::PERCENT_STRENGTH;
    see_int(&c7, seen);
    let c8 = crate::sheet::formula::NEGATION_STRENGTH;
    see_int(&c8, seen);
    let c10 = crate::sheet::number::LIMIT;
    see_int(&c10, seen);
    let c11 = crate::sheet::number::zero()?.to_owned();
    see_number(&c11, seen);
    let c12 = crate::sheet::number::one()?.to_owned();
    see_number(&c12, seen);
    let c13 = crate::sheet::number::hundred()?.to_owned();
    see_number(&c13, seen);
    let c14 = crate::sheet::number::DECIMALS_SHOWN;
    see_int(&c14, seen);
    let c15 = crate::sheet::reader::long_marks()?.to_owned();
    see_list_text(&c15, seen);
    let c16 = crate::sheet::reader::short_marks()?.to_owned();
    see_list_text(&c16, seen);
    let c17 = crate::sheet::writer::LEAF_STRENGTH;
    see_int(&c17, seen);
    Ok(())
}

/// Every value the constants of `sheet.laws.the_history_is_what_was` hold.
pub fn law_2(_m: &mut Machine, seen: &mut Seen<Typed>) -> R<()> {
    let c0 = crate::sheet::cell::LAST_ROW;
    see_row_no(&c0, seen);
    let c1 = crate::sheet::cell::LAST_COL;
    see_col_no(&c1, seen);
    let c2 = crate::sheet::cell::ALPHABET.to_string();
    see_text(&c2, seen);
    let c3 = crate::sheet::content::LONGEST;
    see_int(&c3, seen);
    let c5 = crate::sheet::formula::all_ops()?.to_owned();
    see_list_op(&c5, seen);
    let c7 = crate::sheet::number::LIMIT;
    see_int(&c7, seen);
    let c8 = crate::sheet::number::zero()?.to_owned();
    see_number(&c8, seen);
    let c9 = crate::sheet::number::one()?.to_owned();
    see_number(&c9, seen);
    let c10 = crate::sheet::number::hundred()?.to_owned();
    see_number(&c10, seen);
    let c11 = crate::sheet::number::DECIMALS_SHOWN;
    see_int(&c11, seen);
    let c12 = crate::sheet::reader::long_marks()?.to_owned();
    see_list_text(&c12, seen);
    let c13 = crate::sheet::reader::short_marks()?.to_owned();
    see_list_text(&c13, seen);
    Ok(())
}

/// Every value the constants of `sheet.laws.a_line_moves_what_is_there` hold.
pub fn law_3(_m: &mut Machine, seen: &mut Seen<Typed>) -> R<()> {
    let c0 = crate::sheet::cell::LAST_ROW;
    see_row_no(&c0, seen);
    let c1 = crate::sheet::cell::LAST_COL;
    see_col_no(&c1, seen);
    let c2 = crate::sheet::cell::ALPHABET.to_string();
    see_text(&c2, seen);
    let c3 = crate::sheet::content::LONGEST;
    see_int(&c3, seen);
    let c5 = crate::sheet::formula::all_ops()?.to_owned();
    see_list_op(&c5, seen);
    let c7 = crate::sheet::number::LIMIT;
    see_int(&c7, seen);
    let c8 = crate::sheet::number::zero()?.to_owned();
    see_number(&c8, seen);
    let c9 = crate::sheet::number::one()?.to_owned();
    see_number(&c9, seen);
    let c10 = crate::sheet::number::hundred()?.to_owned();
    see_number(&c10, seen);
    let c11 = crate::sheet::number::DECIMALS_SHOWN;
    see_int(&c11, seen);
    let c12 = crate::sheet::reader::long_marks()?.to_owned();
    see_list_text(&c12, seen);
    let c13 = crate::sheet::reader::short_marks()?.to_owned();
    see_list_text(&c13, seen);
    Ok(())
}

/// Every value the constants of `sheet.tests.functions.a_sum_is_its_plus_signs` hold.
pub fn law_4(_m: &mut Machine, seen: &mut Seen<Typed>) -> R<()> {
    let c0 = crate::sheet::cell::LAST_ROW;
    see_row_no(&c0, seen);
    let c1 = crate::sheet::cell::ALPHABET.to_string();
    see_text(&c1, seen);
    let c3 = crate::sheet::number::LIMIT;
    see_int(&c3, seen);
    let c4 = crate::sheet::number::zero()?.to_owned();
    see_number(&c4, seen);
    let c5 = crate::sheet::number::one()?.to_owned();
    see_number(&c5, seen);
    let c6 = crate::sheet::number::hundred()?.to_owned();
    see_number(&c6, seen);
    let c7 = crate::sheet::number::DECIMALS_SHOWN;
    see_int(&c7, seen);
    Ok(())
}

/// Every value the constants of `sheet.cell.a_name_is_read_as_its_cell` hold.
pub fn test_0(_m: &mut Machine, seen: &mut Seen<Typed>) -> R<()> {
    let c0 = crate::sheet::cell::LAST_ROW;
    see_row_no(&c0, seen);
    let c1 = crate::sheet::cell::ALPHABET.to_string();
    see_text(&c1, seen);
    Ok(())
}

/// Every value the constants of `sheet.laws.filled_in_any_order` hold.
pub fn test_6(_m: &mut Machine, seen: &mut Seen<Typed>) -> R<()> {
    let c0 = crate::sheet::cell::LAST_ROW;
    see_row_no(&c0, seen);
    let c1 = crate::sheet::cell::LAST_COL;
    see_col_no(&c1, seen);
    let c2 = crate::sheet::cell::ALPHABET.to_string();
    see_text(&c2, seen);
    let c3 = crate::sheet::content::LONGEST;
    see_int(&c3, seen);
    let c5 = crate::sheet::formula::all_ops()?.to_owned();
    see_list_op(&c5, seen);
    let c7 = crate::sheet::number::LIMIT;
    see_int(&c7, seen);
    let c8 = crate::sheet::number::zero()?.to_owned();
    see_number(&c8, seen);
    let c9 = crate::sheet::number::one()?.to_owned();
    see_number(&c9, seen);
    let c10 = crate::sheet::number::hundred()?.to_owned();
    see_number(&c10, seen);
    let c11 = crate::sheet::number::DECIMALS_SHOWN;
    see_int(&c11, seen);
    let c12 = crate::sheet::reader::long_marks()?.to_owned();
    see_list_text(&c12, seen);
    let c13 = crate::sheet::reader::short_marks()?.to_owned();
    see_list_text(&c13, seen);
    Ok(())
}

/// Every value the constants of `sheet.laws.saved_and_opened_again` hold.
pub fn test_7(_m: &mut Machine, seen: &mut Seen<Typed>) -> R<()> {
    let c0 = crate::sheet::cell::LAST_ROW;
    see_row_no(&c0, seen);
    let c1 = crate::sheet::cell::LAST_COL;
    see_col_no(&c1, seen);
    let c2 = crate::sheet::cell::ALPHABET.to_string();
    see_text(&c2, seen);
    let c3 = crate::sheet::content::LONGEST;
    see_int(&c3, seen);
    let c5 = crate::sheet::formula::all_ops()?.to_owned();
    see_list_op(&c5, seen);
    let c6 = crate::sheet::formula::PERCENT_STRENGTH;
    see_int(&c6, seen);
    let c7 = crate::sheet::formula::NEGATION_STRENGTH;
    see_int(&c7, seen);
    let c9 = crate::sheet::number::LIMIT;
    see_int(&c9, seen);
    let c10 = crate::sheet::number::zero()?.to_owned();
    see_number(&c10, seen);
    let c11 = crate::sheet::number::one()?.to_owned();
    see_number(&c11, seen);
    let c12 = crate::sheet::number::hundred()?.to_owned();
    see_number(&c12, seen);
    let c13 = crate::sheet::number::DECIMALS_SHOWN;
    see_int(&c13, seen);
    let c14 = crate::sheet::reader::long_marks()?.to_owned();
    see_list_text(&c14, seen);
    let c15 = crate::sheet::reader::short_marks()?.to_owned();
    see_list_text(&c15, seen);
    let c16 = crate::sheet::writer::LEAF_STRENGTH;
    see_int(&c16, seen);
    Ok(())
}

/// Every value the constants of `sheet.tests.circles.in_a_circle_when_it_needs_itself` hold.
pub fn test_9(_m: &mut Machine, seen: &mut Seen<Typed>) -> R<()> {
    let c0 = crate::sheet::cell::LAST_ROW;
    see_row_no(&c0, seen);
    let c1 = crate::sheet::cell::ALPHABET.to_string();
    see_text(&c1, seen);
    let c2 = crate::sheet::content::LONGEST;
    see_int(&c2, seen);
    let c4 = crate::sheet::formula::all_ops()?.to_owned();
    see_list_op(&c4, seen);
    let c6 = crate::sheet::number::LIMIT;
    see_int(&c6, seen);
    let c7 = crate::sheet::number::zero()?.to_owned();
    see_number(&c7, seen);
    let c8 = crate::sheet::number::one()?.to_owned();
    see_number(&c8, seen);
    let c9 = crate::sheet::number::hundred()?.to_owned();
    see_number(&c9, seen);
    let c10 = crate::sheet::number::DECIMALS_SHOWN;
    see_int(&c10, seen);
    let c11 = crate::sheet::reader::long_marks()?.to_owned();
    see_list_text(&c11, seen);
    let c12 = crate::sheet::reader::short_marks()?.to_owned();
    see_list_text(&c12, seen);
    Ok(())
}

/// Every value the constants of `sheet.tests.contents.shown_and_typed_again` hold.
pub fn test_10(_m: &mut Machine, seen: &mut Seen<Typed>) -> R<()> {
    let c0 = crate::sheet::cell::LAST_ROW;
    see_row_no(&c0, seen);
    let c1 = crate::sheet::cell::ALPHABET.to_string();
    see_text(&c1, seen);
    let c2 = crate::sheet::content::LONGEST;
    see_int(&c2, seen);
    let c4 = crate::sheet::formula::all_ops()?.to_owned();
    see_list_op(&c4, seen);
    let c5 = crate::sheet::formula::PERCENT_STRENGTH;
    see_int(&c5, seen);
    let c6 = crate::sheet::formula::NEGATION_STRENGTH;
    see_int(&c6, seen);
    let c8 = crate::sheet::reader::long_marks()?.to_owned();
    see_list_text(&c8, seen);
    let c9 = crate::sheet::reader::short_marks()?.to_owned();
    see_list_text(&c9, seen);
    let c10 = crate::sheet::writer::LEAF_STRENGTH;
    see_int(&c10, seen);
    Ok(())
}

/// Every value the constants of `sheet.tests.contents.shown_and_typed_again_in_pieces` hold.
pub fn test_11(_m: &mut Machine, seen: &mut Seen<Typed>) -> R<()> {
    let c0 = crate::sheet::cell::LAST_ROW;
    see_row_no(&c0, seen);
    let c1 = crate::sheet::cell::ALPHABET.to_string();
    see_text(&c1, seen);
    let c2 = crate::sheet::content::LONGEST;
    see_int(&c2, seen);
    let c4 = crate::sheet::formula::all_ops()?.to_owned();
    see_list_op(&c4, seen);
    let c5 = crate::sheet::formula::PERCENT_STRENGTH;
    see_int(&c5, seen);
    let c6 = crate::sheet::formula::NEGATION_STRENGTH;
    see_int(&c6, seen);
    let c8 = crate::sheet::reader::long_marks()?.to_owned();
    see_list_text(&c8, seen);
    let c9 = crate::sheet::reader::short_marks()?.to_owned();
    see_list_text(&c9, seen);
    let c10 = crate::sheet::tests::contents::some_pieces()?.to_owned();
    see_list_text(&c10, seen);
    let c11 = crate::sheet::writer::LEAF_STRENGTH;
    see_int(&c11, seen);
    Ok(())
}

/// Every value the constants of `sheet.tests.contents.a_formula_shown_and_typed_again` hold.
pub fn test_12(_m: &mut Machine, seen: &mut Seen<Typed>) -> R<()> {
    let c0 = crate::sheet::cell::LAST_ROW;
    see_row_no(&c0, seen);
    let c1 = crate::sheet::cell::ALPHABET.to_string();
    see_text(&c1, seen);
    let c2 = crate::sheet::content::LONGEST;
    see_int(&c2, seen);
    let c4 = crate::sheet::formula::all_ops()?.to_owned();
    see_list_op(&c4, seen);
    let c5 = crate::sheet::formula::PERCENT_STRENGTH;
    see_int(&c5, seen);
    let c6 = crate::sheet::formula::NEGATION_STRENGTH;
    see_int(&c6, seen);
    let c8 = crate::sheet::reader::long_marks()?.to_owned();
    see_list_text(&c8, seen);
    let c9 = crate::sheet::reader::short_marks()?.to_owned();
    see_list_text(&c9, seen);
    let c10 = crate::sheet::writer::LEAF_STRENGTH;
    see_int(&c10, seen);
    Ok(())
}

/// Every value the constants of `sheet.tests.formulas.written_and_read_again` hold.
pub fn test_13(_m: &mut Machine, seen: &mut Seen<Typed>) -> R<()> {
    let c0 = crate::sheet::cell::LAST_ROW;
    see_row_no(&c0, seen);
    let c1 = crate::sheet::cell::ALPHABET.to_string();
    see_text(&c1, seen);
    let c3 = crate::sheet::formula::all_ops()?.to_owned();
    see_list_op(&c3, seen);
    let c4 = crate::sheet::formula::PERCENT_STRENGTH;
    see_int(&c4, seen);
    let c5 = crate::sheet::formula::NEGATION_STRENGTH;
    see_int(&c5, seen);
    let c7 = crate::sheet::reader::long_marks()?.to_owned();
    see_list_text(&c7, seen);
    let c8 = crate::sheet::reader::short_marks()?.to_owned();
    see_list_text(&c8, seen);
    let c9 = crate::sheet::writer::LEAF_STRENGTH;
    see_int(&c9, seen);
    Ok(())
}

/// Every value the constants of `sheet.tests.functions.what_goes_first` hold.
pub fn test_14(_m: &mut Machine, seen: &mut Seen<Typed>) -> R<()> {
    let c0 = crate::sheet::cell::LAST_ROW;
    see_row_no(&c0, seen);
    let c1 = crate::sheet::cell::ALPHABET.to_string();
    see_text(&c1, seen);
    let c2 = crate::sheet::content::LONGEST;
    see_int(&c2, seen);
    let c4 = crate::sheet::formula::all_ops()?.to_owned();
    see_list_op(&c4, seen);
    let c6 = crate::sheet::number::LIMIT;
    see_int(&c6, seen);
    let c7 = crate::sheet::number::zero()?.to_owned();
    see_number(&c7, seen);
    let c8 = crate::sheet::number::one()?.to_owned();
    see_number(&c8, seen);
    let c9 = crate::sheet::number::hundred()?.to_owned();
    see_number(&c9, seen);
    let c10 = crate::sheet::number::DECIMALS_SHOWN;
    see_int(&c10, seen);
    let c11 = crate::sheet::reader::long_marks()?.to_owned();
    see_list_text(&c11, seen);
    let c12 = crate::sheet::reader::short_marks()?.to_owned();
    see_list_text(&c12, seen);
    Ok(())
}

/// Every value the constants of `sheet.tests.functions.what_a_formula_is_worth` hold.
pub fn test_15(_m: &mut Machine, seen: &mut Seen<Typed>) -> R<()> {
    let c0 = crate::sheet::cell::LAST_ROW;
    see_row_no(&c0, seen);
    let c1 = crate::sheet::cell::ALPHABET.to_string();
    see_text(&c1, seen);
    let c2 = crate::sheet::content::LONGEST;
    see_int(&c2, seen);
    let c4 = crate::sheet::formula::all_ops()?.to_owned();
    see_list_op(&c4, seen);
    let c6 = crate::sheet::number::LIMIT;
    see_int(&c6, seen);
    let c7 = crate::sheet::number::zero()?.to_owned();
    see_number(&c7, seen);
    let c8 = crate::sheet::number::one()?.to_owned();
    see_number(&c8, seen);
    let c9 = crate::sheet::number::hundred()?.to_owned();
    see_number(&c9, seen);
    let c10 = crate::sheet::number::DECIMALS_SHOWN;
    see_int(&c10, seen);
    let c11 = crate::sheet::reader::long_marks()?.to_owned();
    see_list_text(&c11, seen);
    let c12 = crate::sheet::reader::short_marks()?.to_owned();
    see_list_text(&c12, seen);
    Ok(())
}

/// Every value the constants of `sheet.tests.functions.what_cells_are_worth` hold.
pub fn test_16(_m: &mut Machine, seen: &mut Seen<Typed>) -> R<()> {
    let c0 = crate::sheet::cell::LAST_ROW;
    see_row_no(&c0, seen);
    let c1 = crate::sheet::cell::LAST_COL;
    see_col_no(&c1, seen);
    let c2 = crate::sheet::cell::ALPHABET.to_string();
    see_text(&c2, seen);
    let c3 = crate::sheet::content::LONGEST;
    see_int(&c3, seen);
    let c5 = crate::sheet::formula::all_ops()?.to_owned();
    see_list_op(&c5, seen);
    let c7 = crate::sheet::number::LIMIT;
    see_int(&c7, seen);
    let c8 = crate::sheet::number::zero()?.to_owned();
    see_number(&c8, seen);
    let c9 = crate::sheet::number::one()?.to_owned();
    see_number(&c9, seen);
    let c10 = crate::sheet::number::hundred()?.to_owned();
    see_number(&c10, seen);
    let c11 = crate::sheet::number::DECIMALS_SHOWN;
    see_int(&c11, seen);
    let c12 = crate::sheet::reader::long_marks()?.to_owned();
    see_list_text(&c12, seen);
    let c13 = crate::sheet::reader::short_marks()?.to_owned();
    see_list_text(&c13, seen);
    Ok(())
}

/// Every value the constants of `sheet.tests.lines.a_line_in_and_out_changes_nothing` hold.
pub fn test_24(_m: &mut Machine, seen: &mut Seen<Typed>) -> R<()> {
    let c0 = crate::sheet::cell::LAST_ROW;
    see_row_no(&c0, seen);
    let c1 = crate::sheet::cell::LAST_COL;
    see_col_no(&c1, seen);
    let c2 = crate::sheet::cell::ALPHABET.to_string();
    see_text(&c2, seen);
    let c3 = crate::sheet::content::LONGEST;
    see_int(&c3, seen);
    let c5 = crate::sheet::formula::all_ops()?.to_owned();
    see_list_op(&c5, seen);
    let c7 = crate::sheet::number::LIMIT;
    see_int(&c7, seen);
    let c8 = crate::sheet::number::zero()?.to_owned();
    see_number(&c8, seen);
    let c9 = crate::sheet::number::one()?.to_owned();
    see_number(&c9, seen);
    let c10 = crate::sheet::number::hundred()?.to_owned();
    see_number(&c10, seen);
    let c11 = crate::sheet::number::DECIMALS_SHOWN;
    see_int(&c11, seen);
    let c12 = crate::sheet::reader::long_marks()?.to_owned();
    see_list_text(&c12, seen);
    let c13 = crate::sheet::reader::short_marks()?.to_owned();
    see_list_text(&c13, seen);
    Ok(())
}

/// A value of `Map[Cell, Content]`, and what it holds.
fn see_map_cell_content(
    v: &BTreeMap<crate::sheet::cell::Cell, crate::sheet::content::Content>,
    seen: &mut Seen<Typed>,
) {
    for (k, x) in v {
        see_cell(k, seen);
        see_content(x, seen);
    }
}

/// A value of `Map[Cell, Value]`, and what it holds.
fn see_map_cell_value(
    v: &BTreeMap<crate::sheet::cell::Cell, crate::sheet::value::Value>,
    seen: &mut Seen<Typed>,
) {
    for (k, x) in v {
        see_cell(k, seen);
        see_value(x, seen);
    }
}

/// A value of `Map[Block, Set[Cell]]`, and what it holds.
fn see_map_block_set_cell(
    v: &BTreeMap<crate::sheet::cell::Block, BTreeSet<crate::sheet::cell::Cell>>,
    seen: &mut Seen<Typed>,
) {
    for (k, x) in v {
        see_block(k, seen);
        see_set_cell(x, seen);
    }
}

/// A value of `List[Edit]`, and what it holds.
fn see_list_edit(
    v: &[BTreeMap<crate::sheet::cell::Cell, crate::sheet::book::Change>],
    seen: &mut Seen<Typed>,
) {
    for x in v {
        see_edit(x, seen);
    }
}

/// A value of `Set[Cell]`, and what it holds.
fn see_set_cell(v: &BTreeSet<crate::sheet::cell::Cell>, seen: &mut Seen<Typed>) {
    for x in v {
        see_cell(x, seen);
    }
}

/// A value of `Move`, and what it holds.
fn see_move(v: &crate::sheet::book::Move, seen: &mut Seen<Typed>) {
    seen.of.r#move.push(v.to_owned());
    if let crate::sheet::book::Move::Do { step: x0 } = v {
        see_edit(x0, seen);
    }
}

/// A value of `Cell`, and what it holds.
fn see_cell(v: &crate::sheet::cell::Cell, seen: &mut Seen<Typed>) {
    seen.of.cell.push(v.to_owned());
    see_row_no(&Int::from(v.row), seen);
    see_col_no(&Int::from(v.col), seen);
}

/// A value of `Text`, and what it holds.
fn see_text(v: &str, seen: &mut Seen<Typed>) {
    seen.of.text.push(v.to_owned());
    seen.texts.push(v.to_owned());
}

/// A value of `List[List[Text]]`, and what it holds.
fn see_list_list_text(v: &[Vec<String>], seen: &mut Seen<Typed>) {
    for x in v {
        see_list_text(x, seen);
    }
}

/// A value of `Line`, and what it holds.
fn see_line(v: &crate::sheet::cell::Line, seen: &mut Seen<Typed>) {
    seen.of.line.push(v.to_owned());
    match v {
        crate::sheet::cell::Line::Row { row: x0 } => {
            see_row_no(x0, seen);
        }
        crate::sheet::cell::Line::Col { col: x0 } => {
            see_col_no(x0, seen);
        }
    }
}

/// A value of `List[Text]`, and what it holds.
fn see_list_text(v: &[String], seen: &mut Seen<Typed>) {
    for x in v {
        see_text(x, seen);
    }
}

/// A value of `Spot`, and what it holds.
fn see_spot(v: &crate::sheet::tests::corner::Spot, seen: &mut Seen<Typed>) {
    seen.of.spot.push(v.to_owned());
    see_range_1_4(&Int::from(v.row), seen);
    see_range_1_3(&Int::from(v.col), seen);
}

/// A value of `Typed`, and what it holds.
fn see_typed(v: &crate::sheet::tests::corner::Typed, seen: &mut Seen<Typed>) {
    seen.of.typed.push(v.to_owned());
    match v {
        crate::sheet::tests::corner::Typed::Small { n: x0 } => {
            see_range_minus2_2(x0, seen);
        }
        crate::sheet::tests::corner::Typed::Said { what: x0 } => {
            see_range_0_3_open(x0, seen);
        }
        crate::sheet::tests::corner::Typed::One { at: x0 } => {
            see_spot(x0, seen);
        }
        crate::sheet::tests::corner::Typed::Pair { op: x0, a: x1, b: x2 } => {
            see_op(x0, seen);
            see_spot(x1, seen);
            see_spot(x2, seen);
        }
        crate::sheet::tests::corner::Typed::Fold { from: x1, to: x2, .. } => {
            see_spot(x1, seen);
            see_spot(x2, seen);
        }
        crate::sheet::tests::corner::Typed::Choice { of: x0, yes: x1, no: x2 } => {
            see_spot(x0, seen);
            see_spot(x1, seen);
            see_spot(x2, seen);
        }
        _ => {}
    }
}

/// A value of `Near`, and what it holds.
fn see_near(v: &crate::sheet::tests::corner::Near, seen: &mut Seen<Typed>) {
    seen.of.near.push(v.to_owned());
    match v {
        crate::sheet::tests::corner::Near::Down { row: x0 } => {
            see_range_1_5(x0, seen);
        }
        crate::sheet::tests::corner::Near::Across { col: x0 } => {
            see_range_1_4(x0, seen);
        }
    }
}

/// A value of `RowNo`, and what it holds.
fn see_row_no(v: &Int, seen: &mut Seen<Typed>) {
    seen.of.row_no.push(*v);
    see_range_1_10000(v, seen);
}

/// A value of `ColNo`, and what it holds.
fn see_col_no(v: &Int, seen: &mut Seen<Typed>) {
    seen.of.col_no.push(*v);
    see_range_1_702(v, seen);
}

/// A value of `Int`, and what it holds.
fn see_int(v: &Int, seen: &mut Seen<Typed>) {
    seen.ints.push(*v);
}

/// A value of `List[Op]`, and what it holds.
fn see_list_op(v: &[crate::sheet::formula::Op], seen: &mut Seen<Typed>) {
    for x in v {
        see_op(x, seen);
    }
}

/// A value of `Number`, and what it holds.
fn see_number(v: &crate::sheet::number::Number, seen: &mut Seen<Typed>) {
    seen.of.number.push(v.to_owned());
    see_top(&Int::from(v.top), seen);
    see_under(&Int::from(v.under), seen);
}

/// A value of `Content`, and what it holds.
fn see_content(v: &crate::sheet::content::Content, seen: &mut Seen<Typed>) {
    seen.of.content.push(v.to_owned());
    match v {
        crate::sheet::content::Content::Figure { is: x0 } => {
            see_literal(x0, seen);
        }
        crate::sheet::content::Content::Words { is: x0 } => {
            see_text(x0, seen);
        }
        crate::sheet::content::Content::Formula { is: x0 } => {
            see_expr(x0, seen);
        }
        crate::sheet::content::Content::Unread { typed: x0 } => {
            see_text(x0, seen);
        }
        _ => {}
    }
}

/// A value of `Value`, and what it holds.
fn see_value(v: &crate::sheet::value::Value, seen: &mut Seen<Typed>) {
    seen.of.value.push(v.to_owned());
    match v {
        crate::sheet::value::Value::Num { is: x0 } => {
            see_number(x0, seen);
        }
        crate::sheet::value::Value::Str { is: x0 } => {
            see_text(x0, seen);
        }
        crate::sheet::value::Value::Bad { is: x0 } => {
            see_trouble(x0, seen);
        }
        _ => {}
    }
}

/// A value of `Block`, and what it holds.
fn see_block(v: &crate::sheet::cell::Block, seen: &mut Seen<Typed>) {
    seen.of.block.push(v.to_owned());
    see_row_no(&Int::from(v.top), seen);
    see_col_no(&Int::from(v.left), seen);
    see_row_no(&Int::from(v.bottom), seen);
    see_col_no(&Int::from(v.right), seen);
}

/// A value of `Edit`, and what it holds.
fn see_edit(
    v: &BTreeMap<crate::sheet::cell::Cell, crate::sheet::book::Change>,
    seen: &mut Seen<Typed>,
) {
    see_map_cell_change(v, seen);
}

/// A value of `1..=4`, and what it holds.
fn see_range_1_4(v: &Int, seen: &mut Seen<Typed>) {
    seen.of.range_1_4.push(*v);
    seen.ints.push(*v);
}

/// A value of `1..=3`, and what it holds.
fn see_range_1_3(v: &Int, seen: &mut Seen<Typed>) {
    seen.of.range_1_3.push(*v);
    seen.ints.push(*v);
}

/// A value of `-2..=2`, and what it holds.
fn see_range_minus2_2(v: &Int, seen: &mut Seen<Typed>) {
    seen.of.range_minus2_2.push(*v);
    seen.ints.push(*v);
}

/// A value of `0..<3`, and what it holds.
fn see_range_0_3_open(v: &Int, seen: &mut Seen<Typed>) {
    seen.of.range_0_3_open.push(*v);
    seen.ints.push(*v);
}

/// A value of `Op`, and what it holds.
fn see_op(v: &crate::sheet::formula::Op, seen: &mut Seen<Typed>) {
    seen.of.op.push(v.to_owned());
}

/// A value of `1..=5`, and what it holds.
fn see_range_1_5(v: &Int, seen: &mut Seen<Typed>) {
    seen.of.range_1_5.push(*v);
    seen.ints.push(*v);
}

/// A value of `1..=10000`, and what it holds.
fn see_range_1_10000(v: &Int, seen: &mut Seen<Typed>) {
    seen.of.range_1_10000.push(*v);
    seen.ints.push(*v);
}

/// A value of `1..=702`, and what it holds.
fn see_range_1_702(v: &Int, seen: &mut Seen<Typed>) {
    seen.of.range_1_702.push(*v);
    seen.ints.push(*v);
}

/// A value of `Top`, and what it holds.
fn see_top(v: &Int, seen: &mut Seen<Typed>) {
    seen.of.top.push(*v);
    see_range_minus1000000000000000000_1000000000000000000(v, seen);
}

/// A value of `Under`, and what it holds.
fn see_under(v: &Int, seen: &mut Seen<Typed>) {
    seen.of.under.push(*v);
    see_range_1_1000000000000000000(v, seen);
}

/// A value of `Literal`, and what it holds.
fn see_literal(v: &crate::sheet::number::Literal, seen: &mut Seen<Typed>) {
    seen.of.literal.push(v.to_owned());
    see_range_minus999999999999999999_999999999999999999(&Int::from(v.digits), seen);
    see_range_0_18(&Int::from(v.places), seen);
}

/// A value of `Expr`, and what it holds.
fn see_expr(v: &crate::sheet::formula::Expr, seen: &mut Seen<Typed>) {
    seen.of.expr.push(v.to_owned());
    match v {
        crate::sheet::formula::Expr::Amount { is: x0 } => {
            see_unsigned(x0, seen);
        }
        crate::sheet::formula::Expr::Quote { text: x0 } => {
            see_text(x0, seen);
        }
        crate::sheet::formula::Expr::At { cell: x0 } => {
            see_ref(x0, seen);
        }
        crate::sheet::formula::Expr::Many { area: x0 } => {
            see_area(x0, seen);
        }
        crate::sheet::formula::Expr::Negated { of: x0 } => {
            see_expr(x0, seen);
        }
        crate::sheet::formula::Expr::Percent { of: x0 } => {
            see_expr(x0, seen);
        }
        crate::sheet::formula::Expr::Two { op: x0, left: x1, right: x2 } => {
            see_op(x0, seen);
            see_expr(x1, seen);
            see_expr(x2, seen);
        }
        crate::sheet::formula::Expr::Call { args: x1, .. } => {
            see_list_expr(x1, seen);
        }
        crate::sheet::formula::Expr::Unknown { name: x0, args: x1 } => {
            see_stranger(x0, seen);
            see_list_expr(x1, seen);
        }
        crate::sheet::formula::Expr::Named { name: x0 } => {
            see_name(x0, seen);
        }
        _ => {}
    }
}

/// A value of `Trouble`, and what it holds.
fn see_trouble(v: &crate::sheet::value::Trouble, seen: &mut Seen<Typed>) {
    seen.of.trouble.push(v.to_owned());
    if let crate::sheet::value::Trouble::Circle { through: x0 } = v {
        see_list_cell(x0, seen);
    }
}

/// A value of `Map[Cell, Change]`, and what it holds.
fn see_map_cell_change(
    v: &BTreeMap<crate::sheet::cell::Cell, crate::sheet::book::Change>,
    seen: &mut Seen<Typed>,
) {
    for (k, x) in v {
        see_cell(k, seen);
        see_change(x, seen);
    }
}

/// A value of `-1000000000000000000..=1000000000000000000`, and what it holds.
fn see_range_minus1000000000000000000_1000000000000000000(
    v: &Int,
    seen: &mut Seen<Typed>,
) {
    seen.of.range_minus1000000000000000000_1000000000000000000.push(*v);
    seen.ints.push(*v);
}

/// A value of `1..=1000000000000000000`, and what it holds.
fn see_range_1_1000000000000000000(v: &Int, seen: &mut Seen<Typed>) {
    seen.of.range_1_1000000000000000000.push(*v);
    seen.ints.push(*v);
}

/// A value of `-999999999999999999..=999999999999999999`, and what it holds.
fn see_range_minus999999999999999999_999999999999999999(
    v: &Int,
    seen: &mut Seen<Typed>,
) {
    seen.of.range_minus999999999999999999_999999999999999999.push(*v);
    seen.ints.push(*v);
}

/// A value of `0..=18`, and what it holds.
fn see_range_0_18(v: &Int, seen: &mut Seen<Typed>) {
    seen.of.range_0_18.push(*v);
    seen.ints.push(*v);
}

/// A value of `Unsigned`, and what it holds.
fn see_unsigned(v: &crate::sheet::number::Literal, seen: &mut Seen<Typed>) {
    seen.of.unsigned.push(v.to_owned());
    see_literal_where5(v, seen);
}

/// A value of `Ref`, and what it holds.
fn see_ref(v: &crate::sheet::formula::Ref, seen: &mut Seen<Typed>) {
    seen.of.r#ref.push(v.to_owned());
    see_row_no(&Int::from(v.row), seen);
    see_col_no(&Int::from(v.col), seen);
}

/// A value of `Area`, and what it holds.
fn see_area(v: &crate::sheet::formula::Corners, seen: &mut Seen<Typed>) {
    seen.of.area.push(v.to_owned());
    see_corners_where2(v, seen);
}

/// A value of `List[Expr]`, and what it holds.
fn see_list_expr(v: &[crate::sheet::formula::Expr], seen: &mut Seen<Typed>) {
    for x in v {
        see_expr(x, seen);
    }
}

/// A value of `Stranger`, and what it holds.
fn see_stranger(v: &str, seen: &mut Seen<Typed>) {
    seen.of.stranger.push(v.to_owned());
    see_text_where1(v, seen);
}

/// A value of `Name`, and what it holds.
fn see_name(v: &str, seen: &mut Seen<Typed>) {
    seen.of.name.push(v.to_owned());
    see_text_where0(v, seen);
}

/// A value of `List[Cell]`, and what it holds.
fn see_list_cell(v: &[crate::sheet::cell::Cell], seen: &mut Seen<Typed>) {
    for x in v {
        see_cell(x, seen);
    }
}

/// A value of `Change`, and what it holds.
fn see_change(v: &crate::sheet::book::Change, seen: &mut Seen<Typed>) {
    seen.of.change.push(v.to_owned());
    see_option_content(&v.was, seen);
    see_option_content(&v.now, seen);
}

/// A value of `Literal where self.digits >= 0`, and what it holds.
fn see_literal_where5(v: &crate::sheet::number::Literal, seen: &mut Seen<Typed>) {
    seen.of.literal_where5.push(v.to_owned());
    see_literal(v, seen);
}

/// A value of `Corners where in_order(self)`, and what it holds.
fn see_corners_where2(v: &crate::sheet::formula::Corners, seen: &mut Seen<Typed>) {
    seen.of.corners_where2.push(v.to_owned());
    see_corners(v, seen);
}

/// A value of `Text where is_stranger(self)`, and what it holds.
fn see_text_where1(v: &str, seen: &mut Seen<Typed>) {
    seen.of.text_where1.push(v.to_owned());
    see_text(v, seen);
}

/// A value of `Text where is_name(self)`, and what it holds.
fn see_text_where0(v: &str, seen: &mut Seen<Typed>) {
    seen.of.text_where0.push(v.to_owned());
    see_text(v, seen);
}

/// A value of `Option[Content]`, and what it holds.
fn see_option_content(v: &Opt<crate::sheet::content::Content>, seen: &mut Seen<Typed>) {
    if let Opt::Some(x) = v {
        see_content(x, seen);
    }
}

/// A value of `Corners`, and what it holds.
fn see_corners(v: &crate::sheet::formula::Corners, seen: &mut Seen<Typed>) {
    seen.of.corners.push(v.to_owned());
    see_ref(&v.from, seen);
    see_ref(&v.to, seen);
}
