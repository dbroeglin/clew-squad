import { useId, type ComponentPropsWithoutRef, type ReactNode } from "react";
import type { Math as DisplayMath } from "mdast-util-math";
import type { Nodes, Root } from "mdast";
import type { Root as HtmlRoot } from "hast";
import type {} from "remark-parse";
import type { PluggableList, Plugin } from "unified";
import type { State, Tokenizer } from "micromark-util-types";
import Markdown, { type AllowElement, type Components, type ExtraProps } from "react-markdown";
import { useIntl } from "react-intl";
import remarkGfm from "remark-gfm";
import remarkMath from "remark-math";
import rehypeKatex from "rehype-katex";
import { EXIT, SKIP, visit } from "unist-util-visit";
import { mathVariantText } from "./mathVariants";
import styles from "./MarkdownContent.module.css";

declare module "micromark-util-types" {
  interface TokenTypeMap {
    pendingInlineMath: "pendingInlineMath";
  }
}

const tokenizePendingInlineMath: Tokenizer = (effects, ok) => {
  const consume: State = (code) => {
    if (code === null) {
      effects.exit("pendingInlineMath");
      return ok(code);
    }
    effects.consume(code);
    return consume;
  };
  return (code) => {
    effects.enter("pendingInlineMath");
    effects.consume(code);
    return consume;
  };
};

const keepPendingInlineMath: Plugin<[], Root> = function () {
  const data = this.data();
  // Only after remark-math fails to find a closing delimiter. Micromark
  // already handles escaped dollars and dollars inside code spans.
  (data.micromarkExtensions ??= []).push({
    text: { 36: { name: "pendingInlineMath", add: "after", tokenize: tokenizePendingInlineMath } },
  });
  (data.fromMarkdownExtensions ??= []).push({
    enter: {
      pendingInlineMath(token) {
        this.enter({ type: "text", value: this.sliceSerialize(token) }, token);
      },
    },
    exit: {
      pendingInlineMath(token) { this.exit(token); },
    },
  });
};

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

const announceParagraphs: Plugin<[{ complete: boolean }], Root> = ({ complete }) => (tree, file) => {
  const markdown = String(file);
  const blocks: Root["children"] = [];
  const definitions: Root["children"] = [];
  visit(tree, (node) => {
    if (node.type === "definition" || node.type === "footnoteDefinition") definitions.push(node);
  });

  const closedBlocks = new Set<Nodes>();
  visit(tree, (node, index, parent) => {
    if (node.type === "footnoteDefinition") return SKIP;
    // A following sibling also closes paragraphs nested inside this block.
    if (parent && (closedBlocks.has(parent) || (index !== undefined && index + 1 < parent.children.length))) {
      closedBlocks.add(node);
    }
    if (node.type !== "paragraph" && node.type !== "math") return;
    const end = node.position?.end.offset;
    if (end !== undefined && (
      node.type === "math" || complete ||
      closedBlocks.has(node) ||
      /^[ \t]*\r?\n[ \t]*(?:>[ \t]*)*\r?\n/.test(markdown.slice(end))
    )) {
      blocks.push(node);
    } else if (!complete) {
      // Announce a prefix, never insert a previously skipped block above it.
      return EXIT;
    }
  });
  tree.children = [...blocks, ...definitions];
};

const allowAnnouncementElement: AllowElement = (element) => element.properties.dataFootnotes !== true;

function LinkLabel({ children }: { children?: ReactNode }) {
  return children;
}

function ImageAlt({ alt }: ComponentPropsWithoutRef<"img">) {
  // Pack v0 has no image assets. Preserve alt text without fetching remote images.
  return alt;
}

function FootnoteLink({ node, href, children, ...props }: ComponentPropsWithoutRef<"a"> & ExtraProps) {
  const { locale } = useIntl();
  // Only parser-generated footnotes may navigate within the current page.
  const backref = node?.properties.dataFootnoteBackref === "";
  if (href?.startsWith("#") && (backref || node?.properties.dataFootnoteRef === true)) {
    return <a {...props} href={href} lang={backref ? locale : undefined}>{children}</a>;
  }
  return children;
}

const scopeFootnoteLabel: Plugin<[{ id: string }], HtmlRoot> = ({ id }) => (tree) => {
  visit(tree, "element", (element) => {
    // remark-rehype always emits this label ID, even with a custom clobberPrefix.
    if (element.properties.id === "footnote-label") element.properties.id = id;
    if (element.properties.dataFootnoteRef === true) element.properties.ariaDescribedBy = [id];
  });
};

const prepareMathMl: Plugin<[], HtmlRoot> = () => (tree) => {
  visit(tree, "element", (element) => {
    // KaTeX's parse-error fallback can emit an inline color.
    delete element.properties.style;

    // MathML Core ignores legacy mathvariant values other than "normal".
    if (element.tagName === "mtext") return;
    const variant = element.properties.mathvariant;
    if (typeof variant !== "string" || variant === "normal") return;
    for (const child of element.children) {
      if (child.type !== "text") continue;
      const styled = mathVariantText(child.value, variant);
      if (styled === undefined) continue;
      child.value = styled;
      element.properties.mathvariant = "normal";
    }
  });
};

export function MarkdownContent({ markdown, headings, streaming = false, announce }: {
  markdown: string;
  headings?: Pick<Components, "h1" | "h2" | "h3" | "h4" | "h5" | "h6">;
  streaming?: boolean;
  announce?: "completed-paragraphs" | "finished-reply";
}) {
  const intl = useIntl();
  const footnotePrefix = `user-content-${useId()}-`;
  const remarkPlugins: PluggableList = [remarkGfm, remarkMath, checkMathFences];
  if (streaming) remarkPlugins.push(keepPendingInlineMath);
  if (announce) remarkPlugins.push([announceParagraphs, { complete: announce === "finished-reply" }]);
  const components: Components = {
    a: announce ? LinkLabel : FootnoteLink,
    img: ImageAlt,
    ...headings,
  };
  return (
    <div className={styles.markdown}>
      <Markdown
        skipHtml
        allowElement={announce ? allowAnnouncementElement : undefined}
        components={components}
        remarkPlugins={remarkPlugins}
        remarkRehypeOptions={{
          clobberPrefix: footnotePrefix,
          footnoteLabel: intl.formatMessage({ id: "markdown.footnotes" }),
          footnoteLabelProperties: { className: ["sr-only"], lang: intl.locale },
          footnoteBackLabel: intl.formatMessage({ id: "markdown.footnoteBack" }),
        }}
        rehypePlugins={[
          [scopeFootnoteLabel, { id: `${footnotePrefix}footnote-label` }],
          [rehypeKatex, { output: "mathml", trust: false, maxSize: 10, maxExpand: 500 }],
          prepareMathMl,
        ]}
      >
        {markdown}
      </Markdown>
    </div>
  );
}
