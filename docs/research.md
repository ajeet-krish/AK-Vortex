# AK-Vortex Research Notes

Last updated: 2026-11-23

## 2026-11-23 - Deterministic Guardrails Hardening (prose AGENTS.md -> mechanical enforcement)

Goal: convert prose agent instructions (AGENTS.md) into lint rules, hooks, tests, and
API boundaries, inspired by the Grok Bot approach (7 -> 167 lint rules; instructive
error messages addressed to LLM agents).

### Primary sources (Grok Bot / Lauren Tan)

- Lauren Tan (poteto), "All Code Is Slop (Except Mine)", AI Engineer, 2026-11-14:
  https://www.youtube.com/watch?v=O_zcc6Xl12g
  - Inverted pyramid of investment: (1) code/API design, (2) static analysis
    (lint/types/tests), (3) runtime + formal verification, (4) prose rules LAST.
  - Every correction to an agent -> deterministic check (lint rule / banned API /
    type / test), with error message that names the root-cause fix. Then DELETE the
    prose rule it replaces.
  - Rollout order: enable for NEW code first (ratchet), then a separate cleanup PR.
  - Banned React useEffect in product code (framework dirs exempt); banned ~99% of
    code comments (agents use comments as "justification ledger" for quick fixes);
    electron main/renderer import boundary enforced by dependency lint.
  - Runtime verification: feature map (site map of features from user's POV),
    reusable CLI tools inside skills to save tokens, review shrinks to artifacts
    (screenshots/videos/statecharts). ~70% of daily tokens go to verification.
  - Numbers (self-reported): ~11,000 team PRs/month, ~0.5% reverted, ~6 months of
    environment investment.
- thegrokbotguide.com tip "Turn each agent correction into a lint rule" (2026-11-14):
  https://thegrokbotguide.com/tips/every-correction-becomes-a-lint-rule/
  - Copyable prompt template: "turn this correction into a deterministic check...
    make the error message tell the next agent the root-cause fix... block new cases
    first, then propose a separate change that cleans up the old ones. Include a
    failing and a passing example and the check's output."
- mdflow.cz "Lint Rules Beat Rules Files for AI Coding Agents" (2026-11-18):
  https://mdflow.cz/blog/lint-rules-for-ai-coding-agents
  - Deterministic vs probabilistic corrections; "markdown as excuse ledger" failure;
    three examples (ban useEffect, directory boundary, agent-facing error messages).

### 1. C++ lint / static analysis

- clang-tidy check set for this repo (all stock):
  readability-identifier-naming (snake_case locals / PascalCase types /
  SCREAMING_SNAKE_CASE constants -> matches AGENTS.md Style Rules),
  readability-magic-numbers (+ IgnoredValues for lattice constants 9, 4, 3, 0.55),
  llvm-header-guard, misc-include-cleaner (clang-tidy IWYU analog) or standalone
  include-what-you-use, bugprone-narrowing-conversions, misc-const-correctness,
  readability-function-cognitive-complexity (flags giant LBM step functions),
  performance-*, modernize-*, clang-analyzer-*, openmp-use-default-none.
  Needs compile DB: CMAKE_EXPORT_COMPILE_COMMANDS=ON -> build/compile_commands.json.
- Custom checks WITHOUT building LLVM: query-based custom clang-tidy checks
  (clang.llvm.org/extra/clang-tidy/QueryBasedCustomChecks.html): YAML in .clang-tidy
  with Name / clang-query Query / Diagnostic{BindName, Message, Level}; run with
  --experimental-custom-checks; works in clangd with ExperimentalCustomChecks: true.
  Experimental in LLVM 24+; config structure may change. Good enough for
  agent-directed messages like "call to main() ... replace with run_case()".
- Full custom C++ checks: out-of-tree clang-tidy plugin (needs LLVM dev headers/libs;
  see oleksandrkvl.github.io/2020/10/06/building-clang-tidy-without-llvm.html).
  Heavier; reserve for AST-level rules queries cannot express.
- cppcheck (github.com/danmar/cppcheck): no compile flags needed -> ideal fast hook
  for header-only code; --enable=warning,style,performance,portability
  --error-exitcode=1 --template='{file}:{line}: {severity} {id} {message}';
  inline // cppcheck-suppress <id>; --suppress=missingIncludeSystem.
- Stricter types (header-only LBM): semantic strong typedefs for lattice index vs
  physical coordinate vs density vs velocity vs tau (kind-of-quantity wrappers,
  zero-cost if thin + inline; keep hot loops as double). Units libraries: mp-units
  (C++20, full dimensional analysis + dimensionless "kind" protection,
  mpusz/mp-units), Au (aurora-opensource/au, concise compiler errors),
  Boost.Units. LBM is lattice-unit (dimensionless) so the high-value target is
  SEMANTIC kinds (tau vs nu vs rho) + API-boundary checking in solver_c_api.h,
  not full physical units. static_assert/constexpr invariants (sum w_i == 1) as
  compile-time checks.

### 2. Pre-commit hook tooling

- pre-commit.com: Python, largest hook marketplace, per-file staging, SKIP=env,
  isolated envs, `pre-commit run --all-files`. Python already in repo (scripts/, pinn/).
- lefthook (Go): parallel, single binary, polyglot shell commands; JAX migrated from
  pre-commit for speed (github.com/jax-ml/jax/issues/32846). hk (jdx) is newer and
  benchmarked 1.3x faster than lefthook (hk.jdx.dev). husky = npm-only.
- Agents bypass hooks with `git commit --no-verify`: the REAL gate is CI
  (`pre-commit run --all-files` in .github/workflows/ci.yml) + optionally OpenCode
  plugin hooks (tool.before.* can block a tool call with exit code 2, i.e. stop the
  agent before a bad write/commit; see opencode.ai/docs/build/plugins and
  github.com/KristjanPikhof/OpenCode-Hooks).
- Recommendation: pre-commit as default (standard, marketplace, Python present);
  lefthook if hook latency becomes a problem. Keep pre-commit staged-file-fast
  (<5 s), put full-tree checks in CI.

### 3. React/TypeScript banned-pattern linting

- Flat config (eslint.config.js) + typescript-eslint strictTypeChecked.
- no-restricted-syntax with ESQuery selectors, each with a custom `message` -> the
  message is where to write the approved alternative for the next agent
  (eslint.org/docs/latest/rules/no-restricted-syntax; selector docs
  eslint.org/docs/latest/extend/selectors).
  e.g. selectors: ImportDeclaration[...] name='useEffect',
  CallExpression[callee.name='setTimeout'], requestAnimationFrame.
- Scope the ban like Grok Bot: files: ['cf-desktop/src/**'] with an override block
  re-enabling the pattern under src/framework/** (flat config per-directory overrides).
- Folder boundary enforcement: eslint-plugin-import no-restricted-paths (or
  dependency-cruiser) for UI <-> Tauri command layer separation; analog of Grok's
  electron main/renderer rule.
- Base: eslint-plugin-react-hooks (rules-of-hooks, exhaustive-deps);
  typescript-eslint: no-floating-promises, no-misused-promises,
  strict-boolean-expressions, consistent-type-imports, ban-ts-comment
  (allow @ts-expect-error with description only).
- Custom rule comment ban: sourceCode.getAllComments() in a Program visitor
  (eslint.org/docs/latest/extend/custom-rules).

### 4. Property-based testing in C++

- RapidCheck (github.com/emil-e/rapidcheck; maintained forks: YousicianGit/rapidcheck,
  shapr3d/rapidcheck): QuickCheck clone, generators + shrinking; extra/gtest.h gives
  RC_GTEST(...) integration with Google Test (BCR module lists GTest/GMock/Boost.Test
  integration). Examples: github.com/dubzzz/property-based-testing-cpp.
  Upstream is dormant -> vendor a fork via CMake FetchContent.
- LBM properties to encode (generate tau in [0.51,0.99], u_inflow in [0,0.05],
  grid 32..256, steps 100..1000):
  mass conservation |M(t)-M(0)|/M(0) <= 1e-10 (closed box),
  collision invariants sum_i f_i = rho and sum_i e_i f_i = rho*u to ~1e-14,
  rho > 0 everywhere, |u| < 0.1 lattice units (Ma < 0.1/1/sqrt(3)),
  no NaN/Inf after N steps, reflection symmetry for symmetric geometry/BC,
  sum w_i = 1, sum w_i e_i e_i = cs^2 = 1/3 (compile-time static_assert),
  equilibrium f_i >= 0 for |u| small.

### 5. Invariant/runtime harness + local performance gating

- Use the existing C API (src/solver_c_api.h) as the stable test boundary: GTest runs
  a 64x64 cavity for 500 steps, asserts conservation/positivity/NaN checks, reads
  forces.jsonl for bounded Cd.
- Local perf gate (no CI): hyperfine --warmup 3 --runs 10 --export-json
  run_new.json ./LBM_Cavity ...; compare median against benchmarks/baseline.json:
  fail if median_new / median_base > 1 + delta (delta 0.10-0.15 for laptops;
  Apple silicon thermal/noise variance -> median-of-N + tolerance, per-machine
  baseline JSON committed). google-benchmark --benchmark_out=format=json works for
  micro benchmarks inside lbm_test.cpp. jq-based comparator (see how2.sh hyperfine
  pattern) or small Python script; `prek` added such a workflow example (j178/prek).

### 6. Tauri v2 + React + deck.gl runtime verification on macOS

- Official macOS route: WebdriverIO @wdio/tauri-service with driverProvider
  'embedded' + tauri-plugin-wdio-webdriver (embedded WebDriver server runs INSIDE
  the app) -> works on Windows/Linux/macOS. tauri-driver driven directly supports
  only Windows/Linux (no WKWebView driver on macOS); CrabNebula fork = paid for macOS.
  Docs: v2.tauri.app/develop/tests/webdriver; webdriver.io/docs/desktop-testing/tauri.
  Provides browser.tauri.execute(), IPC mocking, log capture, screenshots.
- Fast renderer-only loop: WDIO "browser mode" runs the frontend in plain Chrome
  against the Vite dev server and intercepts invoke() -> no Tauri binary needed.
- Playwright alternative: for deck.gl/WebGL use channel: 'chromium' (new headless ->
  ANGLE Metal on Apple GPU); plain headless shell falls back to SwiftShader software
  rendering (may render blank/black for WebGL). Launch flags --use-gl=desktop/egl/
  swiftshader as fallback; expect(page).toHaveScreenshot() for review artifacts.
  No xvfb on macOS (X11-only); tauri dev opens a real window on this machine.
- Artifacts: write screenshots/videos into artifacts/ per change -> review shrinks
  to proof (Grok pattern).

### 7. Website static checks (docs/, 15+ pages)

- lychee (brew install lychee; rustutils.com/tools/lychee): fast async link checker
  for HTML/Markdown; `lychee --offline 'docs/**/*.html'` validates relative
  href/src (local image paths - the project's recurring Phase-7 bug class) without
  network; root/base flags map relative paths; can run in CI.
- Nu Html Checker (vnu, validator.github.io/validator): batch HTML/CSS/SVG validation
  `java -jar vnu.jar docs/*.html`; html5validator (svenkreiss/html5validator) wraps
  vnu for CI (exit 0 = valid).
- Custom Python (html.parser/BeautifulSoup) for project-specific rules: image paths
  against filesystem, sidebar nav consistency across all pages, no em dashes (AGENTS.md
  ban), required sections per case page, colormap convention strings.

### 8. Feature maps + statecharts as documentation artifacts

- feature-map.md: Grok Bot runtime-verification skills use a site map of every feature
  from the user's POV so shared vocabulary resolves "the thing in the left sidebar".
  Convention: one row per feature: ID | user-facing name | entry point (page/route)
  | states/controls | verification command. Keep vocabulary stable - lint scripts and
  test names reference these IDs.
- Statecharts: XState v5 machines are auditable programmatically (machine.getAllStates(),
  transition table) - machine definition doubles as spec; generate mermaid
  `stateDiagram-v2` blocks into markdown for human review (Stately editor + Stately
  MCP tools exist specifically to help agents model/reason about state machines,
  stately.ai). For plain React state, emit a stateDiagram from the component's state
  enum as a docs artifact. Audit checks: every state reachable, no dead transitions,
  error/empty/loading states exist per feature map row.

### 9. Comment ban enforcement

- Policy (Grok): ban ~99% of comments; keep license/SPDX headers and generated-file
  banners; API docs live in docstrings/Doxygen on PUBLIC declarations only;
  the lint error message itself replaces the comment's explanatory job.
- C++: no stock clang-tidy comment ban (comments are not AST nodes). Practical:
  small Python script (strip string literals, then regex // and /* */) with an
  allowlist: first N lines SPDX/ASCII-art header, `/* */` for section banners if
  wanted, DNP... Emit clang-tidy-style "file:line: error: ..." output with the
  instructive message. Note tension: bugprone-argument-comment relies on comments -
  disable it or allow `// arg:` comments explicitly.
- TS: custom ESLint rule via sourceCode.getAllComments() -> report(node, message)
  per comment; allow JSDoc only on exported API. Also typescript-eslint ban-ts-comment.
- Python: ruff (not a comment ban, but) PGH003 bans bare `# noqa` (suppression
  laundering); comment ban via same grep script; docstrings policy: keep
  public-API docstrings (they are the docs), ban inline justification comments.

### 10. Correction flywheel mechanics

- Loop: correction -> "can this be deterministic?" -> write check with agent-facing
  error message + failing/passing example -> enable as warn/ratchet on new code ->
  separate cleanup PR -> DELETE the prose rule/comment it replaces -> log in backlog.
- Ratchet/baseline tools: Android lint-baseline.xml (canonical precedent),
  imbue-ai/ratchets (monotonic decrease), MartinCastroAlvarez/agent-lint
  (ratcheting gate for AI-written code: new findings fail, baseline only tightens,
  catches suppressed tests/weakened configs), count-based warn->error promotion
  (meshmonitor WP3962 example), alint baseline mode (.alint-baseline.json).
- Backlog: docs/hardening-backlog.md table: ID | date corrected | pattern | check
  (lint/type/test/boundary) | location | status(warn/ratchet/error/deleted-prose).
  Triage criteria: recurring >= 2x? mechanically detectable without false positives?
  deterministic fix message available? Burn-down = open rows; promote warn->error
  when count reaches 0.
