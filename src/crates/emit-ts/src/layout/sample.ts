// Every form the printer writes, as `biome format` with the project's `biome.json` lays it out.

import type { World, Handlers, OneMoreName, AndAnotherNameThatIsLong, SoThatTheLineBreaks } from "../some/module.ts";
import * as rt from "../runtime/index.ts";
import { type Board, make } from "./board.ts";

const numbers = [
  1, 2, 3, 45, -6, 700000, 800000, 900000, 1000000, 1100000, 1200000, 1300000, 1400000, 1500000, 1600000,
];
const one = [1];
const table = [
  { a: 1n, b: 2n },
  { a: 3n, b: 4n },
];
const rows = [
  [1n, 2n],
  [3n, 4n],
];
const mixed = [[1n], [3n, 4n]];
const empty: readonly bigint[] = [];
const text = "a text that is long enough to be moved to the next line because it does not fit on this one, not at all";
const flag = !someVeryLongNameOfAModule.someVeryLongNameOfAField.anotherVeryLongNameOfAField.andOneMoreField1234567;
const negative = -someVeryLongNameOfAModule.someVeryLongNameOfAField.anotherVeryLongNameOfAFieldd.andOneMoreField1234;
const template = `a template ${that.holds(a, call)} and ${more} text than fits on a line of one hundred and twenty columns, yes`;
const picked = aConditionThatIsLong && anotherConditionThatIsLong ? theFirstResult.ofTheTwo(a, b) : theSecond.result(c);
const choice = condition
  ? { kind: "First", value: aRatherLongNameForAValue, other: anotherLongName }
  : { kind: "Second" };
const chosen = condition
  ? firstChoice
  : otherCondition
    ? secondChoice
    : yetAnotherCondition
      ? thirdChoice
      : theLastChoiceOfAll;
const nested = condition
  ? otherCondition
    ? secondChoiceOfAll
    : thirdChoiceOfAll
  : theLastChoiceOfAllOfTheseChoicesHere;
const inner = (cond ? a : b).field;
const called = (cond ? aLongNameForTheFirst.withAField : aLongNameForTheSecond.withAField).someMethod(
  withAnArgument,
  andOne,
);
const summed =
  aLongOperandName + anotherLongOperandName * aThirdLongOperandName - theFourthOperandName + theLastOperand1;
const compared =
  aLongOperandName + anotherLongOperandName === aThirdLongOperandName && !(theFourthOperandName || theLast1);
const casted = (aLongOperandName +
  anotherLongOperandName * aThirdLongOperandName -
  theFourthOperandName) as unknown as bigint;
const deep = a.b.c.d;
const map: ReadonlyMap<string, ReadonlyMap<string, bigint>> = new Map<string, ReadonlyMap<string, bigint>>([["a", b]]);
const handler: rt.Handler<string> = (aLongParameterName: string, anotherLongParameterName: string): rt.Outcome =>
  call(a);
const curried = (a: bigint) => (b: bigint) => (c: bigint) => a + b + c;
const longCurried = (aLongParameterName: bigint) => (anotherLongParameterName: bigint) =>
  aLongParameterName + anotherLong;
const typedCurried =
  (a: bigint): ((b: bigint) => bigint) =>
  (b: bigint): bigint =>
    a + b;
const run = (
  (a: bigint) => (b: bigint) =>
    a + b
)(1n);
const block = ((a: bigint) => {
  return a;
})(1n);
const list = xs
  .filter((x) => x > 0n)
  .map((x) => x * 2n)
  .reduce((a, b) => a + b, 0n);
const shortList = xs.filter(isPositive).map(double);
const chain = rt.list(rt.int).show(
  xs
    .filter((it: bigint) => it > 1n)
    .map((n: bigint) => n * n)
    .filter((n) => n > 3n),
);
const made = new rt.SumType<Colour>("props.Colour", (aFunction) => aFunction.thatReturns(something, orOther), [1n, 2n]);
const indexed =
  table[0].a + rows[aLongNameOfAnIndex + anotherLongNameOfAnIndex * aThirdLongNameOfAnIndex - theFourth1][1];
let assigned = 0n;
let later: ReadonlyMap<string, bigint>;
let union: "first variant" | "second variant" | "third variant" | "fourth variant" | "fifth variant" | "sixth" =
  "sixth";

