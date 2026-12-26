//! The app's manifest: its notes, parameters and rules as data, with calls from plain data.

use crate::rt::{self, Failure, Int, Opt, R};
use crate::machine::Machine;
use crate::machine::World;
use crate::rt::data::{AsData, Data, Shape, Ty};
use crate::rt::app::{
    Answers, App, AppParam, Asked, Decl, ErrorInfo, Func, Hidden, Note, NoteArg,
    NoteValue, Param, Read, Rule, State,
};

use std::collections::{BTreeMap, BTreeSet};
use crate::rt::id::Id;
use crate::rt::time::Time;
use crate::rt::token::Token;
use crate::rt::url::Url;

fn call_invite_0(m: &mut Machine, args: &[Option<&Data>]) -> R<Data> {
    let a0 = rt::app::arg_or_default::<crate::units::Eur>(args, 0, "money")?;
    Ok(crate::shop::invite(m, a0)?.to_data())
}

fn call_supply_1(m: &mut Machine, args: &[Option<&Data>]) -> R<Data> {
    let a0 = rt::app::arg::<String>(args, 0, "sku")?;
    let a1 = rt::app::arg::<String>(args, 1, "name")?;
    let a2 = rt::app::arg::<crate::units::Eur>(args, 2, "price")?;
    let a3 = rt::app::arg::<Int>(args, 3, "count")?;
    Ok(crate::shop::supply(m, &a0, &a1, a2, a3)?.to_data())
}

fn call_place_2(m: &mut Machine, args: &[Option<&Data>]) -> R<Data> {
    let a0 = rt::app::arg::<Id>(args, 0, "by")?;
    let a1 = rt::app::arg::<Vec<crate::shop::Line>>(args, 1, "lines")?;
    let a2 = rt::app::arg_or_default::<Opt<String>>(args, 2, "note")?;
    Ok(crate::shop::place(m, a0, &a1, a2)?.to_data())
}

fn call_pay_3(m: &mut Machine, args: &[Option<&Data>]) -> R<Data> {
    let a0 = rt::app::arg::<Id>(args, 0, "by")?;
    let a1 = rt::app::arg::<Id>(args, 1, "id")?;
    Ok(crate::shop::pay(m, a0, a1)?.to_data())
}

fn call_cancel_4(m: &mut Machine, args: &[Option<&Data>]) -> R<Data> {
    let a0 = rt::app::arg::<Id>(args, 0, "by")?;
    let a1 = rt::app::arg::<Id>(args, 1, "id")?;
    Ok(crate::shop::cancel(m, a0, a1)?.to_data())
}

fn call_expire_5(m: &mut Machine, _args: &[Option<&Data>]) -> R<Data> {
    Ok(crate::shop::expire(m)?.to_data())
}

fn call_back_on_the_shelf_6(m: &mut Machine, args: &[Option<&Data>]) -> R<Data> {
    let a0 = rt::app::arg::<Vec<crate::shop::Line>>(args, 0, "lines")?;
    Ok(crate::shop::back_on_the_shelf(m, &a0)?.to_data())
}

fn call_remark_7(m: &mut Machine, args: &[Option<&Data>]) -> R<Data> {
    let a0 = rt::app::arg::<Id>(args, 0, "by")?;
    let a1 = rt::app::arg::<Id>(args, 1, "id")?;
    let a2 = rt::app::arg::<Opt<String>>(args, 2, "note")?;
    Ok(crate::shop::remark(m, a0, a1, &a2)?.to_data())
}

fn call_shop_order_life_moved_8(m: &mut Machine, args: &[Option<&Data>]) -> R<Data> {
    let a0 = rt::app::arg::<Id>(args, 0, "at")?;
    let a1 = rt::app::arg::<Int>(args, 1, "from")?;
    let a2 = rt::app::arg::<Int>(args, 2, "to")?;
    let a3 = rt::app::arg::<Int>(args, 3, "via")?;
    Ok(crate::kernel::shop_order_life_moved(m, a0, a1, a2, a3)?.to_data())
}

fn call_shop_order_life_changed_9(m: &mut Machine, args: &[Option<&Data>]) -> R<Data> {
    let a0 = rt::app::arg::<BTreeMap<Id, Int>>(args, 0, "before")?;
    let a1 = rt::app::arg::<BTreeMap<Id, Int>>(args, 1, "after")?;
    let a2 = rt::app::arg::<Int>(args, 2, "via")?;
    Ok(crate::kernel::shop_order_life_changed(m, &a0, &a1, a2)?.to_data())
}

fn fn_shelf_0(m: &mut Machine, args: &[Option<&Data>]) -> R<Data> {
    let a0 = rt::app::arg_or_default::<Opt<crate::units::Eur>>(args, 0, "under")?;
    Ok(crate::shop::shelf(m, a0)?.to_data())
}

fn fn_order_1(m: &mut Machine, args: &[Option<&Data>]) -> R<Data> {
    let a0 = rt::app::arg::<Id>(args, 0, "by")?;
    let a1 = rt::app::arg::<Id>(args, 1, "id")?;
    Ok(crate::shop::order(m, a0, a1)?.to_data())
}

fn fn_mine_2(m: &mut Machine, args: &[Option<&Data>]) -> R<Data> {
    let a0 = rt::app::arg::<Id>(args, 0, "by")?;
    let a1 = rt::app::arg_or_default::<
        BTreeSet<crate::shop::Status>,
    >(args, 1, "status")?;
    Ok(crate::shop::mine(m, a0, a1)?.to_data())
}

fn fn_card_3(m: &mut Machine, args: &[Option<&Data>]) -> R<Data> {
    let a0 = rt::app::arg::<Id>(args, 0, "by")?;
    Ok(crate::shop::card(m, a0)?.to_data())
}

fn fn_who_4(m: &mut Machine, args: &[Option<&Data>]) -> R<Data> {
    let a0 = rt::app::arg::<String>(args, 0, "key")?;
    Ok(crate::shop::who(m, &a0)?.to_data())
}

impl AsData for crate::shop::Good {
    fn to_data(&self) -> Data {
        Data::Record(
            vec![
                ("sku", self.sku.to_data()),
                ("name", self.name.to_data()),
                ("price", self.price.to_data()),
                ("stock", self.stock.to_data()),
            ],
        )
    }
    fn from_data(d: &Data) -> Option<Self> {
        if !matches!(d, Data::Record(_)) {
            return None;
        }
        Some(crate::shop::Good {
            sku: AsData::from_data(d.field_at(0, "sku")?)
                .filter(|v: &String| crate::conform::sku(v).unwrap_or(false))?,
            name: AsData::from_data(d.field_at(1, "name")?)
                .filter(|v: &String| {
                    crate::conform::text_of_1_to_80(v).unwrap_or(false)
                })?,
            price: AsData::from_data(d.field_at(2, "price")?)
                .filter(|v: &crate::units::Eur| {
                    crate::conform::decimal_2_with_unit_where0(v).unwrap_or(false)
                })?,
            stock: AsData::from_data(d.field_at(3, "stock")?)
                .filter(|v: &Int| crate::conform::int_where1(v).unwrap_or(false))?,
        })
    }
}

impl AsData for crate::shop::Line {
    fn to_data(&self) -> Data {
        Data::Record(
            vec![("sku", self.sku.to_data()), ("count", Int::from(self.count).to_data())],
        )
    }
    fn from_data(d: &Data) -> Option<Self> {
        if !matches!(d, Data::Record(_)) {
            return None;
        }
        Some(crate::shop::Line {
            sku: AsData::from_data(d.field_at(0, "sku")?)
                .filter(|v: &String| crate::conform::sku(v).unwrap_or(false))?,
            count: AsData::from_data(d.field_at(1, "count")?)
                .filter(|v: &Int| crate::conform::range_1_99(v).unwrap_or(false))
                .and_then(|v| i64::try_from(v).ok())?,
        })
    }
}

