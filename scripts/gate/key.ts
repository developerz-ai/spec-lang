// The hash of a leg's row and inputs, for what goes by it outside of the gate. Usage: bun scripts/gate/key.ts <leg>
import { Tree } from "./inputs.ts";
import { type Leg, select } from "./legs.ts";

const [leg] = select([process.argv[2] ?? ""]) as [Leg];
console.log(new Tree().leg(leg));
