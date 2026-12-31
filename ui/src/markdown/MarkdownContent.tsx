import type { Math as DisplayMath } from "mdast-util-math";
import type { Root } from "mdast";
import type { Root as HtmlRoot } from "hast";
import type {} from "remark-parse";
import type { Plugin } from "unified";
import Markdown, { type Components } from "react-markdown";
import remarkGfm from "remark-gfm";
import remarkMath from "remark-math";
import rehypeKatex from "rehype-katex";
import { visit } from "unist-util-visit";
import styles from "./MarkdownContent.module.css";

const checkMathFences: Plugin<[], Root> = function () {
  const opened = new WeakSet<DisplayMath>();
  const closed = new WeakSet<DisplayMath>();
  const data = this.data();
  (data.fromMarkdownExtensions ??= []).push({
    enter: {
      mathFlowFence() {
        const node = this.stack.find((item) => item.type === "math");
        if (node?.type !== "math") return;
        if (opened.has(node)) closed.add(node);
        else opened.add(node);
      },
    },
  });

  return (tree, file) => {
    const source = String(file);
    visit(tree, (node, index, parent) => {
      if (node.type === "code" && node.lang === "math") {
        // rehype-katex would otherwise interpret this ordinary code fence.
        node.lang = null;
      }
      if (node.type !== "math" || closed.has(node) || index === undefined || !parent) return;
      const { start, end } = node.position ?? {};
      const opening = source.slice(start?.offset, end?.offset).split(/\r\n?|\n/, 1)[0];

      // Micromark implicitly closes a display fence at EOF. Use its actual
      // fence tokens so a partial delimiter stays text, including in lists.
      parent.children[index] = {
        type: "paragraph",
        data: { hProperties: { className: [styles.pendingMath] } },
        children: [{ type: "text", value: [opening, node.value].filter(Boolean).join("\n") }],
      };
    });
  };
};

const doubleStruckLetters = [..."𝔸𝔹ℂ𝔻𝔼𝔽𝔾ℍ𝕀𝕁𝕂𝕃𝕄ℕ𝕆ℙℚℝ𝕊𝕋𝕌𝕍𝕎𝕏𝕐ℤ"];

const prepareMathMl: Plugin<[], HtmlRoot> = () => (tree) => {
  visit(tree, "element", (element) => {
    // KaTeX's parse-error fallback can emit an inline color.
    delete element.properties.style;

    // Chromium implements MathML Core, which ignores legacy mathvariant
    // values other than "normal". Preserve the double-struck glyph itself.
    if (element.properties.mathvariant !== "double-struck") return;
    for (const child of element.children) {
      if (child.type !== "text") continue;
      child.value = child.value.replace(/[A-Za-z0-9]/g, (character) => {
        const code = character.charCodeAt(0);
        if (code >= 97) return String.fromCodePoint(0x1d552 + code - 97);
        if (code >= 65) return doubleStruckLetters[code - 65];
        return String.fromCodePoint(0x1d7d8 + code - 48);
      });
    }
    element.properties.mathvariant = "normal";
  });
};

const components: Components = {
  // Content must not navigate the application webview.
  a: ({ children }) => children,
  // Pack v0 has no image assets. Preserve alt text without fetching remote images.
  img: ({ alt }) => alt,
};

export function MarkdownContent({ markdown, headings }: {
  markdown: string;
  headings?: Pick<Components, "h1" | "h2" | "h3" | "h4" | "h5" | "h6">;
}) {
  return (
    <div className={styles.markdown}>
      <Markdown
        skipHtml
        components={{ ...components, ...headings }}
        remarkPlugins={[remarkGfm, remarkMath, checkMathFences]}
        rehypePlugins={[
          [rehypeKatex, { output: "mathml", trust: false, maxSize: 10, maxExpand: 500 }],
          prepareMathMl,
        ]}
      >
        {markdown}
      </Markdown>
    </div>
  );
}
