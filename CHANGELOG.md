# Changelog

## 0.1.0 (2026-12-22)

First release.

- A seeded voxel world with hills, water, caves, ores and trees; 30 block types with their own names, colours and procedural textures.
- An avatar with fixed-point physics: walk, jump, fall, swim, climb; creative and survival modes with crafting.
- A text action language and observations for agents, through the `voxyard` CLI and an MCP server over stdio.
- Build checks with coordinates and runnable fixes: roof holes, unreachable doors, unsupported spans, steep stairs, dark rooms, floating structures, blueprint diffs. Text or JSON.
- PNG renderer and a browser viewer (WebAssembly) that replays every build step.
- Deterministic: pinned world hashes are tested on Linux, Windows and macOS.
