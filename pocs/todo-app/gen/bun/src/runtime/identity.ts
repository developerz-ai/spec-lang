// The spec-lang runtime of the TypeScript printer: values that stand for something else: `Id[T]`, `Url`, `Token`.

import type { Int } from "./int.ts";
import { quote } from "./text.ts";
import { once, TextType, WholeType } from "./types.ts";

export class IdType extends WholeType {
  readonly key: string;
  constructor(
    /** What it is the id of. */
    readonly of: string,
  ) {
    super();
    this.key = `Id[${of}]`;
  }
  show(v: Int): string {
    return `Id(${v})`;
  }
}

export function id(of: string): IdType {
  return once(`Id[${of}]`, () => new IdType(of));
}

export class UrlType extends TextType {
  override readonly key = "Url";
  override show(v: string): string {
    return `url${quote(v)}`;
  }
}

export class TokenType extends TextType {
  override readonly key = "Token";
  override show(v: string): string {
    return `Token(${quote(v)})`;
  }
}

export const url = new UrlType();
export const token = new TokenType();
