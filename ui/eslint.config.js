import js from "@eslint/js";
import { defineConfig, globalIgnores } from "eslint/config";
import reactHooks from "eslint-plugin-react-hooks";
import globals from "globals";
import tseslint from "typescript-eslint";

const tauriBoundary = "Import Tauri only from ui/src/api/tauri/.";
const tauriSource = String.raw`[value=/^@tauri-apps\x2f/]`;
const tauriTemplate = String.raw`TemplateElement[value.cooked=/^@tauri-apps\x2f/]`;

export default defineConfig([
  globalIgnores(["dist", "dist-contract"]),
  js.configs.recommended,
  tseslint.configs.recommended,
  reactHooks.configs.flat.recommended,
  {
    files: ["src/**/*.{ts,tsx}"],
    languageOptions: { globals: globals.browser },
  },
  {
    files: ["scripts/**", "test/**", "tests/**", "vite.config.ts"],
    languageOptions: { globals: globals.node },
  },
  {
    // The adapter and its tests.
    ignores: ["src/api/tauri/**", "tests/tauri/**", "tests/tauri-adapter.test.mjs"],
    rules: {
      "no-restricted-imports": ["error", {
        patterns: [{ group: ["@tauri-apps/*"], message: tauriBoundary }],
      }],
      "no-restricted-syntax": ["error",
        ...[
          `ImportExpression > Literal.source${tauriSource}`,
          `ImportExpression > TemplateLiteral.source > ${tauriTemplate}`,
          `CallExpression[callee.name="require"] > Literal.arguments${tauriSource}`,
          `CallExpression[callee.name="require"] > TemplateLiteral.arguments > ${tauriTemplate}`,
          `TSExternalModuleReference > Literal${tauriSource}`,
          `TSImportType Literal${tauriSource}`,
        ].map(selector => ({ selector, message: tauriBoundary })),
      ],
    },
  },
]);
