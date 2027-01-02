// The `http` library's runtime for TypeScript (libs/http/real/ts): the document of an app in OpenAPI 3.1, made of its
// declarations and nothing else. The schemas of its types are the compiler's; every language writes the same bytes.

import * as rt from "../../runtime/index.ts";
import { baseOf, quote } from "../cli/store/codec.ts";
import { answersOf, statusOf } from "./answer.ts";
import { calledOf, type KeyIn, type Param, type Route, type Routes } from "./routes.ts";

/** A member of an object and its JSON; one that is undefined is left out. */
type Member = readonly [string, string | undefined];

function object(...members: readonly Member[]): string {
  return `{${members.flatMap(([name, json]) => (json === undefined ? [] : [`${quote(name)}:${json}`])).join(",")}}`;
}

const array = (items: readonly string[]) => `[${items.join(",")}]`;

const json = (schema: string) => object(["application/json", object(["schema", schema])]);

export function document<W>(app: rt.App<W>, routes: Routes<W>): string {
  const writer = new Writer(
    answersOf(app),
    routes.callers.map((c) => c.keyIn),
  );
  const paths = [...new Set(routes.all.map((r) => r.path))].map((path): Member => {
    const own = routes.all.filter((r) => r.path === path);
    return [path, object(...own.map((r): Member => [r.method.toLowerCase(), writer.operation(r)]))];
  });
  const components = object(
    ["schemas", answersOf(app).schemas],
    ["securitySchemes", routes.callers.length === 0 ? undefined : writer.security()],
  );
  const info = object(["title", quote(app.executable)], ["version", quote("1")]);
  const doc = object(
    ["openapi", quote("3.1.0")],
    ["info", info],
    ["paths", object(...paths)],
    ["components", components],
  );
  return `${doc}\n`;
}

/** What a scheme is called in the document. */
function nameOf(key: KeyIn): string {
  return key.kind === "bearer" ? key.kind : `${key.kind}_${key.name}`;
}

class Writer {
  constructor(
    private readonly answers: rt.Answers,
    private readonly keys: readonly KeyIn[],
  ) {}

  security(): string {
    const scheme = (key: KeyIn) =>
      key.kind === "bearer"
        ? object(["type", quote("http")], ["scheme", quote("bearer")])
        : object(["type", quote("apiKey")], ["in", quote(key.kind)], ["name", quote(key.name)]);
    return object(...this.keys.map((key): Member => [nameOf(key), scheme(key)]));
  }

  operation<W>(route: Route<W>): string {
    const { id, why } = calledOf(route.asks);
    const words = route.params.filter((p) => p.from !== "body");
    return object(
      ["operationId", quote(id)],
      ["summary", why === undefined ? undefined : quote(why)],
      ["parameters", words.length === 0 ? undefined : array(words.map((p) => this.parameter(id, p)))],
      [
        "requestBody",
        this.body(
          id,
          route.params.filter((p) => p.from === "body"),
        ),
      ],
      ["responses", this.responses(route)],
      ["security", route.by === undefined ? undefined : this.asked(route.by)],
    );
  }

  private asked(by: rt.ParamInfo): string {
    const any = this.keys.map((key) => object([nameOf(key), "[]"]));
    return array(baseOf(by.type) instanceof rt.OptionType ? [...any, "{}"] : any);
  }

  private schema(id: string, p: Param): string {
    return this.answers.calls[id]?.params[p.at] ?? "{}";
  }

  private parameter(id: string, p: Param): string {
    return object(
      ["name", quote(p.info.name)],
      ["in", quote(p.from)],
      ["required", String(p.from === "path" || isRequired(p))],
      ["schema", this.schema(id, p)],
    );
  }

  private body(id: string, params: readonly Param[]): string | undefined {
    if (params.length === 0) return undefined;
    const required = params.filter(isRequired).map((p) => quote(p.info.name));
    const schema = object(
      ["type", quote("object")],
      ["properties", object(...params.map((p): Member => [p.info.name, this.schema(id, p)]))],
      ["required", required.length === 0 ? undefined : array(required)],
      ["additionalProperties", "false"],
    );
    return object(["required", String(required.length > 0)], ["content", json(schema)]);
  }

  private responses<W>(route: Route<W>): string {
    const { id, result } = calledOf(route.asks);
    const { fails = [], result: given = "{}" } = this.answers.calls[id] ?? {};
    const gives: Member =
      baseOf(result) instanceof rt.UnitType
        ? ["204", object(["description", quote("done")])]
        : ["200", object(["description", quote("what it gave")], ["content", json(given)])];
    const all = new Map<number, Set<string>>();
    const add = (status: number, name: string) => all.set(status, (all.get(status) ?? new Set()).add(name));
    if (route.params.length > 0) add(400, "BadRequest");
    if (route.by !== undefined) add(401, "Unauthorized");
    for (const name of fails) add(...statusOf(name, this.answers.errors));
    const refusals = [...all]
      .sort(([a], [b]) => a - b)
      .map(([status, names]): Member => {
        const each = [...names].map((name) => this.refusal(name));
        const schema = each.length === 1 ? (each[0] ?? "{}") : object(["anyOf", array(each)]);
        return [String(status), object(["description", quote([...names].join(", "))], ["content", json(schema)])];
      });
    return object(gives, ...refusals);
  }

  private refusal(name: string): string {
    const { data = [], schema, says } = this.answers.errors[name] ?? {};
    const isBad = name === "BadRequest";
    const text = object(["type", quote("string")]);
    const properties = object(
      ["error", object(["const", quote(name)])],
      ["data", data.length === 0 ? undefined : schema],
      ["parameter", isBad ? text : undefined],
      // A sentence that stops is left out, so nobody is promised one.
      ["why", isBad || says ? text : undefined],
    );
    return object(
      ["type", quote("object")],
      ["properties", properties],
      ["required", array(["error", ...(data.length === 0 ? [] : ["data"])].map(quote))],
    );
  }
}

/** Whether a request has to say it. */
function isRequired({ info, from }: Param): boolean {
  const base = baseOf(info.type);
  if (from === "query" && (base instanceof rt.ListType || base instanceof rt.SetType)) return false;
  return !info.hasDefault && !(base instanceof rt.OptionType);
}
