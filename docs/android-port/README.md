# Android port of the split game code

Nothing on this branch has been compiled for Android yet. The Android hooks from the old `game.rs` were
moved into upstream's split files by merging function by function.

Not carried over, to revisit after the build works:

- Performance work: entity and weather culling, upload budgeting, menu blur cache, biome and outline caches.
- Calls into the old content-mod system (upstream replaced it with native mods).
- Safe-area insets on HUD layers, the jump-height tweak, preloaded sound registry, extra loading-screen steps.
- The forced graphics API on renderer rebuilds (`renderer_for`).
