import assert from "node:assert/strict";
import { after, before, test } from "node:test";
import { createElement, Fragment } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { IntlProvider } from "react-intl";
import { createServer } from "vite";
import en from "../src/i18n/messages/en.json" with { type: "json" };
import fr from "../src/i18n/messages/fr.json" with { type: "json" };

let server;
let MarkdownContent;
let createSampleCoreApi;
let readSampleScenario;

before(async () => {
  server = await createServer({
    optimizeDeps: { noDiscovery: true, include: [] },
    server: { middlewareMode: true, ws: false, watch: null },
  });
  ({ MarkdownContent } = await server.ssrLoadModule("/src/markdown/MarkdownContent.tsx"));
  ({ createSampleCoreApi, readSampleScenario } = await server.ssrLoadModule("/src/api/mock/sample.ts"));
});

after(async () => { await server?.close(); });

function render(markdown, { locale = "en", streaming = false, contentLanguage, announce } = {}) {
  const content = createElement(MarkdownContent, { markdown, streaming, announce });
  return renderToStaticMarkup(createElement(
    IntlProvider,
    { locale, messages: locale === "fr" ? fr : en },
    contentLanguage ? createElement("article", { lang: contentLanguage }, content) : content,
  ));
}

test("the sample exercise snapshot contains every formula in reading order", async (t) => {
  const api = createSampleCoreApi();
  const [{ exercises: [{ id }] }] = await api.listPacks();
  const { markdown } = await api.getExercise(id);
  const html = render(markdown);
  const formulas = [...html.matchAll(/<math\b[^>]*>[\s\S]*?<\/math>/g)].map(([math]) => math);
  assert.equal(formulas.length, 12);
  assert.equal(formulas.filter((math) => math.includes('display="block"')).length, 1);
  assert.match(formulas[0], /<mfrac>.*<mtable.*<\/mtable>/);
  assert.equal([...formulas[0].matchAll(/<mtd>/g)].length, 9);
  assert.match(formulas[1], />ℝ<\/mi>/);
  assert.match(formulas[1], />𝖳<\/mi>/);
  assert.doesNotMatch(html, /aria-hidden|\sstyle=|katex-error|id=q[123]/);
  // The MathML is the accessible output; snapshot it without Vite's CSS identifiers.
  t.assert.snapshot(html.slice(html.indexOf(">") + 1, -"</div>".length));
});

test("the tutor live region exposes completed paragraphs only, including the final paragraph on success", () => {
  const options = { streaming: true, announce: "completed-paragraphs" };
  const first = "Start with $A$.";
  assert.doesNotMatch(render(first, options), /Start with/);
  const partial = `${first}\n\nThen use $n`;
  const announced = render(partial, options);
  assert.match(announced, /Start with <span class="katex"><math/);
  assert.doesNotMatch(announced, /Then use/);
  assert.equal(render(`${partial} + 1`, options), announced);
  assert.doesNotMatch(render("```\nNot a paragraph\n\nstill code\n```", options), /still code/);
  assert.match(render(`${partial}$.`, { announce: "finished-reply" }), /Then use <span class="katex"><math/);
  const display = "$$\n\\frac{1}{2}";
  for (const settings of [options, { announce: "finished-reply" }]) {
    assert.doesNotMatch(render(display, settings), /<math/);
    assert.match(render(`${display}\n$$`, settings), /<math[^>]*display="block"[^>]*>.*<mfrac>/s);
  }
});

test("streamed list items are announced in order before the stream ends", () => {
  const streaming = { streaming: true, announce: "completed-paragraphs" };
  const first = "- First step.";
  const second = `${first}\n- Second step.`;
  assert.doesNotMatch(render(first, streaming), /First step/);
  assert.match(render(second, streaming), /<p>First step\.<\/p>/);
  assert.doesNotMatch(render(second, streaming), /Second step/);
  const both = render(`${second}\n\n`, streaming);
  assert.match(both, /<p>First step\.<\/p>\s*<p>Second step\.<\/p>/);
  assert.equal(render(second, { announce: "finished-reply" }), both);
});

test("streamed paragraphs are announced before an adjacent Markdown block", () => {
  const streaming = { streaming: true, announce: "completed-paragraphs" };
  const opening = "Use the eigenbasis.\n$$\nA^n";
  const partial = render(opening, streaming);
  assert.match(partial, /<p>Use the eigenbasis\.<\/p>/);
  assert.doesNotMatch(partial, /<math|A\^n/);
  assert.match(render(`${opening}\n$$`, streaming), /Use the eigenbasis\.<\/p>[\s\S]*<math/);
});

