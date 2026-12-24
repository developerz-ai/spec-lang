// openapi.json, held against what the servers do: an answer has the status and the form that the document says, and what
// was accepted is what it asks for.

import { readFileSync } from "node:fs";
import { join } from "node:path";

export const PATH = join(import.meta.dir, "../../openapi.json");

type Schema = Readonly<Record<string, unknown>>;

interface Body {
  readonly content?: { readonly "application/json": { readonly schema: Schema } };
}

interface Operation {
  readonly requestBody?: Body;
  readonly responses: Readonly<Record<string, Body>>;
}

interface Document {
  readonly paths: Readonly<Record<string, Readonly<Record<string, Operation>>>>;
  readonly components: { readonly schemas: Readonly<Record<string, Schema>> };
}

const document = JSON.parse(readFileSync(PATH, "utf8")) as Document;

const isObject = (v: unknown): v is Readonly<Record<string, unknown>> => typeof v === "object" && v !== null && !Array.isArray(v);

const TYPES: Readonly<Record<string, (v: unknown) => boolean>> = {
  null: (v) => v === null,
  boolean: (v) => typeof v === "boolean",
  integer: Number.isInteger,
  string: (v) => typeof v === "string",
  array: Array.isArray,
  object: isObject,
};

const same = (a: unknown, b: unknown) => JSON.stringify(a) === JSON.stringify(b);
const size = (v: unknown) => (typeof v === "string" ? [...v].length : (v as readonly unknown[]).length);

/** What each word of a schema asks of a value that has the type. An unknown word is an error: nothing is passed over. */
const ASKS: Readonly<Record<string, (v: never, of: never, schema: Schema) => boolean>> = {
  type: (v: unknown, of: string) => TYPES[of]?.(v) ?? false,
  $ref: (v: unknown, of: string) => fits(v, document.components.schemas[of.replace("#/components/schemas/", "")] ?? {}),
  const: (v: unknown, of: unknown) => same(v, of),
  enum: (v: unknown, of: readonly unknown[]) => of.some((one) => same(v, one)),
  anyOf: (v: unknown, of: readonly Schema[]) => of.some((one) => fits(v, one)),
  oneOf: (v: unknown, of: readonly Schema[]) => of.filter((one) => fits(v, one)).length === 1,
  minimum: (v: number, of: number) => v >= of,
  maximum: (v: number, of: number) => v <= of,
  minLength: (v: string, of: number) => size(v) >= of,
  maxLength: (v: string, of: number) => size(v) <= of,
  minItems: (v: readonly unknown[], of: number) => size(v) >= of,
  maxItems: (v: readonly unknown[], of: number) => size(v) <= of,
  pattern: (v: string, of: string) => new RegExp(of).test(v),
  uniqueItems: (v: readonly unknown[], of: boolean) => !of || new Set(v.map((x) => JSON.stringify(x))).size === v.length,
  items: (v: readonly unknown[], of: Schema) => v.every((x) => fits(x, of)),
  prefixItems: (v: readonly unknown[], of: readonly Schema[]) => of.every((one, i) => i >= v.length || fits(v[i], one)),
  properties: (v: Readonly<Record<string, unknown>>, of: Readonly<Record<string, Schema>>) =>
    Object.entries(of).every(([name, one]) => !(name in v) || fits(v[name], one)),
  required: (v: Readonly<Record<string, unknown>>, of: readonly string[]) => of.every((name) => name in v),
  additionalProperties: (v: Readonly<Record<string, unknown>>, of: boolean, schema) =>
    of || Object.keys(v).every((name) => name in (schema.properties as object)),
  description: () => true,
  format: () => true,
};

function fits(v: unknown, schema: Schema): boolean {
  return Object.entries(schema)
    .sort(([a], [b]) => Number(b === "type") - Number(a === "type"))
    .every(([word, of]) => {
      const ask = ASKS[word];
      if (ask === undefined) throw new Error(`openapi.json has \`${word}\`, which nothing here reads`);
      return ask(v as never, of as never, schema);
    });
}

function operationOf(method: string, path: string): Operation | undefined {
  const parts = path.split("?")[0]?.split("/") ?? [];
  const of = Object.entries(document.paths).find(([known]) => {
    const own = known.split("/");
    return own.length === parts.length && own.every((part, i) => part.startsWith("{") || part === parts[i]);
  });
  return of?.[1][method.toLowerCase()];
}

/** What the document does not say of this request and its answer; undefined when it says it. */
export function unsaid(method: string, path: string, sent: unknown, status: number, body: string): string | undefined {
  const operation = operationOf(method, path);
  if (operation === undefined) return [404, 405].includes(status) ? undefined : "it has no such request";
  const answer = operation.responses[status];
  if (answer === undefined) return `it has no answer ${status}`;
  const form = answer.content?.["application/json"].schema;
  if (form === undefined ? body !== "" : !fits(JSON.parse(body), form)) return `it has another form for ${status}`;
  const asked = operation.requestBody?.content?.["application/json"].schema;
  if (status < 300 && asked !== undefined && !fits(sent, asked)) return "it does not ask for what was accepted";
  return undefined;
}