impl AsData for crate::shop::Status {
    fn to_data(&self) -> Data {
        match self {
            crate::shop::Status::Open => Data::Variant("Open", Vec::new()),
            crate::shop::Status::Paid => Data::Variant("Paid", Vec::new()),
            crate::shop::Status::Cancelled => Data::Variant("Cancelled", Vec::new()),
            crate::shop::Status::Expired => Data::Variant("Expired", Vec::new()),
        }
    }
    fn from_data(d: &Data) -> Option<Self> {
        let Data::Variant(name, _) = d else { return None };
        match *name {
            "Open" => Some(crate::shop::Status::Open),
            "Paid" => Some(crate::shop::Status::Paid),
            "Cancelled" => Some(crate::shop::Status::Cancelled),
            "Expired" => Some(crate::shop::Status::Expired),
            _ => None,
        }
    }
}

impl AsData for crate::shop::Payment {
    fn to_data(&self) -> Data {
        Data::Record(
            vec![("order", self.order.to_data()), ("amount", self.amount.to_data())],
        )
    }
    fn from_data(d: &Data) -> Option<Self> {
        if !matches!(d, Data::Record(_)) {
            return None;
        }
        Some(crate::shop::Payment {
            order: AsData::from_data(d.field_at(0, "order")?)?,
            amount: AsData::from_data(d.field_at(1, "amount")?)?,
        })
    }
}

impl AsData for crate::shop::Order {
    fn to_data(&self) -> Data {
        Data::Record(
            vec![
                ("id", self.id.to_data()),
                ("owner", self.owner.to_data()),
                ("lines", self.lines.to_data()),
                ("total", self.total.to_data()),
                ("until", self.until.to_data()),
                ("status", self.status.to_data()),
                ("note", self.note.to_data()),
            ],
        )
    }
    fn from_data(d: &Data) -> Option<Self> {
        if !matches!(d, Data::Record(_)) {
            return None;
        }
        Some(crate::shop::Order {
            id: AsData::from_data(d.field_at(0, "id")?)?,
            owner: AsData::from_data(d.field_at(1, "owner")?)?,
            lines: AsData::from_data(d.field_at(2, "lines")?)?,
            total: AsData::from_data(d.field_at(3, "total")?)?,
            until: AsData::from_data(d.field_at(4, "until")?)?,
            status: AsData::from_data(d.field_at(5, "status")?)?,
            note: AsData::from_data(d.field_at(6, "note")?)
                .filter(|v: &Opt<String>| {
                    crate::conform::option_text_of_1_to_200(v).unwrap_or(false)
                })?,
        })
    }
}

impl AsData for crate::http::Method {
    fn to_data(&self) -> Data {
        match self {
            crate::http::Method::Get => Data::Variant("Get", Vec::new()),
            crate::http::Method::Post => Data::Variant("Post", Vec::new()),
            crate::http::Method::Put => Data::Variant("Put", Vec::new()),
            crate::http::Method::Patch => Data::Variant("Patch", Vec::new()),
            crate::http::Method::Delete => Data::Variant("Delete", Vec::new()),
        }
    }
    fn from_data(d: &Data) -> Option<Self> {
        let Data::Variant(name, _) = d else { return None };
        match *name {
            "Get" => Some(crate::http::Method::Get),
            "Post" => Some(crate::http::Method::Post),
            "Put" => Some(crate::http::Method::Put),
            "Patch" => Some(crate::http::Method::Patch),
            "Delete" => Some(crate::http::Method::Delete),
            _ => None,
        }
    }
}

impl AsData for crate::http::Reply {
    fn to_data(&self) -> Data {
        Data::Record(
            vec![
                ("status", Int::from(self.status).to_data()),
                ("body", self.body.to_data()),
            ],
        )
    }
    fn from_data(d: &Data) -> Option<Self> {
        if !matches!(d, Data::Record(_)) {
            return None;
        }
        Some(crate::http::Reply {
            status: AsData::from_data(d.field_at(0, "status")?)
                .filter(|v: &Int| crate::conform::status(v).unwrap_or(false))
                .and_then(|v| i64::try_from(v).ok())?,
            body: AsData::from_data(d.field_at(1, "body")?)?,
        })
    }
}

impl AsData for crate::kernel::Counters {
    fn to_data(&self) -> Data {
        Data::Record(
            vec![
                ("commits", self.commits.to_data()),
                ("starts", self.starts.to_data()),
                ("ids", self.ids.to_data()),
                ("seed", self.seed.to_data()),
                ("words", self.words.to_data()),
            ],
        )
    }
    fn from_data(d: &Data) -> Option<Self> {
        if !matches!(d, Data::Record(_)) {
            return None;
        }
        Some(crate::kernel::Counters {
            commits: AsData::from_data(d.field_at(0, "commits")?)?,
            starts: AsData::from_data(d.field_at(1, "starts")?)?,
            ids: AsData::from_data(d.field_at(2, "ids")?)?,
            seed: AsData::from_data(d.field_at(3, "seed")?)?,
            words: AsData::from_data(d.field_at(4, "words")?)?,
        })
    }
}

impl AsData for crate::kernel::Item {
    fn to_data(&self) -> Data {
        match *self {}
    }
    fn from_data(_: &Data) -> Option<Self> {
        None
    }
}

impl AsData for crate::kernel::Queued {
    fn to_data(&self) -> Data {
        Data::Record(
            vec![("commit", self.commit.to_data()), ("item", self.item.to_data())],
        )
    }
    fn from_data(d: &Data) -> Option<Self> {
        if !matches!(d, Data::Record(_)) {
            return None;
        }
        Some(crate::kernel::Queued {
            commit: AsData::from_data(d.field_at(0, "commit")?)?,
            item: AsData::from_data(d.field_at(1, "item")?)?,
        })
    }
}

impl AsData for crate::kernel::Dead {
    fn to_data(&self) -> Data {
        Data::Record(
            vec![
                ("task", self.task.to_data()),
                ("key", self.key.to_data()),
                ("attempt", self.attempt.to_data()),
                ("error", self.error.to_data()),
                ("at", self.at.to_data()),
            ],
        )
    }
    fn from_data(d: &Data) -> Option<Self> {
        if !matches!(d, Data::Record(_)) {
            return None;
        }
        Some(crate::kernel::Dead {
            task: AsData::from_data(d.field_at(0, "task")?)?,
            key: AsData::from_data(d.field_at(1, "key")?)?,
            attempt: AsData::from_data(d.field_at(2, "attempt")?)?,
            error: AsData::from_data(d.field_at(3, "error")?)?,
            at: AsData::from_data(d.field_at(4, "at")?)?,
        })
    }
}

impl AsData for crate::kernel::HttpCallEnd {
    fn to_data(&self) -> Data {
        match self {
            crate::kernel::HttpCallEnd::Live => Data::Variant("Live", Vec::new()),
            crate::kernel::HttpCallEnd::Well { reply } => {
                Data::Variant("Well", vec![("reply", reply.to_data())])
            }
            crate::kernel::HttpCallEnd::Failed => Data::Variant("Failed", Vec::new()),
        }
    }
    fn from_data(d: &Data) -> Option<Self> {
        let Data::Variant(name, _) = d else { return None };
        match *name {
            "Live" => Some(crate::kernel::HttpCallEnd::Live),
            "Well" => {
                Some(crate::kernel::HttpCallEnd::Well {
                    reply: AsData::from_data(d.field_at(0, "reply")?)?,
                })
            }
            "Failed" => Some(crate::kernel::HttpCallEnd::Failed),
            _ => None,
        }
    }
}

impl AsData for crate::kernel::HttpCallArgs {
    fn to_data(&self) -> Data {
        Data::Record(
            vec![
                ("url", self.url.to_data()),
                ("method", self.method.to_data()),
                ("body", self.body.to_data()),
                ("headers", self.headers.to_data()),
                ("bearer", self.bearer.to_data()),
                ("keys", self.keys.to_data()),
                ("sign", self.sign.to_data()),
                ("inside", self.inside.to_data()),
            ],
        )
    }
    fn from_data(d: &Data) -> Option<Self> {
        if !matches!(d, Data::Record(_)) {
            return None;
        }
        Some(crate::kernel::HttpCallArgs {
            url: AsData::from_data(d.field_at(0, "url")?)?,
            method: AsData::from_data(d.field_at(1, "method")?)?,
            body: AsData::from_data(d.field_at(2, "body")?)?,
            headers: AsData::from_data(d.field_at(3, "headers")?)?,
            bearer: AsData::from_data(d.field_at(4, "bearer")?)?,
            keys: AsData::from_data(d.field_at(5, "keys")?)?,
            sign: AsData::from_data(d.field_at(6, "sign")?)?,
            inside: AsData::from_data(d.field_at(7, "inside")?)?,
        })
    }
}

