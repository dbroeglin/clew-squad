import { createMockCoreApi } from "./core-api";
import inventoryMarkdown from "../../../../docs/privacy/ai-data-inventory.md?raw";
import { readInventory } from "../../consent/inventory";
import sample from "../../../../packs/sample-pt/chapters/01-reduction/iterations.md?raw";

const packId = "fr.prepa.pt.sample";
const [, title, markdown] = /^---\r?\n[\s\S]*?\r?\n---\r?\n# ([^\r\n]+)\r?\n([\s\S]*)$/.exec(sample) ?? [];
if (!title || !markdown) throw new Error("Missing title or body in the sample exercise");
export const consentInventory = readInventory(inventoryMarkdown);

export function createSampleCoreApi() {
  return createMockCoreApi({
    pack: { id: packId, title: "Exemples de mathématiques en PT", language: "fr" },
    exercises: [{
      id: `${packId}:ex-iterations`,
      title,
      markdown: markdown.trim(),
      hints: [
        { level: "l1", markdown: "Quel théorème du cours s'applique à $A$, vu sa symétrie ?" },
        { level: "l2", markdown: "Cherchez une base orthogonale de vecteurs propres, puis décomposez $X_0$ dans cette base : comment $A$ agit-elle sur chaque composante ?" },
        { level: "l3", markdown: String.raw`Chaque ligne de $A$ a la même somme : calculez $A(1,1,1)^{\mathsf{T}}$. Testez ensuite $(1,-1,0)^{\mathsf{T}}$, puis cherchez un vecteur orthogonal aux deux premiers.` },
      ],
    }],
    inventoryVersion: consentInventory.version,
    consentStorage: {
      getItem: key => localStorage.getItem(key),
      setItem: (key, value) => localStorage.setItem(key, value),
      removeItem: key => localStorage.removeItem(key),
    },
    async *produceAiHint(_exerciseId, language) {
      const french = language.toLowerCase().split("-")[0] === "fr";
      yield { kind: "chunk", markdown: french ? "Dans la base propre, " : "In the eigenbasis, " };
      yield { kind: "chunk", markdown: french
        ? "que devient chaque composante lorsque sa valeur propre est élevée à la puissance $n$ ?"
        : "what happens to each component when its eigenvalue is raised to the power $n$?" };
      yield { kind: "end" };
    },
  });
}
