# AK-Vortex Agent-Forward Solver Requirements

Status: final requirements from the product-manager interview, with the open
decisions resolved by the implementation lead on 2026-12-18. Requirements only;
no design or code in this document.

Baseline: v3.0.0-alpha.1 workspace: `vortex-ir`, `vortex-lbm`, `vortex-cli`,
`vortex-compressible`, and the FSI export interface.

## Definition

An agent-forward solver is a solver whose primary user is an engineer working
through an AI agent, and whose contract guarantees that the agent can discover
capabilities, prepare and validate inputs, predict cost and applicability,
obtain approval, run safely, explain what happened, report whether results are
trustworthy, and recommend evidence-backed next steps without reading solver
source or inventing facts.

Persons: engineer (primary, approves runs and consumes results), agent
(external LLM with shell access), reviewer or auditor (checks provenance and
reproducibility).

## Resolved decisions

- Deliverable: requirements first; implementation follows.
- Reference tasks: RT-1 3D wing drag and L/D polar (done: time-averaged Cd/Cl,
  trust verdict, polar artifact); RT-2 duct pressure-loss K (done: K plus mass
  balance verdict); RT-3 selected as the supersonic boundary case
  (`bench_3d_sphere_m20`, compressible FVM Mach 2.0) with thermal 2D contract
  disclosure tests still required.
- Success: a domain engineer with no repository knowledge completes the
  reference tasks with zero source reading and zero unexplained outcomes. Every
  result has a verdict plus evidence. Worst failure order: silent wrong result,
  then false refusal, then slowness.
- Autonomy: the agent may inspect, validate, plan, author or edit cases, and
  prepare sweeps. Explicit engineer approval is required before every run.
  Destructive actions, `--unthrottled`, and export or sharing each require
  explicit approval. Approval must be possible from a bounded plan summary.
- Explanation: structured diagnostics, status and verify surfaces, and
  deliverable status are solver outputs; agent narrates and must not invent.
- Verification: every run reports convergence versus step cap, mass and
  momentum balance, force convergence with steady versus oscillatory handling,
  and backend disclosure. Verdicts: `converged`, `not_converged`,
  `indeterminate`, `failed_checks`. A step-capped run is never converged. An
  oscillatory case is never declared steady from residual alone. Tolerances
  default per case class, may be overridden in case or job, and overrides are
  recorded. Grid independence and benchmark comparison are advisory (P1).
- Known blockers: disclose and gate. Outlet mass drift on step and orifice is
  fixed with non-equilibrium extrapolation, global mass correction and
  regression assertions; GPU/CPU parity gate is enabled for lid cavities and
  channel flow stays declined with the reason disclosed. Nothing is silently ok.
- Envelope: incompressible LBM and thermal Mach <= 0.3; compressible FVM Mach
  0.5 to 5.0; FSI export is contract boundary only in this release. Outside the
  envelope refuses unless `allow_outside_envelope` is set and recorded. 2D
  limits are flagged.
- Inputs: JSON CaseDocument plus CAD (STL/STEP where supported); SI units at
  the interface with explicit lattice conventions in the result; validation
  rejects implausible ranges and missing references. Natural-language to case
  stays with the external agent.
- Outputs: mandatory per run are result.json, field snapshot, VTK or documented
  binary, and history.jsonl (step, residual, max speed, mass, cd, cl; sampled
  each 250-step chunk including first and final steps). Default plots are
  generated from the plot catalog and never block core results.
- Platforms: Apple Silicon first and portable core; Linux best effort for the
  Rust workspace and web CI; Windows not tested or claimed. Detached runs are
  queried from disk in one call. Clean stop writes partial artifacts. Resume or
  continue from snapshot is unsupported and stated. ETA is best effort or
  unknown. No hard run-duration cap beyond budgets and timeout.
- Interfaces: generic shell-capable agent and Claude Code or Codex style CLIs
  without MCP. MCP remains a documented optional P2 interface.

## Default tolerances (resolved)

| Check | Default | Override key |
| :--- | :--- | :--- |
| Final residual | <= 1.0e-3 | `checks.residual_tol` |
| Mass drift (internal channel) | <= 2 percent | `checks.mass_drift_tol` |
| Mass drift (external, compressible, thermal) | <= 10 percent | `checks.mass_drift_tol` |
| Force window drift | <= 2 percent | `checks.force_drift_tol` |
| Force averaging window | last 20 percent, minimum 4 samples | `checks.force_window_fraction`, `checks.min_force_samples` |
| Oscillatory amplitude ratio | > 0.05 half range over mean | `checks.oscillatory_amplitude_ratio` |

Overrides may be set in `case.checks` or `job.checks`; every override appears
in `result.json` under `verification.policy.overrides` and in the criterion
text.

## User stories

- US-01 Discover safely: one small call or skill document gives commands,
  schema versions, exit codes, analyses, envelopes and artifact layout.
- US-02 Prepare a valid case: agent authors or edits; validation rejects bad
  inputs before compute with field and fix.
- US-03 Preflight and approve: engineer reviews grid, cost, backend,
  assumptions, envelope, deliverables and warnings, then approves that plan.
- US-04 Run only with approval: no run, batch job or sweep point starts without
  explicit recorded approval.
- US-05 Query status and verification from disk: one bounded call gives phase,
  progress, verdict, diagnostics, actions and artifacts, including fresh
  sessions.