impl AsData for crate::kernel::HttpCallRun {
    fn to_data(&self) -> Data {
        Data::Record(
            vec![
                ("number", self.number.to_data()),
                ("key", self.key.to_data()),
                ("args", self.args.to_data()),
                ("attempt", self.attempt.to_data()),
                ("tries", self.tries.to_data()),
                ("began", self.began.to_data()),
                ("sleeps", self.sleeps.to_data()),
                ("journal", self.journal.to_data()),
                ("end", self.end.to_data()),
            ],
        )
    }
    fn from_data(d: &Data) -> Option<Self> {
        if !matches!(d, Data::Record(_)) {
            return None;
        }
        Some(crate::kernel::HttpCallRun {
            number: AsData::from_data(d.field_at(0, "number")?)?,
            key: AsData::from_data(d.field_at(1, "key")?)?,
            args: AsData::from_data(d.field_at(2, "args")?)?,
            attempt: AsData::from_data(d.field_at(3, "attempt")?)?,
            tries: AsData::from_data(d.field_at(4, "tries")?)?,
            began: AsData::from_data(d.field_at(5, "began")?)?,
            sleeps: AsData::from_data(d.field_at(6, "sleeps")?)?,
            journal: AsData::from_data(d.field_at(7, "journal")?)?,
            end: AsData::from_data(d.field_at(8, "end")?)?,
        })
    }
}

impl AsData for crate::units::Eur {
    fn to_data(&self) -> Data {
        Data::Text(format!("{}EUR", rt::decimal::text(self.0, 2)))
    }
    fn from_data(d: &Data) -> Option<Self> {
        if let Data::Text(t) = d {
            rt::decimal::read(t.strip_suffix("EUR")?, 2).map(Self)
        } else {
            None
        }
    }
}

/// What the app stores of a world: each state by its key.
fn world_data(w: &World) -> Data {
    Data::Record(
        vec![
            ("Order", w.order.to_data()),
            ("goods", w.goods.to_data()),
            ("cards", w.cards.to_data()),
            ("payments", w.payments.to_data()),
            ("keys", w.keys.to_data()),
        ],
    )
}

/// `w` with what the app stores from data, when every state is of its Rust type (claims are checked apart).
fn data_world(_w: World, d: &Data) -> Option<World> {
    Some(World {
        order: AsData::from_data(d.field("Order")?)?,
        goods: AsData::from_data(d.field("goods")?)?,
        cards: AsData::from_data(d.field("cards")?)?,
        payments: AsData::from_data(d.field("payments")?)?,
        keys: AsData::from_data(d.field("keys")?)?,
    })
}

