# Families

A model learns the families of [`07-agent-loop.md`](../../../docs/idea/07-agent-loop.md), Codes; a tool matches the fine codes of [`codes.md`](codes.md). This table puts one in the other, as `30-type-rules.md` section 12 says. `*` stands for any ending. The first row that holds a code is its family; a code no row holds is a family of its own.

| Family | Holds |
|---|---|
| `E-PARSE` | `E-PARSE-LEX` |
| `E-NAME` | `E-NAME-*` `E-KIND-UNKNOWN` |
| `E-TYPE` | `E-TYPE-*` `E-MATCH-*` `E-UNIT-*` `E-PLACE-*` `E-EFFECT-*` `E-FAIL-*` `E-LABEL-*` `E-FLOW-*` `E-CLAIM` `E-CLAIM-*` `E-BUDGET` `E-KIND-FORM` |
| `E-NOTE-AMBIG` | `E-NOTE-AMBIG` |
| `E-NOTE` | `E-NOTE-*` |
| `E-ACCESS` | `E-ACCESS-*` |
| `E-OWNER` | `E-STATE-FOREIGN` |
| `E-CYCLE` | `E-USE-CYCLE` `E-DECL-CYCLE` |
| `E-CASE` | `F-CASE` `F-TEST` |
| `E-LAW` | `F-LAW` |
| `E-HOLE` | `E-HOLE-TYPE` |
| `E-VACUOUS` | `E-GEN` |
