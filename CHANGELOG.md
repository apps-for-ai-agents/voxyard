# Changelog

## 0.1.0 (unreleased)

First release.

- A seeded voxel world with hills, water, caves, ores and trees; 37 block types with their own names, colours and procedural textures, including ashlar, dark planks, roof tiles, mossy rubble, timber framing, hay and path for castles and villages. Common Minecraft block ids (`oak_planks`, `stone_bricks`, `grass_block`, ...) are accepted as aliases, and an unknown name gets a "did you mean".
- An avatar with fixed-point physics: walk, jump, fall, swim, climb; creative and survival modes with crafting. Several agents in one world from the CLI (`--agent`) and MCP (`agent`).
- A text action language and observations for agents, through the `voxyard` CLI and an MCP server over stdio. `survey` gives a wide height map and flat building sites; `tp` and `goto` say where they ended and why.
- Build checks with coordinates and fixes: roof holes, unreachable doors, a top floor nobody can reach, unsupported spans, steep stairs, dark rooms, floating structures, blueprint diffs. Every fix is tried on a copy of the world first; in creative mode it runs from wherever the agent stands. `check --fix` (MCP `apply_fixes`) applies them. Castles with merlons, courtyards, wall walks and whole towns pass, and a 30,000-block town checks in under a second; thirteen worlds built by Claude in real sessions are regression tests.
- A ray-traced PNG renderer (sun shadows, ambient occlusion, sky, water) and a browser viewer (WebAssembly and WebGL) that replays every build step with the check result on screen and marks the errors in the scene.
- Deterministic: pinned world hashes are tested on Linux, Windows and macOS.