/// The app `apps.rust.ShopRust`: what its libraries' runtimes read.
pub static APP: App<Machine> = App {
    name: "ShopRust",
    executable: "shop",
    variables: "SHOP",
    qualified: "apps.rust.ShopRust",
    module: "apps.rust",
    target: Some("rust"),
    shape: Some("http"),
    notes: &[
        Note {
            library: "cli",
            name: "bin",
            args: &[
                NoteArg {
                    param: "name",
                    value: NoteValue::Text("shop"),
                },
            ],
        },
        Note {
            library: "cli",
            name: "store",
            args: &[
                NoteArg {
                    param: "at",
                    value: NoteValue::Variant(
                        "file",
                        &[
                            NoteArg {
                                param: "path",
                                value: NoteValue::Text(".shop.json"),
                            },
                        ],
                    ),
                },
            ],
        },
    ],
    params: &[
        AppParam {
            name: "rules",
            decls: &[
                Decl::Rule(0),
                Decl::Rule(1),
                Decl::Rule(2),
                Decl::Rule(3),
                Decl::Rule(4),
                Decl::Rule(5),
                Decl::Rule(7),
            ],
        },
        AppParam {
            name: "queries",
            decls: &[Decl::Fn(0), Decl::Fn(1), Decl::Fn(2), Decl::Fn(3)],
        },
        AppParam {
            name: "callers",
            decls: &[Decl::Fn(4)],
        },
    ],
    rules: &[
        Rule {
            name: "invite",
            qualified: "shop.invite",
            why: Some(
                "a customer with money on a card, and the key that says who they are",
            ),
            params: &[
                Param {
                    name: "money",
                    ty: &TY_DECIMAL_2_WITH_UNIT_WHERE4,
                    has_default: true,
                },
            ],
            result: &TY_ID_USER,
            triggers: &[
                Note {
                    library: "cli",
                    name: "cli",
                    args: &[
                        NoteArg {
                            param: "command",
                            value: NoteValue::Text("invite"),
                        },
                    ],
                },
            ],
            uses: &["cards[Id.fresh()].write", "keys.write", "random.read", "out.write"],
            writes: true,
            call: call_invite_0,
        },
        Rule {
            name: "supply",
            qualified: "shop.supply",
            why: Some("more of a good, or a new one"),
            params: &[
                Param {
                    name: "sku",
                    ty: &TY_SKU,
                    has_default: false,
                },
                Param {
                    name: "name",
                    ty: &TY_TEXT_OF_1_TO_80,
                    has_default: false,
                },
                Param {
                    name: "price",
                    ty: &TY_DECIMAL_2_WITH_UNIT_WHERE5,
                    has_default: false,
                },
                Param {
                    name: "count",
                    ty: &TY_RANGE_1_1000,
                    has_default: false,
                },
            ],
            result: &TY_UNIT,
            triggers: &[
                Note {
                    library: "cli",
                    name: "cli",
                    args: &[
                        NoteArg {
                            param: "command",
                            value: NoteValue::Text("supply"),
                        },
                    ],
                },
            ],
            uses: &["goods[sku].write"],
            writes: true,
            call: call_supply_1,
        },
        Rule {
            name: "place",
            qualified: "shop.place",
            why: Some(
                "the goods are taken from the shelf at once, and wait fifteen minutes for the money",
            ),
            params: &[
                Param {
                    name: "by",
                    ty: &TY_ID_USER,
                    has_default: false,
                },
                Param {
                    name: "lines",
                    ty: &TY_LIST_LINE_WHERE6,
                    has_default: false,
                },
                Param {
                    name: "note",
                    ty: &TY_OPTION_TEXT_OF_1_TO_200,
                    has_default: true,
                },
            ],
            result: &TY_ORDER,
            triggers: &[
                Note {
                    library: "http",
                    name: "http.post",
                    args: &[
                        NoteArg {
                            param: "path",
                            value: NoteValue::Text("/orders"),
                        },
                    ],
                },
            ],
            uses: &[
                "goods.write",
                "Order[Id.fresh()].write",
                "clock.read",
                "random.read",
            ],
            writes: true,
            call: call_place_2,
        },
        Rule {
            name: "pay",
            qualified: "shop.pay",
            why: Some("the whole sum leaves the card, or nothing does"),
            params: &[
                Param {
                    name: "by",
                    ty: &TY_ID_USER,
                    has_default: false,
                },
                Param {
                    name: "id",
                    ty: &TY_ID_ORDER,
                    has_default: false,
                },
            ],
            result: &TY_ORDER,
            triggers: &[
                Note {
                    library: "http",
                    name: "http.post",
                    args: &[
                        NoteArg {
                            param: "path",
                            value: NoteValue::Text("/orders/{id}/pay"),
                        },
                    ],
                },
            ],
            uses: &[
                "Order[id].write",
                "cards[by].write",
                "payments.write",
                "clock.read",
            ],
            writes: true,
            call: call_pay_3,
        },
        Rule {
            name: "cancel",
            qualified: "shop.cancel",
            why: Some(
                "an order that is not paid can be given up, and its goods are for sale again",
            ),
            params: &[
                Param {
                    name: "by",
                    ty: &TY_ID_USER,
                    has_default: false,
                },
                Param {
                    name: "id",
                    ty: &TY_ID_ORDER,
                    has_default: false,
                },
            ],
            result: &TY_UNIT,
            triggers: &[
                Note {
                    library: "http",
                    name: "http.delete",
                    args: &[
                        NoteArg {
                            param: "path",
                            value: NoteValue::Text("/orders/{id}"),
                        },
                    ],
                },
            ],
            uses: &["Order[id].write", "goods.write"],
            writes: true,
            call: call_cancel_4,
        },
        Rule {
            name: "expire",
            qualified: "shop.expire",
            why: Some("goods that nobody pays for are for sale again"),
            params: &[],
            result: &TY_UNIT,
            triggers: &[],
            uses: &["Order.write", "goods.write", "clock.read"],
            writes: true,
            call: call_expire_5,
        },
        Rule {
            name: "back_on_the_shelf",
            qualified: "shop.back_on_the_shelf",
            why: None,
            params: &[
                Param {
                    name: "lines",
                    ty: &TY_LIST_LINE,
                    has_default: false,
                },
            ],
            result: &TY_UNIT,
            triggers: &[],
            uses: &["goods.write"],
            writes: true,
            call: call_back_on_the_shelf_6,
        },
        Rule {
            name: "remark",
            qualified: "shop.remark",
            why: Some("a word to whoever packs it, or none"),
            params: &[
                Param {
                    name: "by",
                    ty: &TY_ID_USER,
                    has_default: false,
                },
                Param {
                    name: "id",
                    ty: &TY_ID_ORDER,
                    has_default: false,
                },
                Param {
                    name: "note",
                    ty: &TY_OPTION_TEXT_OF_1_TO_200,
                    has_default: false,
                },
            ],
            result: &TY_UNIT,
            triggers: &[
                Note {
                    library: "http",
                    name: "http.put",
                    args: &[
                        NoteArg {
                            param: "path",
                            value: NoteValue::Text("/orders/{id}/note"),
                        },
                    ],
                },
            ],
            uses: &["Order[id].write"],
            writes: true,
            call: call_remark_7,
        },
        Rule {
            name: "shop_order_life_moved",
            qualified: "kernel.shop_order_life_moved",
            why: None,
            params: &[
                Param {
                    name: "at",
                    ty: &TY_ID_ORDER,
                    has_default: false,
                },
                Param {
                    name: "from",
                    ty: &TY_INT,
                    has_default: false,
                },
                Param {
                    name: "to",
                    ty: &TY_INT,
                    has_default: false,
                },
                Param {
                    name: "via",
                    ty: &TY_INT,
                    has_default: false,
                },
            ],
            result: &TY_UNIT,
            triggers: &[],
            uses: &[],
            writes: false,
            call: call_shop_order_life_moved_8,
        },
        Rule {
            name: "shop_order_life_changed",
            qualified: "kernel.shop_order_life_changed",
            why: None,
            params: &[
                Param {
                    name: "before",
                    ty: &TY_MAP_ID_ORDER_INT,
                    has_default: false,
                },
                Param {
                    name: "after",
                    ty: &TY_MAP_ID_ORDER_INT,
                    has_default: false,
                },
                Param {
                    name: "via",
                    ty: &TY_INT,
                    has_default: false,
                },
            ],
            result: &TY_UNIT,
            triggers: &[],
            uses: &[],
            writes: false,
            call: call_shop_order_life_changed_9,
        },
    ],
    fns: &[
        Func {
            name: "shelf",
            qualified: "shop.shelf",
            why: Some("what is on the shelf, for everybody"),
            params: &[
                Param {
                    name: "under",
                    ty: &TY_OPTION_DECIMAL_2_WITH_UNIT,
                    has_default: true,
                },
            ],
            result: &TY_LIST_GOOD,
            triggers: &[
                Note {
                    library: "http",
                    name: "http.get",
                    args: &[
                        NoteArg {
                            param: "path",
                            value: NoteValue::Text("/goods"),
                        },
                    ],
                },
            ],
            call: fn_shelf_0,
        },
        Func {
            name: "order",
            qualified: "shop.order",
            why: None,
            params: &[
                Param {
                    name: "by",
                    ty: &TY_ID_USER,
                    has_default: false,
                },
                Param {
                    name: "id",
                    ty: &TY_ID_ORDER,
                    has_default: false,
                },
            ],
            result: &TY_ORDER,
            triggers: &[
                Note {
                    library: "http",
                    name: "http.get",
                    args: &[
                        NoteArg {
                            param: "path",
                            value: NoteValue::Text("/orders/{id}"),
                        },
                    ],
                },
            ],
            call: fn_order_1,
        },
        Func {
            name: "mine",
            qualified: "shop.mine",
            why: Some("the newest last; `status` may stand several times"),
            params: &[
                Param {
                    name: "by",
                    ty: &TY_ID_USER,
                    has_default: false,
                },
                Param {
                    name: "status",
                    ty: &TY_SET_STATUS,
                    has_default: true,
                },
            ],
            result: &TY_LIST_ORDER,
            triggers: &[
                Note {
                    library: "http",
                    name: "http.get",
                    args: &[
                        NoteArg {
                            param: "path",
                            value: NoteValue::Text("/orders"),
                        },
                    ],
                },
            ],
            call: fn_mine_2,
        },
        Func {
            name: "card",
            qualified: "shop.card",
            why: None,
            params: &[
                Param {
                    name: "by",
                    ty: &TY_ID_USER,
                    has_default: false,
                },
            ],
            result: &TY_DECIMAL_2_WITH_UNIT,
            triggers: &[
                Note {
                    library: "http",
                    name: "http.get",
                    args: &[
                        NoteArg {
                            param: "path",
                            value: NoteValue::Text("/card"),
                        },
                    ],
                },
            ],
            call: fn_card_3,
        },
        Func {
            name: "who",
            qualified: "shop.who",
            why: Some("whoever holds a key is its customer"),
            params: &[
                Param {
                    name: "key",
                    ty: &TY_TEXT,
                    has_default: false,
                },
            ],
            result: &TY_OPTION_ID_USER,
            triggers: &[
                Note {
                    library: "http",
                    name: "http.bearer",
                    args: &[],
                },
                Note {
                    library: "http",
                    name: "http.cookie",
                    args: &[
                        NoteArg {
                            param: "name",
                            value: NoteValue::Text("shop"),
                        },
                    ],
                },
            ],
            call: fn_who_4,
        },
    ],
    externs: &[],
    states: &[
        State {
            key: "Order",
            qualified: "shop.Order",
            ty: &TY_MAP_ID_ORDER_ORDER,
        },
        State {
            key: "goods",
            qualified: "shop.goods",
            ty: &TY_MAP_SKU_GOOD,
        },
        State {
            key: "cards",
            qualified: "shop.cards",
            ty: &TY_MAP_ID_USER_DECIMAL_2_WITH_UNIT_WHERE3,
        },
        State {
            key: "payments",
            qualified: "shop.payments",
            ty: &TY_LIST_PAYMENT,
        },
        State {
            key: "keys",
            qualified: "shop.keys",
            ty: &TY_MAP_TEXT_ID_USER,
        },
    ],
    hidden: Hidden {
        world: true,
        calls: &[
            ("shop.mine", &["reply"]),
            ("shop.order", &["reply"]),
            ("shop.pay", &["reply"]),
            ("shop.place", &["note", "reply"]),
            ("shop.remark", &["note"]),
            ("shop.who", &["reply"]),
        ],
    },
    wanted: &[
        ("shop.invite", &[("money", "Money[EUR], such as 2.50EUR")]),
        (
            "shop.supply",
            &[
                ("sku", "Sku"),
                ("name", "Text[1..=80]"),
                ("price", "Money[EUR], such as 2.50EUR"),
                ("count", "Int: 1 to 1000"),
            ],
        ),
    ],
    reads: &[
        Read {
            library: "cli",
            handler: "out",
            op: "text",
            read: |m| Ok(crate::machine::out_text(m)?.to_data()),
        },
    ],
    sentence: sentence,
    answers: Some(&ANSWERS),
    world_data,
    data_world,
};

/// What the program has for whoever is refused so.
fn sentence(f: &Failure) -> Option<String> {
    let said = match f.name {
        "Declined" => {
            crate::shop::declined_cause(f.datum::<crate::units::Eur>(0)?.clone())
        }
        _ => return None,
    };
    said.ok().filter(|said| !said.is_empty())
}

impl AsData for crate::kernel::Entry {
    fn to_data(&self) -> Data {
        match self {
            crate::kernel::Entry::Since { at } => {
                Data::Variant("", vec![("began", at.to_data())])
            }
            _ => Data::Opaque,
        }
    }
    fn from_data(d: &Data) -> Option<Self> {
        let Data::Variant(site, of) = d else { return None };
        let [(kind, value)] = of.as_slice() else { return None };
        match (*site, *kind) {
            ("", "began") => {
                AsData::from_data(value).map(|at| crate::kernel::Entry::Since { at })
            }
            _ => None,
        }
    }
}

