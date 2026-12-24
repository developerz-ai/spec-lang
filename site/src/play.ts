// The playground on the site: the page of play/, its interpreter shared with the other pages.

import { openPlayground } from "../../play/src/page/page.ts";
import { parts } from "./parts.ts";

await openPlayground(parts);
