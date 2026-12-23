// What the draws of numbers with a unit or a range ask of a type.

import * as rt from "../../src/runtime/index.ts";

/** The type of a number apart from its range and its unit. */
export function bare(type: rt.Type): rt.Type {
  if (type instanceof rt.BoundedType) return bare(type.range.of);
  return type instanceof rt.MeasuredType ? bare(type.of) : type;
}
