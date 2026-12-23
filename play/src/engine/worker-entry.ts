// The script of the worker: `serve` on this thread's messages.

import { serve } from "./worker.ts";

const receive = serve((answer) => postMessage(answer));
addEventListener("message", (event: MessageEvent) => void receive(event.data));
