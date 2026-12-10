# Harness processes

Diagrams of the processes the harness defines. They are a map, not the rule: the files named in each section define the
process, and the prose wins if the two disagree. Keep the diagrams current: a pull request that changes one of these
processes updates its diagram.

`/propose-feature` and the review loop are procedures with decisions, so they get flowcharts; a pull request holds a
state, so it gets a state diagram. The diagrams are hand-drawn SVG files in `docs/processes/`; edit the SVG when the
process changes.

## Legend

![Legend: grey start or inactive state, purple state or step, green goal reached, red stop for the user, amber diamond decision, arrow transition](processes/legend.svg)

## `/propose-feature`

Defined in the skill `propose-feature` and `AGENTS.md` ("Plans"). The prose wins.

![/propose-feature flowchart](processes/propose-feature.svg)

## Review loop

Defined in the skill `review-loop` and `AGENTS.md` ("Review loop"). Agent-written issue texts go through the same loop,
with the issue text in place of the diff. The prose wins.

![Review loop flowchart](processes/review-loop.svg)

## Pull request lifecycle

Defined in `AGENTS.md` ("Formats", "Security"), the skill `review-loop` ("After the loop") and the skill
`propose-feature` (steps 6 and 7). The prose wins.

![Pull request lifecycle](processes/pull-request-lifecycle.svg)

The agent never merges, approves or pushes to `main`.