type Fn = (a: bigint) => bigint;
type Maybe = (() => bigint) | null;
type Many = readonly (string | null)[];
type Pairs = readonly (readonly [string, bigint])[];
type Long = readonly [
  aVeryLongTypeName.withAName,
  anotherVeryLongTypeName.withAName,
  aThirdVeryLongTypeName.withAName1,
];
type Record1 = Readonly<
  Record<string, { readonly name: string; readonly value: bigint; readonly other: boolean; a: 1 }>
>;
type LongFn = (
  aVeryLongParameterName: string,
  anotherVeryLongParameterName: bigint,
  aThird: boolean,
) => rt.Outcome<string>;
type Of = Pairs[number];
type T = typeof rt.int;

export interface Shape extends rt.Base {
  readonly name: string;
  area(a: bigint, b: bigint): bigint;
  readonly callback: (aVeryLongParameterName: string, anotherVeryLongParameterName: bigint, aThird: boolean) => string;
  /** A comment. */
  other: { a: 1; b: 2 };
}

export class Machine implements rt.Machine {
  count: bigint = 0n;
  readonly1: ReadonlyMap<string, ReadonlyMap<string, bigint>> = new Map<string, ReadonlyMap<string, bigint>>(
    someEntriesOf,
  );

  engine!: rt.Engine<Machine>;

  constructor(readonly fx: Handlers) {}

  save(): { a: bigint; b: string } {
    return { a: this.count, b: "" };
  }

  // A comment.
  step(aVeryLongParameterName: string, anotherVeryLongParameterName: bigint, aThirdParameterName: boolean): rt.Outcome {
    this.count = this.count + 1n;
    this.some.deep.field =
      another.deep.field.thatIsLong.enoughToBreakTheLine.whenItIsAssigned.toAFieldOfThis.soItBreaks1;
    this.other = this.call(aVeryLongParameterName)
      .another(aVeryLongParameterName, anotherVeryLongParameterName)
      .last(12);
  }
}

class Two {
  constructor(
    readonly a: bigint,
    readonly b: bigint,
  ) {}
}

function statements(w: World, c: bigint = d): null {
  if (a) return null;
  if (aVeryLongConditionThatHoldsManyNames && anotherVeryLongConditionThatHoldsManyNames && theLastOfTheConditions12345)
    return null;
  if (a === b) {
    call();
  } else if (
    aVeryLongConditionThatHoldsManyNames.contains(a) ||
    anotherVeryLongConditionThatHoldsManyNames.contains(b)
  ) {
    call();
  } else {
    other();
  }
  while (!done(a) && b) {
    step();
  }
  while (true) {}
  for (const x of someVeryLongNameOfAFunction
    .thatMakesAList(withAnArgument, andAnother)
    .filter((it) => it.isLongEnough)) {
    total = total + x;
  }
  return (
    aVeryLongConditionThatHoldsManyNames.contains(a) || anotherVeryLongConditionThatHoldsManyNames.contains(b) || c
  );
}

function returns(): bigint {
  return aVeryLongConditionThatHoldsManyNames.contains(a)
    ? anotherVeryLongConditionThatHoldsManyNames.value(b)
    : cValue1;
}

function hugs() {
  call(a, (b) => {
    return b;
  });
  call((b) => {
    return b;
  }, a);
  call(() => {
    return b;
  }, [a, b]);
  call(
    (a) => a,
    (b) => b,
  );
  call(
    a,
    f(() => 1),
    b,
  );
  call({
    a: 1n,
    b: aVeryLongNameOfAValue,
    c: anotherVeryLongNameOfAValue,
    d: aThirdVeryLongNameOfAValue,
    e: theFourthVal,
  });
  call(name, {
    a: 1n,
    b: aVeryLongNameOfAValue,
    c: anotherVeryLongNameOfAValue,
    d: aThirdVeryLongNameOfAValue,
    e: theFour,
  });
  call(name, [
    aVeryLongNameOfAValue,
    anotherVeryLongNameOfAValue,
    aThirdVeryLongNameOfAValue,
    theFourthValueOfTheList12,
  ]);
  call(
    name,
    (aVeryLongParameterName: string, anotherVeryLongParameterName: bigint, aThirdParameterName: boolean) => value,
  );
  call(
    name,
    (aVeryLongParameterName: string, anotherVeryLongParameterName: bigint, aThirdParameterName: boolean): X => ({ a }),
  );
  call(
    name,
    (w) => () => someVeryLongNameOfAFunction.thatMakesAList(withAnArgument, andAnother).filter(isLongEnough12345),
  );
  call(name, (w) =>
    cond ? someVeryLongNameOfAFunction.thatMakesAList(withAnArgument) : another.isLongEnoughToBreakThis1,
  );
  call(
    name,
    (w) => someVeryLongNameOfAFunction.thatMakesAList(withAnArgument) + another.isLongEnoughToBreakThis(aValue123),
  );
  call(
    name,
    (w: W): rt.Outcome => someVeryLongNameOfAFunction.thatMakesAList(withAnArgument, another.isLongEnoughToBreakTh),
  );
  call(...items, ...(cond ? a : b));
  f(
    aVeryLongNameOfAValue,
    anotherVeryLongNameOfAValue,
    aThirdVeryLongNameOfAValue,
    theFourthValueOfTheList1234567,
  )(a, b);
  a(1n)(2n);
  x.y = (z) => {
    return z;
  };
  this.fx.out
    .emit(aVeryLongNameOfAValue, anotherVeryLongNameOfAValue)
    .then(anotherVeryLongNameOfAValue)
    .then(theFourth12);
  xs.push(...ys);
  return { a } as unknown;
}

