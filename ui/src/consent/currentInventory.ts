import inventoryMarkdown from "../../../docs/privacy/ai-data-inventory.md?raw";
import { readInventory } from "./inventory";

export const consentInventory = readInventory(inventoryMarkdown);
