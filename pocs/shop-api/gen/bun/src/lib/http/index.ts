// The `http` library's runtime for TypeScript (libs/http/real/ts): what `use http;` adds to an app.

import type * as rt from "../../runtime/index.ts";
import { mainOf } from "../cli/waits/main.ts";
import { document } from "./openapi.ts";
import { routesOf } from "./routes.ts";
import { SERVE, serve } from "./serve.ts";

export const http = <W extends rt.Machine>(waits: rt.Waits<W>): rt.Library => ({
  name: "http",
  main: mainOf(waits as unknown as rt.Waits<rt.Machine>, [
    {
      name: "openapi",
      usage: "openapi  prints what can be asked of it, as an OpenAPI document",
      run: async ({ manifest }) => ({ stdout: document(manifest, routesOf(manifest)), stderr: "", code: 0 }),
    },
    { name: "serve", usage: SERVE, run: serve },
  ]),
});
