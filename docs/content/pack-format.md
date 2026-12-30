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

- Each directory under `chapters/` is one chapter. Chapters are ordered by directory name; use a numeric prefix (`01-`, `02-`) to set the order.
- In a chapter directory, `index.md` is the chapter, a file ending in `.solution.md` is a solution file, and any other `.md` file is an exercise. Exercises are ordered by file name.
- File and directory names give only the type and order. An item's identity is always its `id` (ADR-0013): renaming or moving a file keeps its ID.
- Naming a solution file after its exercise (`<name>.solution.md`) is a convention for authors. The link to the exercise is its `exercise` field (§ 7), not its file name.
- Files are UTF-8. Every `.md` item starts with a YAML front-matter block between `---` lines.
- Images (`assets/`) are not part of v0 (FR-CONTENT-09, M2).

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

Front matter: `id` (required), `skills` (optional list of skill IDs), `license` (optional, § 3). The first level-1 heading is the chapter title; the rest of the body is the chapter introduction.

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

- The first level-1 heading is the exercise title.
- **Parts.** A level-2 heading annotated with `id=` starts a part (question). The part runs until the next level-1 or level-2 heading. Text before the first part is the statement shared by all parts. An exercise without annotated parts is a single question.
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

- The first level-1 heading is a title for authors; the app does not need to show it.
- **Hint ladder.** The level-2 heading annotated `section=hints` holds the hints. Each level-3 heading in it, annotated with `id=` and `level=`, starts one hint, which runs until the next heading of level 1, 2 or 3. The heading text is a label for authors; learners see the hint's content.
  - `level` is `L1` (nudge), `L2` (strategy), `L3` (step) or `L4` (near-solution), as defined in POL-HINT-01 and ADR-0017.
  - Hints are shown in file order, one per request (POL-HINT-03). Levels must not decrease along the ladder. A ladder may skip a level or hold several hints at one level.
  - No hint may contain the final answer or a complete solution (POL-HINT-02).
  - Hint IDs are fragments of the **exercise**, not of the solution file: `hint-1` here is `ex-iterations#hint-1`.
- **Authored solution.** The level-2 heading annotated `section=solution` holds the authored solution, which runs until the next level-1 or level-2 heading. It is shown only after an explicit, confirmed learner action (POL-HINT-04). In it, a level-3 heading may carry `part=<part-id>` to mark which part it answers. In v0 the whole solution is revealed at once.
- Both sections are optional and appear at most once. A file with hints but no `section=solution` means the exercise has no authored solution. The app ignores content outside these sections.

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

An annotation is an HTML comment at the end of an ATX heading line (`#` to `######`):

```markdown
### Indice 1 <!-- id=hint-1 level=L1 -->
```

The comment holds space-separated `key=value` pairs. Keys are lowercase letters; values match `[A-Za-z0-9-]+`. v0 keys:

| Key | Allowed on | Value |
|---|---|---|
| `id` | exercise level-2 heading (part); level-3 heading under `section=hints` (hint) | fragment ID |
| `level` | hint heading, where it is required | `L1` to `L4` |
| `section` | level-2 heading in a solution file | `hints` or `solution` |
| `part` | level-3 heading under `section=solution` | a part ID of the exercise |

Unknown keys, misplaced annotations and missing required keys are errors. Other HTML comments are author notes and are ignored. Other raw HTML is not supported in v0.

## 9. Markdown and math

- **Dialect.** [GitHub Flavored Markdown](https://github.github.com/gfm/) with dollar math, as rendered by GitHub.
- **Math.** LaTeX rendered with KaTeX (FR-CONTENT-02): `$…$` inline; for display math, put `$$` alone on the line before and the line after the formula. Use only commands KaTeX supports.
- **Escapes.** GitHub drops the backslash from Markdown-escapable sequences inside math: `\,` becomes `,` and `\{` becomes `{`. Use the spelled-out commands so a file renders the same everywhere: `\thinspace` (not `\,`), `\lbrace … \rbrace` (not `\{ … \}`), `\medspace`, `\thickspace`, `\negthinspace` (not `\:`, `\;`, `\!`).

## 10. Open refinement points

v0 is expected to change as real use cases are implemented. Known points:

1. **Per-question hints.** Hints belong to the whole exercise. A later version may let a hint target one part (for example `part=q2` on a hint heading).
2. **Annotation typos.** A mistyped annotation looks like an ordinary HTML comment, so nothing shows it until the pack validator (#34, FR-CONTENT-06) reports it.
3. **Math escapes.** The `\,` and `\{` pitfall in § 9 is author guidance only; the validator could warn about it.
4. **Cross-pack references and `aliases`** (ADR-0013) are not in v0.
5. **Images and assets** arrive with FR-CONTENT-09 (M2).