- US-06 Know whether the result is trustworthy: each check has value,
  threshold and pass or fail; no silent ok.
- US-07 Interpret results correctly: units, lattice conversions, sign
  conventions, references, averaging window, dimension and models are recorded.
- US-08 Know whether I got what I asked for: deliverables report satisfied,
  not_satisfied or blocked with reason and artifact.
- US-09 Get next steps and plots: evidence-backed diagnostics with exact
  commands where automatable; default plots from a published catalog.
- US-10 Recover from failure: stable code, message, hint and partial artifacts.
- US-11 Audit and reproduce: provenance reconstructs the run from a run id;
  resume is explicitly unsupported.
- US-12 Compare approved sweeps: per-point verdicts and approval status.
- US-13 Hit the incompressible or thermal boundary honestly.
- US-14 See compressible and FSI boundaries clearly.

## Acceptance criteria

P0 for trust: AC-01 capability discovery under 2 KB; AC-02 machine-readable
code registry with severity, template, evidence, action and exit code, tested;
AC-03 exit-path coverage; AC-04 validation before allocation with 20-fixture
corpus; AC-05 plan verdict, estimate, basis, suggested grid, applicability
without allocation; AC-06 declared envelope refusal or recorded override;
AC-07 approval tied to exact plan hash (case, steps, budget, backend, analysis,
output path); AC-08 bounded plan basis; AC-09 approval freshness and separate
gates; AC-10 status/verify from disk; AC-11 clean cancellation; AC-12 resume
unsupported refusal; AC-13 mandatory history; AC-14 ETA best effort or unknown;
AC-15 execution outcome separated from verification verdict with check list;
AC-16 step cap never converged; AC-17 oscillatory handling; AC-18 mass and
momentum balance with drift and gating; AC-19 force convergence criterion and
limits; AC-20 tolerance overrides recorded; AC-22 backend disclosure;
AC-23 conventions record; AC-24 deliverable status; AC-25 mandatory outputs
open in ParaView and Python; AC-27 explanation completeness; AC-28 diagnostics
with evidence and actions; AC-29 compact structured failure contract;
AC-30 provenance and determinism; AC-33 compressible and FSI contract
disclosure; AC-34 reference task completion gate.

P1 for ease: AC-21 advisory benchmark and grid-independence reporting; AC-26
plot catalog and non-blocking default plots; AC-31 batch and sweep per-point
verdicts and approvals; AC-32 clean retention and live protection; AC-35
generic shell and CLI agents without MCP.

## Edge cases

Approval missing, stale or for a different plan refuses before allocation.
Unapproved sweep points are skipped and named. Unauthorized delete, overwrite,
unthrottled, export or share refuses. Step limit reached is not_converged or
indeterminate. Residual small with oscillating forces is not steady. Mid-run
divergence writes partial snapshot, records step and metric, marks untrusted.
Mass drift over tolerance is failed_checks or untrusted. Resume request gets an
explicit unsupported refusal. Out-of-envelope flow refuses or requires recorded
override. 2D limitation is flagged. Missing compressible or FSI inputs are
blocked deliverables. GPU declined is disclosed. Live output directory is never
overwritten; stale ownership recovers with a diagnostic. Over-budget grid
refuses with largest fitting grid. Timeout or cancel at any point writes
partial artifacts and cancelled result. All-solid or zero-flow domains are
flagged suspicious. Degenerate geometry is a validation error. Unit confusion
or missing references are rejected or declared. Fresh session with only a run
id reconstructs status and verdict. Batch continues past failures and names
them. Plot generation failure is non-blocking. Unknown run id returns compact
refusal with candidates.

## Scope

In scope: agent-facing contract of the v3.0.0-alpha.1 workspace including
`vortex-ir`, `vortex-lbm`, `vortex-cli`, `vortex-compressible`, and the FSI
export interface; discovery, validation, planning, approval gating, budgeted
execution, status and verify, cancellation, provenance, retention, verification
verdicts, conservation and force checks, tolerance overrides, backend and
blocker disclosure, envelopes, result semantics, deliverables, plot catalog,
diagnostics, actions, reference tasks, skill and docs drift checks, generic
shell and CLI agents.

Explicit non-goals: LLM or prompt logic, natural-language-to-case inside the
solver, chat UI, graphical application, interactive meshing, geometry editor,
certification or regulatory V&V, guarantees outside the declared envelope,
commercial CFD replacement, new physics beyond Q1 and Q7, resume or
continue-from-snapshot (explicitly unsupported), mandatory MCP server, cloud or
cluster orchestration, multi-user server, website visual design.

## Priority and open items

P0: discovery, registry, validation, planning, envelope disclosure, approval
checkpoint and gates, status/verify from disk, clean stop, resume exclusion,
verification verdict and checks, mandatory outputs and history, conventions,
deliverables, explanation, diagnostics, provenance, determinism, compressible
and FSI disclosure, RT-3 gate.

P1: benchmark and grid-independence advisory checks, plot catalog and default
plots, batch/sweep verdicts and approvals, retention protection, MCP optional
at P2.

Open items: exact third reference task execution record for supersonic case;
secondary platform enumeration beyond Apple Silicon first and Linux CI best
effort; approval representation is a CLI plan hash plus recorded approval, not
a signature or external approval service.
