# Handoff · BR-09 ready for review

## Next session focus

Review [BR-09](plan/COORDINATED-WORK.md#br-09) against [T12 and T18](plan/REVIEW-BR-09.md). Start with `cargo test --offline --locked -p branchraft-orchestrator --test coordination memory::`. Expect five cases. Pay particular attention to the acknowledgement gate after expiry and to the frozen patch after restart.

## Context

- The owner asked for BR-08 review and push, then BR-09 on its own branch. The [BR-08 correction](plan/REVIEW-BR-08.md#br-09-takeover-review) passed the offline suite and was pushed as `cf37a76` on `work/br-08-providers`.
- Memory owns `work/br-09-memory` from that base. The verified implementation is `63c3ded` followed by documentation. Resolve HEAD for the final revision. The starting tree was clean. No pending implementation edits or second writer. Keep both main branches unchanged.
- Use [warm caches](docs/FOUNDATION.md). The original Mac can run `source ../../work/br-tools/env.sh` in Bash. The handoff feature serves the planning CLI and scoped MCP bridge. The editor workflow is unchanged.

## Progress

- The [walkthrough](docs/MEMORY-GUIDE.md) covers owner decisions, provider-neutral briefings, expiry, quota preservation and a local Markdown preview. [Migration 010](crates/store/migrations/010_memory.sql) tracks exact run inputs. [D15](docs/DECISIONS.md) requires linked proofs to go stale on effective changes.
- The backup regression was corrected. On the tested implementation `bash scripts/check-offline-macos.sh` passed 107 Rust tests, one doctest, 14 Node tests and two clean regenerations. `npm run test:host` passed and captured 28 images. See [review evidence](plan/REVIEW-BR-09.md) for the CLI smoke run and limitations.
- Never assume a handoff authorizes another writer. Inspect the preview for sensitive content. Existing backups remain. No live model, check runner or replacement process ran.

## Board

[BR-10](plan/COORDINATED-WORK.md#br-10) is next in sequence after review. It covers explainable routing and cost reports. BR-11 also has its prerequisites. BR-12 still depends on BR-09 acceptance and BR-11.