/// The steps that a store can have, each by its place in the program.
static JOURNAL: rt::data::Journal = rt::data::Journal {
    sites: &[],
    errors: &[],
};

/// What the store keeps for what waits: each state of the module `kernel` by its name.
fn kernel_data(m: &Machine) -> Data {
    Data::Record(
        vec![
            ("now", m.kernel.now.to_data()),
            ("counters", m.kernel.counters.to_data()),
            ("queue", m.kernel.queue.to_data()),
            ("dead", m.kernel.dead.to_data()),
            ("http_call_runs", m.kernel.http_call_runs.to_data()),
            ("due_next", m.kernel.due_next.to_data()),
        ],
    )
}

/// `m` with those states from data, when every one is of its Rust type (claims are checked apart).
fn data_kernel(m: &mut Machine, d: &Data) -> Option<()> {
    m.kernel = crate::machine::Kernel {
        now: AsData::from_data(d.field("now")?)?,
        counters: AsData::from_data(d.field("counters")?)?,
        queue: AsData::from_data(d.field("queue")?)?,
        dead: AsData::from_data(d.field("dead")?)?,
        http_call_runs: AsData::from_data(d.field("http_call_runs")?)?,
        due_next: AsData::from_data(d.field("due_next")?)?,
        awake: BTreeMap::new(),
    };
    crate::kernel::index(m).ok()
}

/// What waits and what falls due, and what the store keeps of it.
pub static WAITS: rt::live::Waits<Machine> = rt::live::Waits {
    live: Some(rt::live::Live::of()),
    falls: true,
    tasks: &[
        rt::live::Task {
            qualified: "http.call",
            body: "62b16581c263ee65",
            runs: "http_call_runs",
        },
    ],
    states: &[
        State {
            key: "now",
            qualified: "kernel.now",
            ty: &TY_TIME,
        },
        State {
            key: "counters",
            qualified: "kernel.counters",
            ty: &TY_COUNTERS,
        },
        State {
            key: "queue",
            qualified: "kernel.queue",
            ty: &TY_LIST_QUEUED,
        },
        State {
            key: "dead",
            qualified: "kernel.dead",
            ty: &TY_LIST_DEAD,
        },
        State {
            key: "http_call_runs",
            qualified: "kernel.http_call_runs",
            ty: &TY_MAP_INT_HTTP_CALL_RUN,
        },
        State {
            key: "due_next",
            qualified: "kernel.due_next",
            ty: &TY_MAP_TEXT_TIME,
        },
    ],
    kernel_data,
    data_kernel,
    kept: &[
        rt::live::Kept {
            library: "cli",
            handler: "out",
            name: "sent",
            take: |m| std::mem::take(&mut m.handlers.out.sent).to_data(),
        },
    ],
    asks: &[],
    calls: None,
};

/// What somebody outside can be told of the app.
pub static ANSWERS: Answers = Answers {
    errors: &[
        ErrorInfo {
            name: "Declined",
            status: Some(402),
            fields: &[("missing", &TY_DECIMAL_2_WITH_UNIT)],
            schema: "{\"type\":\"object\",\"properties\":{\"missing\":{\"type\":\"string\",\"pattern\":\"^-?[0-9]+\\\\.[0-9]{2}EUR$\"}},\"required\":[\"missing\"],\"additionalProperties\":false}",
            says: true,
            data: |f| Some(vec![f.datum::<crate::units::Eur>(0)?.to_data()]),
        },
        ErrorInfo {
            name: "Short",
            status: None,
            fields: &[("sku", &TY_SKU), ("left", &TY_INT)],
            schema: "{\"type\":\"object\",\"properties\":{\"sku\":{\"type\":\"string\",\"minLength\":1,\"maxLength\":20},\"left\":{\"type\":\"integer\"}},\"required\":[\"sku\",\"left\"],\"additionalProperties\":false}",
            says: false,
            data: |f| Some(
                vec![f.datum::<String>(0)?.to_data(), f.datum::<Int>(1)?.to_data()],
            ),
        },
    ],
    calls: &[
        Asked {
            qualified: "shop.cancel",
            fails: &["Closed", "IllegalMove", "Missing", "NotFound"],
            params: &["{\"type\":\"integer\"}", "{\"type\":\"integer\"}"],
            result: "{\"type\":\"null\"}",
        },
        Asked {
            qualified: "shop.card",
            fails: &["Missing"],
            params: &["{\"type\":\"integer\"}"],
            result: "{\"type\":\"string\",\"pattern\":\"^-?[0-9]+\\\\.[0-9]{2}EUR$\"}",
        },
        Asked {
            qualified: "shop.expire",
            fails: &["IllegalMove", "Missing"],
            params: &[],
            result: "{\"type\":\"null\"}",
        },
        Asked {
            qualified: "shop.invite",
            fails: &[],
            params: &[
                "{\"type\":\"string\",\"pattern\":\"^-?[0-9]+\\\\.[0-9]{2}EUR$\",\"description\":\"self >= 0EUR\"}",
            ],
            result: "{\"type\":\"integer\"}",
        },
        Asked {
            qualified: "shop.mine",
            fails: &[],
            params: &[
                "{\"type\":\"integer\"}",
                "{\"type\":\"array\",\"items\":{\"$ref\":\"#/components/schemas/Status\"},\"uniqueItems\":true}",
            ],
            result: "{\"type\":\"array\",\"items\":{\"$ref\":\"#/components/schemas/Order\"}}",
        },
        Asked {
            qualified: "shop.order",
            fails: &["Missing", "NotFound"],
            params: &["{\"type\":\"integer\"}", "{\"type\":\"integer\"}"],
            result: "{\"$ref\":\"#/components/schemas/Order\"}",
        },
        Asked {
            qualified: "shop.pay",
            fails: &["Closed", "Declined", "IllegalMove", "Missing", "NotFound"],
            params: &["{\"type\":\"integer\"}", "{\"type\":\"integer\"}"],
            result: "{\"$ref\":\"#/components/schemas/Order\"}",
        },
        Asked {
            qualified: "shop.place",
            fails: &["IllegalMove", "Missing", "NoSuchGood", "Short", "Twice"],
            params: &[
                "{\"type\":\"integer\"}",
                "{\"type\":\"array\",\"items\":{\"$ref\":\"#/components/schemas/Line\"},\"description\":\"1 <= self.size <= 10\"}",
                "{\"anyOf\":[{\"type\":\"string\",\"minLength\":1,\"maxLength\":200},{\"type\":\"null\"}]}",
            ],
            result: "{\"$ref\":\"#/components/schemas/Order\"}",
        },
        Asked {
            qualified: "shop.remark",
            fails: &["Missing", "NotFound"],
            params: &[
                "{\"type\":\"integer\"}",
                "{\"type\":\"integer\"}",
                "{\"anyOf\":[{\"type\":\"string\",\"minLength\":1,\"maxLength\":200},{\"type\":\"null\"}]}",
            ],
            result: "{\"type\":\"null\"}",
        },
        Asked {
            qualified: "shop.shelf",
            fails: &[],
            params: &[
                "{\"anyOf\":[{\"type\":\"string\",\"pattern\":\"^-?[0-9]+\\\\.[0-9]{2}EUR$\"},{\"type\":\"null\"}]}",
            ],
            result: "{\"type\":\"array\",\"items\":{\"$ref\":\"#/components/schemas/Good\"}}",
        },
        Asked {
            qualified: "shop.supply",
            fails: &[],
            params: &[
                "{\"type\":\"string\",\"minLength\":1,\"maxLength\":20}",
                "{\"type\":\"string\",\"minLength\":1,\"maxLength\":80}",
                "{\"type\":\"string\",\"pattern\":\"^-?[0-9]+\\\\.[0-9]{2}EUR$\",\"description\":\"self > 0EUR\"}",
                "{\"type\":\"integer\",\"minimum\":1,\"maximum\":1000}",
            ],
            result: "{\"type\":\"null\"}",
        },
        Asked {
            qualified: "shop.who",
            fails: &[],
            params: &["{\"type\":\"string\"}"],
            result: "{\"anyOf\":[{\"type\":\"integer\"},{\"type\":\"null\"}]}",
        },
    ],
    schemas: "{\"Line\":{\"type\":\"object\",\"properties\":{\"sku\":{\"type\":\"string\",\"minLength\":1,\"maxLength\":20},\"count\":{\"type\":\"integer\",\"minimum\":1,\"maximum\":99}},\"required\":[\"sku\",\"count\"],\"additionalProperties\":false},\"Order\":{\"type\":\"object\",\"properties\":{\"id\":{\"type\":\"integer\"},\"owner\":{\"type\":\"integer\"},\"lines\":{\"type\":\"array\",\"items\":{\"$ref\":\"#/components/schemas/Line\"}},\"total\":{\"type\":\"string\",\"pattern\":\"^-?[0-9]+\\\\.[0-9]{2}EUR$\"},\"until\":{\"type\":\"string\",\"pattern\":\"^-?[0-9]+$\",\"description\":\"a time in nanoseconds\"},\"status\":{\"$ref\":\"#/components/schemas/Status\"},\"note\":{\"anyOf\":[{\"type\":\"string\",\"minLength\":1,\"maxLength\":200},{\"type\":\"null\"}]}},\"required\":[\"id\",\"owner\",\"lines\",\"total\",\"until\",\"status\"],\"additionalProperties\":false},\"Status\":{\"type\":\"string\",\"enum\":[\"Open\",\"Paid\",\"Cancelled\",\"Expired\"]},\"Good\":{\"type\":\"object\",\"properties\":{\"sku\":{\"type\":\"string\",\"minLength\":1,\"maxLength\":20},\"name\":{\"type\":\"string\",\"minLength\":1,\"maxLength\":80},\"price\":{\"type\":\"string\",\"pattern\":\"^-?[0-9]+\\\\.[0-9]{2}EUR$\",\"description\":\"self > 0EUR\"},\"stock\":{\"type\":\"integer\",\"description\":\"self >= 0\"}},\"required\":[\"sku\",\"name\",\"price\",\"stock\"],\"additionalProperties\":false}}",
};

