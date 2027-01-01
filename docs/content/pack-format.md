# Course pack format v0

> **Provisional.** v0 is the first working format for the M1 walking skeleton. It will be refined as real use cases are implemented; see [Open refinement points](#10-open-refinement-points). Breaking changes bump `format_version`.

Status: v0 (2026-12-30). Owner: Lisa (content), Kaveh (format review). Decision: [ADR-0005](../adr/0005-markdown-course-packs.md). IDs: [ADR-0013](../adr/0013-stable-content-ids.md). Hints and solutions: [ADR-0017](../adr/0017-hint-and-solution-policy.md). Requirements: FR-CONTENT-01..04, FR-CONTENT-10, FR-TUTOR-02 (epics #21, #24). Example: [`packs/sample-pt/`](../../packs/sample-pt/).

## 1. Principles

- **Markdown first.** Content is GitHub Markdown, read top to bottom in a natural order. A pack must read well in a plain text editor, on GitHub and in Obsidian.
- **Minimal YAML.** YAML is used only for the manifest, the skills list and a short front-matter block per item (ID, relations, metadata).
- **Light annotations.** Anything else the app needs (part and hint IDs, hint levels, sections) is an HTML comment at the end of a heading line. GitHub and Obsidian hide these comments.

## 2. Pack layout

```text
<pack>/
  pack.yaml                     # manifest (§ 3)
  skills/
    skills.yaml                 # skills (§ 4)
  chapters/
    01-reduction/
      index.md                  # chapter (§ 5)
      iterations.md             # exercise (§ 6)
      iterations.solution.md    # hints and solution of that exercise (§ 7)
```

- Only direct children are read. Each directory directly under `chapters/` is one chapter, and each `.md` file directly in a chapter directory is an item. A subdirectory inside a chapter directory is an error in v0. Other (non-`.md`) files in a chapter directory are ignored in v0.
- The pack directory may contain only `pack.yaml`, `skills/` and `chapters/`, and `chapters/` only chapter directories. Any other entry (for example a `README.md` at the pack root or a file directly under `chapters/`) is an error, reported with its path. Hidden entries count too: a macOS `.DS_Store` or a `.git` folder fails the load, so keep the pack in a subfolder of its repository and remove `.DS_Store` files.
- `skills/` and `chapters/` are optional: a pack without `chapters/` loads with no chapters.
- Every chapter directory must contain `index.md`. In a chapter directory, `index.md` is the chapter, a file ending in `.solution.md` is a solution file, and any other `.md` file is an exercise.
- Chapters are ordered by directory name and exercises by file name, comparing the UTF-8 names byte by byte (case-sensitive). Use a numeric prefix (`01-`, `02-`) to set the order.
- File and directory names give only the type and order. An item's identity is always its `id` (ADR-0013): renaming or moving a file keeps its ID.
- Naming a solution file after its exercise (`<name>.solution.md`) is a convention for authors. The link to the exercise is its `exercise` field (§ 7), not its file name.
- Files are UTF-8. Every `.md` item starts with a YAML front-matter block between `---` lines. The pack loader normalizes CRLF to LF when reading Markdown.
- Images (`assets/`) are not part of v0 (FR-CONTENT-09, M2).

### Headings and errors

These rules apply to every `.md` item and are the same for the parser (#5) and the validator (#34).

- **Errors.** Breaking a structural rule in § 2–8 (layout, front matter, headings, annotations, IDs) is an error, reported with the file and line (a layout error has no line and is reported with its path). A pack with errors does not load.
- **Structural headings.** Only ATX headings (`#` to `######`) at the document root give structure. Headings inside blockquotes, lists or other containers are ordinary content. A setext heading (text underlined with `===` or `---`) at the document root is an error.
- **Title.** The body has exactly one level-1 heading, and it is the first heading. Before it, only blank lines and author notes (§ 8) may appear.
- **No unclaimed content.** All content after the title belongs to the part of the item described in § 5–7. Content that no rule claims is an error, never silently dropped.
- Headings to which § 5–7 give no role (for example level 3 and below in an exercise, level 4 and below in a solution file) are ordinary content of the block they are in. An annotation on such a heading is misplaced (§ 8).

## 3. Manifest: `pack.yaml`

```yaml
format_version: 0
id: fr.prepa.pt.sample
version: '0.1.0'
title: Exemples de mathématiques en PT
language: fr
```

| Field | Required | Type | Meaning |
|---|---|---|---|
| `format_version` | yes | integer | Version of this format. `0` for v0. |
| `id` | yes | pack ID | Lowercase dotted slug, globally unique by convention (§ 8). |
| `version` | yes | string | Version of the pack content, quoted (for example `'0.1.0'`). |
| `title` | yes | string | Pack title. |
| `language` | yes | string | Content language as a BCP 47 tag (`fr`, `en`). It sets the tutor's reply language unless the learner overrides it ([ADR-0011](../adr/0011-i18n-english-french.md)). |
| `description` | no | string | One-paragraph summary. |
| `authors` | no | list of strings | Authors' names. |
| `subjects` | no | list of strings | Subject tags, such as `mathématiques` or `physique`. |
| `license` | no | SPDX identifier | Pack licence, chosen by the author; there is no default (FR-CONTENT-10). If absent, no licence is declared. |

## 4. Skills: `skills/skills.yaml`

```yaml
skills:
  - id: skill-theoreme-spectral
    label: Diagonaliser une matrice symétrique réelle
  - id: skill-iterations-matricielles
    label: Exploiter une diagonalisation pour étudier une suite
    prerequisites: [skill-theoreme-spectral]
```

| Field | Required | Meaning |
|---|---|---|
| `id` | yes | Item ID (§ 8). Convention: `skill-` prefix. |
| `label` | yes | Short label shown to learners, in the pack language. |
| `prerequisites` | no | List of skill IDs. |

The file may be absent if no item declares skills.

## 5. Chapter: `index.md`

```markdown
---
id: ch-reduction
skills: [skill-theoreme-spectral, skill-iterations-matricielles]
---
# Réduction des matrices symétriques

Ce chapitre relie la réduction des matrices symétriques réelles à l'étude de suites vectorielles.
```

Front matter: `id` (required), `skills` (optional list of skill IDs), `license` (optional, § 3). The level-1 heading is the chapter title; everything after it is the chapter introduction. Other headings in a chapter are ordinary content and take no annotation.

## 6. Exercise

```markdown
---
id: ex-iterations
skills: [skill-iterations-matricielles]
prerequisites: [skill-theoreme-spectral]
difficulty: 3
minutes: 20
---
# Itérations d'une matrice symétrique

Statement shared by all questions…

## Question 1 <!-- id=q1 -->
…

## Question 2 <!-- id=q2 -->
…
```

| Front matter | Required | Meaning |
|---|---|---|
| `id` | yes | Item ID (§ 8). |
| `skills` | no | Skill IDs this exercise trains. |
| `prerequisites` | no | IDs of skills or exercises in this pack to work on first. |
| `difficulty` | no | Integer from 1 (easiest) to 5. |
| `minutes` | no | Estimated working time in minutes (positive integer). |
| `subjects` | no | Subject tags (§ 3). |
| `license` | no | SPDX identifier; overrides the pack `license` (FR-CONTENT-10). |

Body:

- The level-1 heading is the exercise title.
- **Parts.** A level-2 heading annotated with `id=` starts a part (question). The part runs until the next level-2 heading or the end of the file. Content between the title and the first part is the statement shared by all parts.
- **Exercise with parts.** If any level-2 heading carries `id=`, every level-2 heading in the file must be an annotated part; an unannotated level-2 heading, before or after the first part, is an error.
- **Single question.** If no level-2 heading carries `id=`, the exercise is one question, addressed by the exercise ID. No part is created, and level-2 headings are ordinary content of the statement.
- The exercise file never contains hints or the solution.

## 7. Solution file: hints and solution

```markdown
---
id: sol-iterations
exercise: ex-iterations
---
# Indices et solution : itérations d'une matrice symétrique

## Indices <!-- section=hints -->

### Indice 1 <!-- id=hint-1 level=L1 -->
…

### Indice 2 <!-- id=hint-2 level=L2 -->
…

## Solution <!-- section=solution -->

### Question 1 <!-- part=q1 -->
…
```

Front matter: `id` (required), `exercise` (required: the ID of the exercise it belongs to), `license` (optional, § 3). Each exercise has at most one solution file. The link is one way, from the solution file to the exercise.

Body:

- The level-1 heading is a title for authors; the app does not need to show it. After it, only blank lines and author notes may appear before the first section.
- **Sections.** Every level-2 heading must carry `section=hints` or `section=solution`, and each value appears at most once. A section runs until the next level-2 heading or the end of the file. Both sections are optional; a file with hints but no `section=solution` means the exercise has no authored solution.
- **Hint ladder.** The `section=hints` section holds the hints. Only blank lines and author notes may appear before its first hint. Every level-3 heading in it must carry `id=` and `level=` and starts one hint, which runs until the next level-2 or level-3 heading or the end of the file. The heading text is a label for authors; learners see the hint's content.
  - `level` is `L1` (nudge), `L2` (strategy), `L3` (step) or `L4` (near-solution), as defined in POL-HINT-01 and ADR-0017.
  - Hints are shown in file order, one per request (POL-HINT-03). Levels must not decrease along the ladder. A ladder may skip a level or hold several hints at one level.
  - No hint may contain the final answer or a complete solution (POL-HINT-02).
  - Hint IDs are fragments of the **exercise**, not of the solution file: `hint-1` here is `ex-iterations#hint-1`.
- **Authored solution.** The `section=solution` section holds the authored solution. It is shown only after an explicit, confirmed learner action (POL-HINT-04). In it, a level-3 heading may carry `part=<part-id>` to mark which part it answers, or no annotation. In v0 the whole solution is revealed at once.

## 8. IDs and references (ADR-0013)

| What | Where | Pattern | Global reference |
|---|---|---|---|
| Pack | `id` in `pack.yaml` | `[a-z0-9-]+(\.[a-z0-9-]+)*` | `fr.prepa.pt.sample` |
| Chapter, exercise, solution, skill | `id` in front matter or `skills.yaml` | `[a-z0-9-]+` | `fr.prepa.pt.sample:ex-iterations` |
| Part, hint | `id=` annotation | `[a-z0-9-]+` | `fr.prepa.pt.sample:ex-iterations#q1`, `…:ex-iterations#hint-1` |

- Item IDs are unique within the pack across all item types. Duplicates are a hard error: the pack does not load.
- Part and hint IDs are unique within their exercise, across the exercise file and its solution file.
- Inside a pack, references use bare item IDs. In v0, references only point inside the same pack.
- Every referenced ID must exist. `exercise:` must name an exercise, `part=` a part of that exercise, `skills` and skill `prerequisites` skills.

### Annotation syntax

An annotation is an HTML comment at the end of a structural heading line (§ 2):

```markdown
### Indice 1 <!-- id=hint-1 level=L1 -->
```

**Annotation or author note.** An HTML comment is an annotation candidate when it ends the line of an ATX heading at the document root (only spaces may follow it) and its first whitespace-separated token starts with a lowercase key and `=` (`[a-z]+=`). Any other HTML comment, including one whose first token has no `=`, is an author note and is ignored.

An annotation candidate is checked as follows; any failure is an error (§ 2):

- Every token is a `key=value` pair: the key is lowercase letters, the value matches `[A-Za-z0-9-]+`, tokens are separated by spaces.
- Each key appears at most once.
- Each key is a v0 key and is allowed on that heading (table below). An annotation on a heading where no key is allowed, such as a level-1 heading, a chapter heading, a level-3 heading in an exercise or a level-4 heading in a solution file, is misplaced.
- Required keys are present.

| Key | Allowed on | Value |
|---|---|---|
| `id` | exercise level-2 heading (part), where it is required once the exercise has parts (§ 6); level-3 heading under `section=hints` (hint), where it is required | fragment ID |
| `level` | hint heading, where it is required | `L1` to `L4` |
| `section` | solution-file level-2 heading, where it is required | `hints` or `solution` |
| `part` | level-3 heading under `section=solution` (optional) | a part ID of the exercise |

Raw HTML other than comments is an error in v0, reported with the file and line. This covers HTML blocks and inline HTML such as `<br>` or `<b>`. Prose that happens to form a tag also counts, for example `<x>` in `a <x> b`. Write such a `<` as math (`$a<b$`) or as `&lt;`. Autolinks (`<https://…>`) and `<` in code or math are not HTML.

## 9. Markdown and math

- **Dialect.** [GitHub Flavored Markdown](https://github.github.com/gfm/) with dollar math, as rendered by GitHub.
- **Math.** LaTeX rendered with KaTeX (FR-CONTENT-02): `$…$` inline; for display math, put `$$` alone on the line before and the line after the formula. Use only commands KaTeX supports.
- **Escapes.** GitHub drops the backslash from Markdown-escapable sequences inside math: `\,` becomes `,` and `\{` becomes `{`. Use the spelled-out commands so a file renders the same everywhere: `\thinspace` (not `\,`), `\lbrace … \rbrace` (not `\{ … \}`), `\medspace`, `\thickspace`, `\negthinspace` (not `\:`, `\;`, `\!`).

## 10. Open refinement points

v0 is expected to change as real use cases are implemented. Known points:

1. **Per-question hints.** Hints belong to the whole exercise. A later version may let a hint target one part (for example `part=q2` on a hint heading).
2. **Annotation typos.** A comment whose first token does not start with `key=` (for example `<!-- Id=q1 -->`) is an author note (§ 8), so the typo is caught only when it leaves a structural heading unannotated (§ 6, § 7). The pack validator (#34, FR-CONTENT-06) could warn about such near-miss comments.
3. **Math escapes.** The `\,` and `\{` pitfall in § 9 is author guidance only; the validator could warn about it.
4. **Cross-pack references and `aliases`** (ADR-0013) are not in v0.
5. **Images and assets** arrive with FR-CONTENT-09 (M2).
6. **Strict unclaimed content.** Decided: content outside a known place is an error, not a warning (§ 2, § 6, § 7). Lisa proposed it as the v0 default and Dominique confirmed it.
