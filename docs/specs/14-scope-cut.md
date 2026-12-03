# 14 · Scope cut

## Goal
The app and the docs match the GUI-only scope decided on 2026-12-04 (plan D8).

## Depends on
05 (the Export button), 07

## Scope
- Remove the disabled **Export** button ("Coming soon") from the details pane in `data/resources/ui/window.ui`. Apply and Delete stay.
- Docs:
  - mark S08 and S09 `dropped`, with a banner on their specs;
  - delete `docs/specs/90-roadmap-unsplash.md`;
  - update the plan, the brief and `AGENTS.md`;
  - remove the `.duality` and CLI items from specs 10 and 11.

## Out of scope
- Any other UI change

## Tasks
1. [x] Remove the Export button. Done when the build and the four checks pass.
2. [x] Update the docs for D8

## Acceptance criteria
- [x] The details pane shows only Apply and Delete (checked by hand)
- [x] No doc still plans a CLI, `.duality` archives or Unsplash

## Decisions
- **Scope cut** (2026-12-04, user decision): no CLI, no `.duality` import/export and no Unsplash integration, to keep Duality small and less prone to bugs. Specs 08 and 09 are kept for the record. The Unsplash roadmap spec is deleted, since it was never a plan step.