/// `Money[EUR] where self >= 0EUR`.
pub static TY_DECIMAL_2_WITH_UNIT_WHERE4: Ty = Ty {
    name: "Money[EUR] where self >= 0EUR",
    wanted: "Money[EUR] where self >= 0EUR",
    shape: Shape::Text,
    range: None,
    admits: |d| rt::data::admits::<
        crate::units::Eur,
    >(d, |v| crate::conform::decimal_2_with_unit_where4(v).unwrap_or(false)),
};

/// `Id[User]`.
pub static TY_ID_USER: Ty = Ty {
    name: "Id[User]",
    wanted: "Id[User]",
    shape: Shape::Int,
    range: None,
    admits: |d| rt::data::admits::<Id>(d, |_| true),
};

/// `Sku`.
pub static TY_SKU: Ty = Ty {
    name: "Sku",
    wanted: "Text[1..=20]",
    shape: Shape::Text,
    range: None,
    admits: |d| rt::data::admits::<
        String,
    >(d, |v| crate::conform::sku(v).unwrap_or(false)),
};

/// `Text[1..=80]`.
pub static TY_TEXT_OF_1_TO_80: Ty = Ty {
    name: "Text[1..=80]",
    wanted: "Text[1..=80]",
    shape: Shape::Text,
    range: None,
    admits: |d| rt::data::admits::<
        String,
    >(d, |v| crate::conform::text_of_1_to_80(v).unwrap_or(false)),
};

/// `Money[EUR] where self > 0EUR`.
pub static TY_DECIMAL_2_WITH_UNIT_WHERE5: Ty = Ty {
    name: "Money[EUR] where self > 0EUR",
    wanted: "Money[EUR] where self > 0EUR",
    shape: Shape::Text,
    range: None,
    admits: |d| rt::data::admits::<
        crate::units::Eur,
    >(d, |v| crate::conform::decimal_2_with_unit_where5(v).unwrap_or(false)),
};

/// `1..=1000`.
pub static TY_RANGE_1_1000: Ty = Ty {
    name: "1..=1000",
    wanted: "1..=1000",
    shape: Shape::Int,
    range: Some((1, 1000)),
    admits: |d| rt::data::admits::<
        Int,
    >(d, |v| crate::conform::range_1_1000(v).unwrap_or(false)),
};

/// `()`.
pub static TY_UNIT: Ty = Ty {
    name: "()",
    wanted: "()",
    shape: Shape::Unit,
    range: None,
    admits: |d| rt::data::admits::<()>(d, |_| true),
};

/// `List[Line] where 1 <= self.size <= 10`.
pub static TY_LIST_LINE_WHERE6: Ty = Ty {
    name: "List[Line] where 1 <= self.size <= 10",
    wanted: "List[Line] where 1 <= self.size <= 10",
    shape: Shape::List(&TY_LINE),
    range: None,
    admits: |d| rt::data::admits::<
        Vec<crate::shop::Line>,
    >(d, |v| crate::conform::list_line_where6(v).unwrap_or(false)),
};

/// `Line`.
pub static TY_LINE: Ty = Ty {
    name: "Line",
    wanted: "Line",
    shape: Shape::Record(&[("sku", &TY_SKU), ("count", &TY_RANGE_1_99)]),
    range: None,
    admits: |d| rt::data::admits::<crate::shop::Line>(d, |_| true),
};

/// `1..=99`.
pub static TY_RANGE_1_99: Ty = Ty {
    name: "1..=99",
    wanted: "1..=99",
    shape: Shape::Int,
    range: Some((1, 99)),
    admits: |d| rt::data::admits::<
        Int,
    >(d, |v| crate::conform::range_1_99(v).unwrap_or(false)),
};

/// `Option[Text[1..=200]]`.
pub static TY_OPTION_TEXT_OF_1_TO_200: Ty = Ty {
    name: "Option[Text[1..=200]]",
    wanted: "Option[Text[1..=200]]",
    shape: Shape::Option(&TY_TEXT_OF_1_TO_200),
    range: None,
    admits: |d| rt::data::admits::<
        Opt<String>,
    >(d, |v| crate::conform::option_text_of_1_to_200(v).unwrap_or(false)),
};

/// `Text[1..=200]`.
pub static TY_TEXT_OF_1_TO_200: Ty = Ty {
    name: "Text[1..=200]",
    wanted: "Text[1..=200]",
    shape: Shape::Text,
    range: None,
    admits: |d| rt::data::admits::<
        String,
    >(d, |v| crate::conform::text_of_1_to_200(v).unwrap_or(false)),
};

/// `Order`.
pub static TY_ORDER: Ty = Ty {
    name: "Order",
    wanted: "Order",
    shape: Shape::Record(
        &[
            ("id", &TY_ID_ORDER),
            ("owner", &TY_ID_USER),
            ("lines", &TY_LIST_LINE),
            ("total", &TY_DECIMAL_2_WITH_UNIT),
            ("until", &TY_TIME),
            ("status", &TY_STATUS),
            ("note", &TY_OPTION_TEXT_OF_1_TO_200),
        ],
    ),
    range: None,
    admits: |d| rt::data::admits::<crate::shop::Order>(d, |_| true),
};

/// `Id[Order]`.
pub static TY_ID_ORDER: Ty = Ty {
    name: "Id[Order]",
    wanted: "Id[Order]",
    shape: Shape::Int,
    range: None,
    admits: |d| rt::data::admits::<Id>(d, |_| true),
};

/// `List[Line]`.
pub static TY_LIST_LINE: Ty = Ty {
    name: "List[Line]",
    wanted: "List[Line]",
    shape: Shape::List(&TY_LINE),
    range: None,
    admits: |d| rt::data::admits::<Vec<crate::shop::Line>>(d, |_| true),
};

/// `Money[EUR]`.
pub static TY_DECIMAL_2_WITH_UNIT: Ty = Ty {
    name: "Money[EUR]",
    wanted: "Money[EUR]",
    shape: Shape::Text,
    range: None,
    admits: |d| rt::data::admits::<crate::units::Eur>(d, |_| true),
};

