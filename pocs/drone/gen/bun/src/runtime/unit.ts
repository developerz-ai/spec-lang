// The spec-lang runtime of the TypeScript printer: a number with a unit. The value is the number alone.

import { once, Type } from "./types.ts";

export class MeasuredType<T> extends Type<T> {
  readonly key: string;
  constructor(
    readonly of: Type<T>,
    readonly unit: string,
    /** One currency stands behind the number, any other unit in brackets. */
    readonly currency: boolean,
  ) {
    super();
    this.key = `${of.key}[${unit}]`;
  }
  compare(a: T, b: T): number {
    return this.of.compare(a, b);
  }
  show(v: T): string {
    const number = this.of.show(v);
    // `1/3USD` would read as a third of something.
    return this.currency && !number.includes("/") ? `${number}${this.unit}` : `${number}[${this.unit}]`;
  }
  override conform(v: T): string | undefined {
    return this.of.conform(v);
  }
}

export function measured<T>(of: Type<T>, unit: string): MeasuredType<T> {
  return once(`${of.key}[${unit}]`, () => new MeasuredType(of, unit, false));
}

export function money<T>(of: Type<T>, currency: string): MeasuredType<T> {
  return once(`${of.key}[${currency}]`, () => new MeasuredType(of, currency, true));
}
