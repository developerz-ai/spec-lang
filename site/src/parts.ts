// The interpreter as the site serves it: two files beside the scripts, named by scripts/assets.ts.

import { fetched, type Parts } from "../../play/src/engine/start.ts";

declare const ENGINE: string;
declare const WORKER: string;

const beside = (file: string): string => new URL(file, import.meta.url).href;

export const parts = (): Promise<Parts> => fetched(beside(ENGINE), beside(WORKER));