export const spec: rt.RuleInfo<World> = {
  id: "a.b",
  "quoted-name": 1n,
  a,
  ...rest,
  run: (w, a) => board.add(w, a[0] as string),
  test: (w: World, a: readonly unknown[]): unknown =>
    board.someLongFunctionName(w, a[0] as string, a[1] as bigint, a[2] as X),
  both:
    aVeryLongConditionThatHoldsManyNames.contains(a) && anotherVeryLongConditionThatHoldsManyNames.contains(b) && last,
  obj: aVeryLongConditionThatHoldsManyNames.contains(aVeryLongNameOfAValue) && {
    a: aVeryLongNameOfAValue,
    b: anotherOne12,
  },
};

function branches(a: boolean, b: boolean): null {
  if (a) {
  } else if (b) {
    c();
  } else {
  }
  for (const _x of xs) {
  }
  while (a) {}
  return null;
}

function switches(s: Shape, say: (t: string) => void): bigint {
  switch (s.kind) {
    case "Round": {
      const r = s.r;
      say(`${r}`);
      break;
    }
    case "Square":
      if (s.side > 1n) {
        say("large");
      }
      break;
    case "Flat": {
      const { next, held: known } = s;
      const {
        aVeryLongNameOfAField,
        anotherVeryLongNameOfAField: aNameThatIsLongToo,
        theLastOfTheFieldsThatAreRead: last,
      } = s;
      break;
    }
    default:
      say("none");
  }
  switch (someVeryLongNameOfAModule.someVeryLongNameOfAField.anotherVeryLongNameOfAField.andOneMoreField123.kind) {
    case "Flat":
    case "Gone":
      return 0n;
    case "Round":
      return someVeryLongNameOfAFunction.thatMakesAList(withAnArgument, another.isLongEnoughToBreakThis(aValue1234));
  }
}

function numbers(a: number, b: number): number {
  const half = 0.5 + 1.5e-7 - 1e21;
  const wait = 600_000_000_000n;
  const sum = a * b + (a / b) * 2 - (a * b) / b / 2 - -a - -(-b);
  const product = (a + 1.5) * (b - 1) * -a * (a / b) + a * (b * 2);
  const low = BigInt.asUintN(8, a + b) === xs[0].size && a * b < 1.5;
  const moved = BigInt.asIntN(32, (a + b) << 7n) + (a >> 1n) < ((a * b) >> 2n) >> 3n;
  const long =
    aVeryLongNameOfAValue * anotherVeryLongNameOfAValue + (aThirdVeryLongNameOfAValue / theFourthValue) * aFifthValue1;
  return rt.sumFloats([0.1, -0.25, 1e-7]) * half;
}