test("blockquote-prefixed blank lines and following blocks close streamed paragraphs", () => {
  const streaming = { streaming: true, announce: "completed-paragraphs" };
  const opening = "> > First step.";
  assert.doesNotMatch(render(`${opening}\n> >`, streaming), /First step/);
  const second = `${opening}\n> >\n> > Second step.`;
  const partial = render(second, streaming);
  assert.match(partial, /<p>First step\.<\/p>/);
  assert.doesNotMatch(partial, /Second step/);
  const tail = render(`${second}\n# Heading\nTail`, streaming);
  assert.match(tail, /<p>First step\.<\/p>\s*<p>Second step\.<\/p>/);
  assert.doesNotMatch(tail, /Heading|Tail/);
});

test("tutor announcements resolve reference labels without reading footnote bodies as reply paragraphs", () => {
  const markdown = [
    "Use the [diagram][guide] ![overview][image] with the note[^detail].",
    "[guide]: https://example.com/guide",
    "[image]: https://example.com/image.png",
    "[^detail]: Footnote detail.",
    "Trailing text.",
  ].join("\n\n");
  for (const announce of ["completed-paragraphs", "finished-reply"]) {
    const streaming = announce === "completed-paragraphs";
    const html = render(markdown, { announce, streaming });
    assert.match(html, /Use the diagram overview with the note<sup>1<\/sup>\./);
    assert.doesNotMatch(html, /Footnote detail|<section|<a\b|<img\b/);
    assert.equal(html.includes("Trailing text."), !streaming);
  }
});

test("the tutor preview fixtures reach the intended CoreApi outcomes", async () => {
  async function collect(events) {
    const result = [];
    for await (const event of events) result.push(event);
    return result;
  }
  const unavailable = createSampleCoreApi(readSampleScenario("pack-load-failed"));
  await assert.rejects(() => unavailable.listPacks(), { code: "packLoadFailed" });
  for (const [scenario, code] of [
    ["quota", "quotaOrEntitlement"],
    ["not-signed-in", "notSignedIn"],
    ["no-consent", "consentRequired"],
    ["network-loss", "networkUnavailable"],
  ]) {
    const api = createSampleCoreApi(readSampleScenario(scenario));
    const [{ exercises: [{ id: exerciseId }] }] = await api.listPacks();
    const request = { exerciseId, mode: "authored", replyLanguage: "en" };
    for (const level of ["l1", "l2", "l3"]) {
      const [hint, terminal] = await collect(api.nextHint(request));
      assert.equal(hint.level, level);
      assert.equal(hint.provenance, "authored");
      assert.deepEqual(terminal, { kind: "end" });
      await api.recordProgress({ exerciseId, event: { kind: "hintShown", level, provenance: hint.provenance } });
    }
    assert.deepEqual(await collect(api.nextHint(request)), [{ kind: "error", error: { code: "noAuthoredHint" } }]);
    const aiRequest = { ...request, mode: "ai" };
    assert.deepEqual(await collect(api.nextHint(aiRequest)), [{ kind: "error", error: { code: "consentRequired" } }]);
    if (scenario !== "no-consent") {
      const { inventoryVersion } = await api.consentStatus();
      await api.giveConsent({ inventoryVersion });
    }
    const events = await collect(api.nextHint(aiRequest));
    assert.deepEqual(events.at(-1), { kind: "error", error: { code } });
    if (scenario === "network-loss") {
      assert.equal(events[0].provenance, "ai");
      assert.match(events[1].markdown, /\$n$/);
      const retry = await collect(api.nextHint(aiRequest));
      assert.equal(retry[2].markdown, "$?");
      assert.deepEqual(retry.at(-1), { kind: "end" });
    } else {
      assert.equal(events.length, 1);
    }
  }
});

test("raw HTML, comments, unsafe URLs and TeX HTML commands do not produce active markup", () => {
  const html = render(String.raw`# Safe <!-- hidden annotation -->

<script>window.executed = true</script>

Text <img src="/spy" onerror="window.executed = true"> [unsafe](javascript:alert%281%29).
See [example **label**](https://example.invalid/page).

![Diagram](https://example.invalid/spy)

$\href{javascript:alert(1)}{link}$ and $\htmlClass{bad}{text}$`);
  assert.match(html, /<h1>Safe\s*<\/h1>/);
  assert.match(html, /Diagram/);
  assert.match(html, /example <strong>label<\/strong>/);
  assert.doesNotMatch(html, /<script|<img|<a\b|onerror=|class="bad"|hidden annotation|window\.executed/);
});

