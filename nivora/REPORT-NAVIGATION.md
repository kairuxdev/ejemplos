# Nivora navigation report

## Changes

- Replaced numeric tab IDs with a typed Tab enum.
- Missions shows the overview, Worlds provides direct planet selection, Research shows instruments, and Journal shows notes for the selected world.
- Switching or reselecting a tab scrolls to the top. World selection, playback and speed remain shared.
- Retained animation boundaries are created only for mounted instrument cards.

## Verification

- `cargo test --release --locked --offline` passed 5 tests. Two optional tests remain ignored (animation benchmark and preview export).
- `cargo build --release --locked --offline` passed.
- Linux native windows were launched with CPU and GPU preferences. X11 synthetic button events switched through all four tabs, and window captures were inspected.
- The GPU preference can fall back to CPU. This check did not independently confirm Vulkan presentation.
- Automated runtime tests cover repeated navigation, scrolling, animation, resizing and shared state.

## Scope

Changes are confined to Nivora. No Kairux engine changes were made.