function shown(a: boolean): string {
  ("a text alone");
  const direct = `it says ${((): boolean => {
    return a;
  })()}`;
  const compared = `${
    a ===
    (
      (): boolean => {
        return a;
      }
    )()
  } and ${
    (
      (): boolean => {
        return a;
      }
    )() === a
  }`;
  const row = `${
    1n +
    2n +
    (
      (b: bigint) => {
        return b;
      }
    )(1n)
  } and ${
    1n +
    ((b: bigint) => {
      return b;
    })(1n) +
    2n
  } and ${
    1n +
    2n *
      ((b: bigint) => {
        return b;
      })(1n)
  }`;
  const choice = `${
    a
      ? (
          (b: bigint) => {
            return b;
          }
        )(1n)
      : 1n
  } and ${
    (
      (): boolean => {
        return a;
      }
    )()
      ? 1n
      : 2n
  }`;
  const parts = `${!(
    (): boolean => {
      return a;
    }
  )()} and ${
    (
      (): boolean => {
        return a;
      }
    )().size
  } and ${f(
    ((): boolean => {
      return a;
    })(),
  )}`;
  const outside =
    a ===
    ((): boolean => {
      return a;
    })();
  return direct;
}
function defaults(
  first: bigint,
  logic: boolean = rt.int.compare(first, 64_800_000_000_000n) >= 0 &&
    someLongFunction([anItemOfTheList, anotherItemOfTheList]).some((it) => it),
  three: boolean = someLongFunctionName(first) ||
    anotherLongFunctionName(first) ||
    theThirdLongFunctionName(first, theSecondArgumentOfIt),
  wide: boolean = first > 0n &&
    someLongFunctionName([rt.OrdMap.of(rt.bool, [[true, "x"]]), rt.OrdMap.of(rt.bool, [[false, "bb"]])], third).some(
      (it) => it,
    ),
  sum: bigint = someLongFunctionName(first, second) +
    anotherLongFunctionName(first, second) * theThirdLongFunctionName(first, second) +
    1n,
  test: boolean = someLongFunctionName(first, second, third, fourth) ===
    anotherLongFunctionName(first, second, third, fourth, theFifth),
  within: boolean = !(
    someLongFunctionName(first) &&
    anotherLongFunctionName(first) &&
    theThirdLongFunctionName(first, theSecondArgumentOfIt)
  ),
  choice: bigint = someLongFunctionName(first)
    ? anotherLongFunctionName(first)
    : theThirdLongFunctionName(first, second),
  chosen: bigint = someLongFunctionName(first) && anotherLongFunctionName(first)
    ? theThirdLongFunctionName(first)
    : theFourthName(second),
  chain: boolean = [100000000000n, 200000000000n, 30000000000n]
    .map((it: bigint) => it + 1000000000000n)
    .some((x: bigint) => x > 1n),
  call: bigint = someLongFunctionName(
    theFirstArgumentOfIt,
    theSecondArgumentOfIt,
    theThirdArgumentOfIt,
    theFourthArgumentOfIt,
  ),
  arrow: (a: bigint) => bigint = (theOnlyParameterOfTheArrow: bigint) =>
    someLongFunctionName(theOnlyParameterOfTheArrow, 1n),
  cast: readonly bigint[] = someLongFunctionName(
    theFirstArgumentOfIt,
    theSecondArgumentOfIt,
    third,
  ) as readonly bigint[],
  tuple: readonly [bigint, bigint] = [
    someLongFunctionName(theFirstArgumentOfIt),
    anotherLongFunctionName(first),
  ] as const,
  field: bigint = someLongFunctionName(
    theFirstArgumentOfIt,
    theSecondArgumentOfIt,
    theThirdArgumentOfIt,
    theFourth,
  ).someField,
  object: Point = {
    someFieldOfIt: someLongFunctionName(first),
    anotherFieldOfIt: anotherLongFunctionName(first, theSecondArgumentOfIt),
  },
  arrows: Curried = (theFirstParameterOfTheArrow: bigint) =>
    (theSecondParameterOfTheArrow: bigint): bigint =>
      someLongFunctionName(1n),
  few: Curried = (a: bigint) =>
    (b: bigint): bigint =>
      a + b,
): null {
  return null;
}
// Behind the `=>` of a conditional a column stays free.
const fitsOne = someLongFunctionName(xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx, (first: bigint, second: bigint) =>
  anotherLongFunctionName(first, second) ? theFirstArgumentOfIt.someField : theSecondArgumentOfIt.someField,
);
const fitsNone = someLongFunctionName(
  xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx,
  (first: bigint, second: bigint) =>
    anotherLongFunctionName(first, second) ? theFirstArgumentOfIt.someField : theSecondArgumentOfIt.someField,
);
const fitsCall = someLongFunctionName(xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx, (first: bigint, second: bigint) =>
  anotherLongFunctionName(first, second, theFirstArgumentOfIt.someField, theSecondArgumentOfIt.someField),
);
// The end.
