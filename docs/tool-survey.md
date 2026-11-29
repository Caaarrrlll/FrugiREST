# Tool survey: Postman, Insomnia, Bruno

Phase 0 survey (2026-11-29) of the clients FrugiREST is compared with, focused on request
chaining / workflows and on the visual look. Sources are linked at the end; where a claim
could not be confirmed from a tool's own documentation it says so.

## Workflows and request chaining

| | Postman | Insomnia | Bruno |
|---|---|---|---|
| Visual workflow canvas | **Yes: Postman Flows** | No (none found in docs or 2026 comparisons) | Not confirmed (only a Postman-authored comparison page mentions "Flows"; nothing in Bruno's own docs) |
| Chaining without code | Flows blocks and connections | Response references: a request field refers to a value from another request's response (e.g. a login token) | No; chaining is done in scripts |
| Chaining with code | Pre-request / test scripts | Scripts | `bru.runRequest()`, `bru.sendRequest()`, `bru.runner.setNextRequest()` in post-request or test scripts |
| Collection runner | Yes | Yes | Yes, plus a CLI for CI |
| Pricing of the workflow feature | Credit-based since 2026: each plan includes monthly credits; an HTTP Request block costs 0 credits locally, 1 in the cloud | n/a | n/a |

**Postman Flows in brief:** an infinite canvas of blocks (data blocks, and blocks that do
something, such as send a request) joined by connections. Flows can be reused as blocks inside
other flows, deployed to receive HTTP requests and return responses, and stored in Git. AI
blocks exist. Cloud execution consumes credits.

**What this means for FrugiREST (Phase 3 workflows):**

- None of the free / local-first tools has a visual workflow canvas, so Phase 3 would fill a
  real gap rather than copy a common feature.
- Insomnia's response references are the best "no code" chaining model in the alternatives:
  a field says "take `$.token` from the latest response of *Login*". Worth having in Phase 3
  step 1 before any canvas, and it covers the most common case (auth tokens).
- Keep it local: Flows' credit model and cloud execution are the kind of thing users of
  Insomnia/Bruno move away from. Our workflows run locally, from plain files in the space.
- Bruno's script-based chaining is powerful but needs code; we defer scripting (Phase 6), so
  chaining must work without it.

## Visual look

The owner prefers the look of **Bruno and Insomnia** over Postman. Common traits to aim for
(general observations of the current apps, to be checked against them when designing Phase 1):

- **Three panes, little chrome:** collection tree on the left, request editor in the middle,
  response on the right (or below), with tabs for open requests. Postman surrounds this with
  workspace, team, API and cloud navigation; Insomnia and Bruno mostly don't.
- **Quiet styling:** flat, neutral surfaces with a single accent colour; method shown as a
  short coloured label next to each request in the tree.
- **Dark theme as a first-class theme**, not an afterthought.
- **Environment picker always visible** near the top, which matches our Phase 1 goal.
- **No sign-in wall:** Bruno opens straight to local collections; this matches our local-first
  principle.

## Sources

- [Postman Flows overview](https://learning.postman.com/docs/postman-flows/overview)
- [Postman Flows: building flows](https://learning.postman.com/docs/postman-flows/build-flows/overview.md)
- [Postman Flows usage and credits](https://learning.postman.com/docs/billing/flows-usage)
- [Postman Flows product page](https://getpostman.com/product/flows)
- [Insomnia: essential REST client (API7)](https://api7.ai/learning-center/api-101/insomnia-rest-client-for-debugging)
- [Insomnia vs Postman 2026 (Abstracta)](https://abstracta.us/blog/testing-tools/insomnia-vs-postman)
- [Insomnia alternative comparison (DEV Community, vendor-authored)](https://dev.to/hassann/the-best-insomnia-alternative-5015)
- [Insomnia on GitHub](https://github.com/Kong/insomnia)
- [Bruno docs: request chaining](https://docs.usebruno.com/testing/script/request-chaining)
- [Bruno changelog](https://usebruno.com/changelog)
- [Postman vs Bruno (Postman-authored)](https://www.postman.com/alternatives/postman-vs-bruno/)
