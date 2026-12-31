import type messages from "../i18n/messages/en.json";

type FieldMessage = Extract<keyof typeof messages, `consent.field.${string}`>;
const featureMessages = [
  "consent.feature.hint", "consent.feature.question", "consent.feature.feedback", "consent.feature.capture",
] as const satisfies readonly (keyof typeof messages)[];

/** Read the version and field IDs from the versioned privacy inventory. */
export function readInventory(markdown: string) {
  const version = /^- Inventory version: \*\*(\d+)\*\* \(consent version \1\)\r?$/m.exec(markdown);
  const fields = Array.from(markdown.matchAll(/^\| `([a-z_]+)` \|(.+)$/gm), ([, field, row]) => {
    const cells = row.trim().split("|").slice(1, -1).map(cell => cell.trim());
    if (cells.length !== featureMessages.length || cells.some(cell =>
      cell !== "optional" && cell !== "—" && !cell.startsWith("✅"),
    )) {
      throw new Error(`Invalid AI data inventory row: ${field}`);
    }
    return {
      message: `consent.field.${field}` as FieldMessage,
      features: featureMessages.flatMap((message, index) => cells[index] === "—" ? [] : [{
        message, optional: cells[index] === "optional",
      }]),
    };
  });
  if (!version || fields.length === 0 || new Set(fields.map(field => field.message)).size !== fields.length) {
    throw new Error("Invalid AI data inventory");
  }
  return { version: Number(version[1]), fields };
}
