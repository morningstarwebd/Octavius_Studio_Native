// Catalog module entry point. Composes the parts in the original entry order.

import type { Capability } from "../../types";
import { PS_EXPORT } from "./project-export";
import { PS_MANAGE } from "./project-manage";
import { PS_READ } from "./project-read";

export const PROJECT_SYSTEM_CAPABILITIES: Capability[] = [
	...PS_READ,
	...PS_MANAGE,
	...PS_EXPORT,
];