/// `Time`.
pub static TY_TIME: Ty = Ty {
    name: "Time",
    wanted: "Time",
    shape: Shape::Time(|word| Time::read(word).map(|t| t.to_data())),
    range: None,
    admits: |d| rt::data::admits::<Time>(d, |_| true),
};

/// `Status`.
pub static TY_STATUS: Ty = Ty {
    name: "Status",
    wanted: "Open | Paid | Cancelled | Expired",
    shape: Shape::Sum(
        &[("Open", &[]), ("Paid", &[]), ("Cancelled", &[]), ("Expired", &[])],
    ),
    range: None,
    admits: |d| rt::data::admits::<crate::shop::Status>(d, |_| true),
};

/// `Int`.
pub static TY_INT: Ty = Ty {
    name: "Int",
    wanted: "Int",
    shape: Shape::Int,
    range: None,
    admits: |d| rt::data::admits::<Int>(d, |_| true),
};

/// `Map[Id[Order], Int]`.
pub static TY_MAP_ID_ORDER_INT: Ty = Ty {
    name: "Map[Id[Order], Int]",
    wanted: "Map[Id[Order], Int]",
    shape: Shape::Map(&TY_ID_ORDER, &TY_INT),
    range: None,
    admits: |d| rt::data::admits::<BTreeMap<Id, Int>>(d, |_| true),
};

/// `Option[Money[EUR]]`.
pub static TY_OPTION_DECIMAL_2_WITH_UNIT: Ty = Ty {
    name: "Option[Money[EUR]]",
    wanted: "Option[Money[EUR]]",
    shape: Shape::Option(&TY_DECIMAL_2_WITH_UNIT),
    range: None,
    admits: |d| rt::data::admits::<Opt<crate::units::Eur>>(d, |_| true),
};

/// `List[Good]`.
pub static TY_LIST_GOOD: Ty = Ty {
    name: "List[Good]",
    wanted: "List[Good]",
    shape: Shape::List(&TY_GOOD),
    range: None,
    admits: |d| rt::data::admits::<Vec<crate::shop::Good>>(d, |_| true),
};

/// `Good`.
pub static TY_GOOD: Ty = Ty {
    name: "Good",
    wanted: "Good",
    shape: Shape::Record(
        &[
            ("sku", &TY_SKU),
            ("name", &TY_TEXT_OF_1_TO_80),
            ("price", &TY_DECIMAL_2_WITH_UNIT_WHERE0),
            ("stock", &TY_INT_WHERE1),
        ],
    ),
    range: None,
    admits: |d| rt::data::admits::<crate::shop::Good>(d, |_| true),
};

/// `Money[EUR] where self > 0EUR`.
pub static TY_DECIMAL_2_WITH_UNIT_WHERE0: Ty = Ty {
    name: "Money[EUR] where self > 0EUR",
    wanted: "Money[EUR] where self > 0EUR",
    shape: Shape::Text,
    range: None,
    admits: |d| rt::data::admits::<
        crate::units::Eur,
    >(d, |v| crate::conform::decimal_2_with_unit_where0(v).unwrap_or(false)),
};

/// `Int where self >= 0`.
pub static TY_INT_WHERE1: Ty = Ty {
    name: "Int where self >= 0",
    wanted: "Int where self >= 0",
    shape: Shape::Int,
    range: None,
    admits: |d| rt::data::admits::<
        Int,
    >(d, |v| crate::conform::int_where1(v).unwrap_or(false)),
};

/// `Set[Status]`.
pub static TY_SET_STATUS: Ty = Ty {
    name: "Set[Status]",
    wanted: "Set[Open | Paid | Cancelled | Expired]",
    shape: Shape::Set(&TY_STATUS),
    range: None,
    admits: |d| rt::data::admits::<BTreeSet<crate::shop::Status>>(d, |_| true),
};

/// `List[Order]`.
pub static TY_LIST_ORDER: Ty = Ty {
    name: "List[Order]",
    wanted: "List[Order]",
    shape: Shape::List(&TY_ORDER),
    range: None,
    admits: |d| rt::data::admits::<Vec<crate::shop::Order>>(d, |_| true),
};

/// `Text`.
pub static TY_TEXT: Ty = Ty {
    name: "Text",
    wanted: "Text",
    shape: Shape::Text,
    range: None,
    admits: |d| rt::data::admits::<String>(d, |_| true),
};

/// `Option[Id[User]]`.
pub static TY_OPTION_ID_USER: Ty = Ty {
    name: "Option[Id[User]]",
    wanted: "Option[Id[User]]",
    shape: Shape::Option(&TY_ID_USER),
    range: None,
    admits: |d| rt::data::admits::<Opt<Id>>(d, |_| true),
};

/// `Map[Id[Order], Order]`.
pub static TY_MAP_ID_ORDER_ORDER: Ty = Ty {
    name: "Map[Id[Order], Order]",
    wanted: "Map[Id[Order], Order]",
    shape: Shape::Map(&TY_ID_ORDER, &TY_ORDER),
    range: None,
    admits: |d| rt::data::admits::<BTreeMap<Id, crate::shop::Order>>(d, |_| true),
};

/// `Map[Sku, Good]`.
pub static TY_MAP_SKU_GOOD: Ty = Ty {
    name: "Map[Sku, Good]",
    wanted: "Map[Text[1..=20], Good]",
    shape: Shape::Map(&TY_SKU, &TY_GOOD),
    range: None,
    admits: |d| rt::data::admits::<
        BTreeMap<String, crate::shop::Good>,
    >(d, |v| crate::conform::map_sku_good(v).unwrap_or(false)),
};

/// `Map[Id[User], Money[EUR] where self >= 0EUR]`.
pub static TY_MAP_ID_USER_DECIMAL_2_WITH_UNIT_WHERE3: Ty = Ty {
    name: "Map[Id[User], Money[EUR] where self >= 0EUR]",
    wanted: "Map[Id[User], Money[EUR] where self >= 0EUR]",
    shape: Shape::Map(&TY_ID_USER, &TY_DECIMAL_2_WITH_UNIT_WHERE3),
    range: None,
    admits: |d| rt::data::admits::<
        BTreeMap<Id, crate::units::Eur>,
    >(d, |v| crate::conform::map_id_user_decimal_2_with_unit_where3(v).unwrap_or(false)),
};

/// `Money[EUR] where self >= 0EUR`.
pub static TY_DECIMAL_2_WITH_UNIT_WHERE3: Ty = Ty {
    name: "Money[EUR] where self >= 0EUR",
    wanted: "Money[EUR] where self >= 0EUR",
    shape: Shape::Text,
    range: None,
    admits: |d| rt::data::admits::<
        crate::units::Eur,
    >(d, |v| crate::conform::decimal_2_with_unit_where3(v).unwrap_or(false)),
};

/// `List[Payment]`.
pub static TY_LIST_PAYMENT: Ty = Ty {
    name: "List[Payment]",
    wanted: "List[Payment]",
    shape: Shape::List(&TY_PAYMENT),
    range: None,
    admits: |d| rt::data::admits::<Vec<crate::shop::Payment>>(d, |_| true),
};

/// `Payment`.
pub static TY_PAYMENT: Ty = Ty {
    name: "Payment",
    wanted: "Payment",
    shape: Shape::Record(
        &[("order", &TY_ID_ORDER), ("amount", &TY_DECIMAL_2_WITH_UNIT)],
    ),
    range: None,
    admits: |d| rt::data::admits::<crate::shop::Payment>(d, |_| true),
};

/// `Map[Text, Id[User]]`.
pub static TY_MAP_TEXT_ID_USER: Ty = Ty {
    name: "Map[Text, Id[User]]",
    wanted: "Map[Text, Id[User]]",
    shape: Shape::Map(&TY_TEXT, &TY_ID_USER),
    range: None,
    admits: |d| rt::data::admits::<BTreeMap<String, Id>>(d, |_| true),
};

/// `Counters`.
pub static TY_COUNTERS: Ty = Ty {
    name: "Counters",
    wanted: "Counters",
    shape: Shape::Record(
        &[
            ("commits", &TY_INT),
            ("starts", &TY_INT),
            ("ids", &TY_INT),
            ("seed", &TY_INT),
            ("words", &TY_INT),
        ],
    ),
    range: None,
    admits: |d| rt::data::admits::<crate::kernel::Counters>(d, |_| true),
};

