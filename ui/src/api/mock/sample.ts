import { createMockCoreApi } from "./core-api";

const packId = "fr.prepa.pt.sample";

export function createSampleCoreApi() {
  return createMockCoreApi({
    pack: { id: packId, title: "Exemples de mathématiques en PT", language: "fr" },
    exercises: [{
      id: `${packId}:ex-iterations`,
      title: "Itérations d'une matrice symétrique",
      markdown: String.raw`Soit $A=\frac{1}{6}\begin{pmatrix}3&1&2\\1&3&2\\2&2&2\end{pmatrix}$.
Pour $X_{n+1}=AX_n$, exprimer $X_n$ dans une base de vecteurs propres, puis déterminer sa limite.`,
      hints: [
        { level: "l1", markdown: "Quel théorème du cours s'applique à $A$, vu sa symétrie ?" },
        { level: "l2", markdown: "Cherchez une base orthogonale de vecteurs propres, puis décomposez $X_0$ dans cette base : comment $A$ agit-elle sur chaque composante ?" },
        { level: "l3", markdown: String.raw`Chaque ligne de $A$ a la même somme : calculez $A(1,1,1)^{\mathsf{T}}$. Testez ensuite $(1,-1,0)^{\mathsf{T}}$, puis cherchez un vecteur orthogonal aux deux premiers.` },
      ],
    }],
    // See docs/privacy/ai-data-inventory.md.
    inventoryVersion: 3,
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