test("an incomplete math fence stays plain until the closing delimiter arrives", () => {
  for (const tail of ["", "\n$", "\nx + $$", "\n$$extra", "\n    $$", "\n\t$$"]) {
    const markdown = `Keep $a$.\n\n$$\n\\frac{1}{2}${tail}`;
    const html = render(markdown);
    assert.equal([...html.matchAll(/<math\b/g)].length, 1, tail);
    assert.match(html, /\$\$\n\\frac\{1\}\{2\}/);
  }
  assert.match(render("Keep $a$.\n\n$$\n\\frac{1}{2}\n$$"), /<math[^>]*display="block"[^>]*>.*<mfrac>/s);
  assert.match(render("> $$\n> \\frac{1}{2}\n> $$"), /<blockquote>.*<math[^>]*display="block"/s);
  assert.doesNotMatch(render("Incomplete $x"), /<math\b/);
  assert.match(render("Complete $x$"), /<math\b/);
  assert.doesNotMatch(render("```math\n$x$\n```"), /<math\b/);
});

test("pending inline math preserves punctuation instead of parsing it as Markdown", () => {
  const markdown = String.raw`Price \$5; code ` + "`$raw`" + " and $x$. Pending $a *b* & c";
  const pending = render(markdown, { streaming: true });
  assert.match(pending, /Price \$5; code <code>\$raw<\/code>/);
  assert.match(pending, /Pending \$a \*b\* &amp; c/);
  assert.doesNotMatch(pending, /<em>/);
  assert.equal([...pending.matchAll(/<math\b/g)].length, 1);
  const complete = render(`${markdown.replace(" & c", " + c")}$`, { streaming: true });
  assert.equal([...complete.matchAll(/<math\b/g)].length, 2);
});

test("MathML Core sees styled identifiers while math text remains speakable text", () => {
  const html = render(String.raw`$\mathcal{F}$, $\mathbf{v}$, $\boldsymbol{\alpha}$, $\mathfrak{C}$ and $\textit{word}$.`);
  assert.match(html, /<mi mathvariant="normal">ℱ<\/mi>/);
  assert.match(html, /<mi mathvariant="normal">𝐯<\/mi>/);
  assert.match(html, /<mi mathvariant="normal">𝜶<\/mi>/);
  assert.match(html, /<mi mathvariant="normal">ℭ<\/mi>/);
  assert.match(html, /<mtext mathvariant="italic">word<\/mtext>/);
});

test("footnotes stay accessible and point to their own Markdown instance", () => {
  const markdown = "Texte[^1]. [Lien](#user-content-fn-1)\n\n[^1]: Détail.";
  const html = renderToStaticMarkup(createElement(
    IntlProvider,
    { locale: "fr", messages: fr },
    createElement(Fragment, null,
      createElement(MarkdownContent, { markdown }),
      createElement(MarkdownContent, { markdown }),
    ),
  ));
  const labels = [...html.matchAll(/id="([^"]+)">Notes de bas de page<\/h2>/g)].map(([, id]) => id);
  assert.equal(labels.length, 2);
  assert.notEqual(labels[0], labels[1]);
  assert.doesNotMatch(html, />Footnotes</);
  const links = [...html.matchAll(/<a\b[^>]*>[^<]*<\/a>/g)].map(([link]) => link);
  assert.equal(links.length, 4);
  for (const [index, label] of labels.entries()) {
    const prefix = label.replace(/footnote-label$/, "");
    const [reference, backlink] = links.slice(2 * index, 2 * index + 2);
    assert.ok(reference.includes(`id="${prefix}fnref-1"`), reference);
    assert.ok(reference.includes(`href="#${prefix}fn-1"`), reference);
    assert.ok(reference.includes(`aria-describedby="${label}"`), reference);
    assert.ok(html.includes(`<li id="${prefix}fn-1">`));
    assert.ok(backlink.includes(`href="#${prefix}fnref-1"`), backlink);
    assert.ok(backlink.includes(`aria-label="${fr["markdown.footnoteBack"]}"`), backlink);
  }
});

test("footnote labels use the UI language inside a differently localized exercise", () => {
  const html = render("Texte[^1].\n\n[^1]: Détail.", { locale: "en", contentLanguage: "fr" });
  assert.match(html, /^<article lang="fr">/);
  assert.match(html, /<h2[^>]*lang="en"[^>]*>Footnotes<\/h2>/);
  assert.match(html, /<a[^>]*data-footnote-backref[^>]*lang="en"[^>]*>/);
  assert.match(html, /<li id="user-content-[^"]+-fn-1">\s*<p>Détail\./);
  assert.equal((html.match(/lang="en"/g) ?? []).length, 2);
});