/// `List[Queued]`.
pub static TY_LIST_QUEUED: Ty = Ty {
    name: "List[Queued]",
    wanted: "List[Queued]",
    shape: Shape::List(&TY_QUEUED),
    range: None,
    admits: |d| rt::data::admits::<Vec<crate::kernel::Queued>>(d, |_| true),
};

/// `Queued`.
pub static TY_QUEUED: Ty = Ty {
    name: "Queued",
    wanted: "Queued",
    shape: Shape::Record(&[("commit", &TY_INT), ("item", &TY_ITEM)]),
    range: None,
    admits: |d| rt::data::admits::<crate::kernel::Queued>(d, |_| true),
};

/// `Item`.
pub static TY_ITEM: Ty = Ty {
    name: "Item",
    wanted: "",
    shape: Shape::Sum(&[]),
    range: None,
    admits: |d| rt::data::admits::<crate::kernel::Item>(d, |_| true),
};

/// `List[Dead]`.
pub static TY_LIST_DEAD: Ty = Ty {
    name: "List[Dead]",
    wanted: "List[Dead]",
    shape: Shape::List(&TY_DEAD),
    range: None,
    admits: |d| rt::data::admits::<Vec<crate::kernel::Dead>>(d, |_| true),
};

/// `Dead`.
pub static TY_DEAD: Ty = Ty {
    name: "Dead",
    wanted: "Dead",
    shape: Shape::Record(
        &[
            ("task", &TY_TEXT),
            ("key", &TY_TEXT),
            ("attempt", &TY_INT),
            ("error", &TY_TEXT),
            ("at", &TY_TIME),
        ],
    ),
    range: None,
    admits: |d| rt::data::admits::<crate::kernel::Dead>(d, |_| true),
};

/// `Map[Int, HttpCallRun]`.
pub static TY_MAP_INT_HTTP_CALL_RUN: Ty = Ty {
    name: "Map[Int, HttpCallRun]",
    wanted: "Map[Int, HttpCallRun]",
    shape: Shape::Map(&TY_INT, &TY_HTTP_CALL_RUN),
    range: None,
    admits: |d| rt::data::admits::<
        BTreeMap<Int, crate::kernel::HttpCallRun>,
    >(d, |_| true),
};

/// `HttpCallRun`.
pub static TY_HTTP_CALL_RUN: Ty = Ty {
    name: "HttpCallRun",
    wanted: "HttpCallRun",
    shape: Shape::Record(
        &[
            ("number", &TY_INT),
            ("key", &TY_INT),
            ("args", &TY_HTTP_CALL_ARGS),
            ("attempt", &TY_INT),
            ("tries", &TY_INT),
            ("began", &TY_OPTION_TIME),
            ("sleeps", &TY_OPTION_TIME),
            ("journal", &TY_UNCHECKED),
            ("end", &TY_HTTP_CALL_END),
        ],
    ),
    range: None,
    admits: |d| rt::data::admits::<crate::kernel::HttpCallRun>(d, |_| true),
};

/// `HttpCallArgs`.
pub static TY_HTTP_CALL_ARGS: Ty = Ty {
    name: "HttpCallArgs",
    wanted: "HttpCallArgs",
    shape: Shape::Record(
        &[
            ("url", &TY_URL),
            ("method", &TY_METHOD),
            ("body", &TY_TEXT),
            ("headers", &TY_MAP_TEXT_TEXT),
            ("bearer", &TY_OPTION_TOKEN),
            ("keys", &TY_MAP_TEXT_TOKEN),
            ("sign", &TY_OPTION_TEXT),
            ("inside", &TY_BOOL),
        ],
    ),
    range: None,
    admits: |d| rt::data::admits::<crate::kernel::HttpCallArgs>(d, |_| true),
};

/// `Url`.
pub static TY_URL: Ty = Ty {
    name: "Url",
    wanted: "Url",
    shape: Shape::Text,
    range: None,
    admits: |d| rt::data::admits::<Url>(d, |_| true),
};

/// `Method`.
pub static TY_METHOD: Ty = Ty {
    name: "Method",
    wanted: "Get | Post | Put | Patch | Delete",
    shape: Shape::Sum(
        &[("Get", &[]), ("Post", &[]), ("Put", &[]), ("Patch", &[]), ("Delete", &[])],
    ),
    range: None,
    admits: |d| rt::data::admits::<crate::http::Method>(d, |_| true),
};

/// `Map[Text, Text]`.
pub static TY_MAP_TEXT_TEXT: Ty = Ty {
    name: "Map[Text, Text]",
    wanted: "Map[Text, Text]",
    shape: Shape::Map(&TY_TEXT, &TY_TEXT),
    range: None,
    admits: |d| rt::data::admits::<BTreeMap<String, String>>(d, |_| true),
};

/// `Option[Token]`.
pub static TY_OPTION_TOKEN: Ty = Ty {
    name: "Option[Token]",
    wanted: "Option[Token]",
    shape: Shape::Option(&TY_TOKEN),
    range: None,
    admits: |d| rt::data::admits::<Opt<Token>>(d, |_| true),
};

/// `Token`.
pub static TY_TOKEN: Ty = Ty {
    name: "Token",
    wanted: "Token",
    shape: Shape::Text,
    range: None,
    admits: |d| rt::data::admits::<Token>(d, |_| true),
};

/// `Map[Text, Token]`.
pub static TY_MAP_TEXT_TOKEN: Ty = Ty {
    name: "Map[Text, Token]",
    wanted: "Map[Text, Token]",
    shape: Shape::Map(&TY_TEXT, &TY_TOKEN),
    range: None,
    admits: |d| rt::data::admits::<BTreeMap<String, Token>>(d, |_| true),
};

/// `Option[Text]`.
pub static TY_OPTION_TEXT: Ty = Ty {
    name: "Option[Text]",
    wanted: "Option[Text]",
    shape: Shape::Option(&TY_TEXT),
    range: None,
    admits: |d| rt::data::admits::<Opt<String>>(d, |_| true),
};

/// `Bool`.
pub static TY_BOOL: Ty = Ty {
    name: "Bool",
    wanted: "Bool",
    shape: Shape::Bool,
    range: None,
    admits: |d| rt::data::admits::<bool>(d, |_| true),
};

/// `Option[Time]`.
pub static TY_OPTION_TIME: Ty = Ty {
    name: "Option[Time]",
    wanted: "Option[Time]",
    shape: Shape::Option(&TY_TIME),
    range: None,
    admits: |d| rt::data::admits::<Opt<Time>>(d, |_| true),
};

/// `a value of the kernel`.
pub static TY_UNCHECKED: Ty = Ty {
    name: "a value of the kernel",
    wanted: "a value of the kernel",
    shape: Shape::Journal(&JOURNAL),
    range: None,
    admits: |d| rt::data::admits::<BTreeMap<Vec<Int>, crate::kernel::Entry>>(d, |_| true),
};

/// `HttpCallEnd`.
pub static TY_HTTP_CALL_END: Ty = Ty {
    name: "HttpCallEnd",
    wanted: "HttpCallEnd",
    shape: Shape::Sum(
        &[("Live", &[]), ("Well", &[("reply", &TY_REPLY)]), ("Failed", &[])],
    ),
    range: None,
    admits: |d| rt::data::admits::<crate::kernel::HttpCallEnd>(d, |_| true),
};

/// `Reply`.
pub static TY_REPLY: Ty = Ty {
    name: "Reply",
    wanted: "Reply",
    shape: Shape::Record(&[("status", &TY_STATUS_2), ("body", &TY_TEXT)]),
    range: None,
    admits: |d| rt::data::admits::<crate::http::Reply>(d, |_| true),
};

/// `Status`.
pub static TY_STATUS_2: Ty = Ty {
    name: "Status",
    wanted: "100..=599",
    shape: Shape::Int,
    range: Some((100, 599)),
    admits: |d| rt::data::admits::<
        Int,
    >(d, |v| crate::conform::status(v).unwrap_or(false)),
};

/// `Map[Text, Time]`.
pub static TY_MAP_TEXT_TIME: Ty = Ty {
    name: "Map[Text, Time]",
    wanted: "Map[Text, Time]",
    shape: Shape::Map(&TY_TEXT, &TY_TIME),
    range: None,
    admits: |d| rt::data::admits::<BTreeMap<String, Time>>(d, |_| true),
};
