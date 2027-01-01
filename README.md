# voxyard: Minecraft for AI agents

A voxel world for AI agents in one 1.6 MB file (a Minecraft server with Java is 372 MB), with a check that tells the agent what is wrong with its build, where, and the actions that fix it. It is also an MCP server: give Claude Code or any other MCP client one sentence and it builds there, with no Java, game server or account to set up.

*Not an official Minecraft product; not associated with Mojang or Microsoft.*

![Claude Code gets one sentence and builds a medieval town with a castle, church, market and bridge in voxyard; its check fails on a dark room in the castle, the agent places torches, then the camera orbits the finished town](demo/hero.gif)

*One sentence to Claude Code (Opus 5.6) with nothing but voxyard's MCP tools; it wrote all 25 blueprints itself. 4 min 50 s, $1.58, 51 tool calls. The frames replay the session's own steps and check results: its first check, near the end, found a room in the castle with no light; it placed torches and the next check passed. [Full transcript](demo/gallery/town/transcript.md) · [open the town in your browser](https://apps-for-ai-agents.github.io/voxyard/?world=town.vxy)*

## Is voxyard a Minecraft alternative for AI agents?

For building, yes; for playing Minecraft, no. voxyard is not Minecraft, and not a Minecraft client, server or mod: it has no mobs, redstone, multiplayer networking, flowing water or survival hunger. It keeps the building: terrain, 37 blocks, an avatar with physics, basic crafting, and a check that reads the finished build (roof holes, doors nobody can reach, dark rooms, unsupported spans) and answers with coordinates and a fix. A Minecraft MCP server lets an agent drive a bot inside a running Minecraft game; voxyard is the world and the MCP server in one program, so there is nothing else to start. It runs on Linux, macOS and Windows (1.6 MB on Linux, 1.2 MB on an Apple Silicon Mac) and installs with one `curl` line or `cargo install`, as shown under [Install](#install). If you want bots playing in a real Minecraft world, use Mindcraft, Voyager or a Minecraft MCP server.

## Try it

- **In the browser, 10 seconds:** [replay the town above](https://apps-for-ai-agents.github.io/voxyard/?world=town.vxy), step by step, with the check result on screen. Drag to orbit.
- **With your agent, 1 minute:** voxyard is an MCP server, the plug-in format Claude Code, Cursor, Codex and other agents use to give a model tools. On an Apple Silicon Mac (lines for Linux, Windows and Intel Macs are under Install):

```sh
curl -sSL https://github.com/apps-for-ai-agents/voxyard/releases/latest/download/voxyard-macos-arm64.tar.gz | tar xz --strip-components=1 voxyard-macos-arm64/voxyard
./voxyard new world.vxy --seed 3
claude mcp add voxyard -- "$PWD/voxyard" mcp "$PWD/world.vxy"
claude "Build a lighthouse on the coast, then show me a picture."
```

Any MCP client works the same way; there is nothing else to run, no server, Java or account.

## Gallery

Each build is one sentence to Claude Code (Opus 5.6) in an empty folder with only the voxyard MCP tools. Click a picture for the transcript.

| | |
|---|---|
| [![A medieval town at golden hour: a castle with blue roofs and red flags, a church bell tower, a market and half-timbered houses with colourful roofs](demo/gallery/town/town.jpg)](demo/gallery/town/transcript.md) | [![A grey stone castle with a tall keep, four corner towers with orange roofs and a moat, on a terraced green hill](demo/gallery/castle/castle.jpg)](demo/gallery/castle/transcript.md) |
| *"Build a medieval town on the hill by the lake: a castle with towers at the top, houses with colorful roofs on the slope below it, a market square with a well, a church with a bell tower, and a bridge over the water, then show me a picture."* 4 min 50 s, $1.58, 51 tool calls, 30,347 blocks. Check: PASS. [Open in the browser](https://apps-for-ai-agents.github.io/voxyard/?world=town.vxy) | *"Build a fortified castle on the highest hill nearby, with a moat, a gatehouse, four round corner towers and a tall keep, then show me a picture."* 5 min 26 s, $1.55, 31 tool calls, 56,488 blocks. Its first check found six places where the hill it raised hung over open ground; it filled them, then two more over caves, and the third check passed. [Open in the browser](https://apps-for-ai-agents.github.io/voxyard/?world=castle.vxy) |
| [![A fishing harbor: a red and white striped stone lighthouse, a wooden pier with a red and a blue sailing boat, a cobbled quay with a crane and a striped stall, cottages and warehouses](demo/gallery/harbor/harbor.jpg)](demo/gallery/harbor/transcript.md) | [![A red and white lighthouse with a glass lantern room on a stone base in the shallows, a keeper's cottage with a tiled roof and a small jetty, on a sandy headland](demo/gallery/lighthouse/lighthouse.jpg)](demo/gallery/lighthouse/transcript.md) |
| *"Build a fishing harbor on this coast: a stone lighthouse on the point, a wooden pier with moored boats, and a cobbled quay lined with fishermen's cottages and warehouses, then show me a picture."* 3 min 8 s, $0.99, 29 tool calls, 11,393 blocks. The first check passed with five warnings (an unsupported overhang, four rooms with a dim corner); it fixed all five. The picture is the agent's own. [Open in the browser](https://apps-for-ai-agents.github.io/voxyard/?world=harbor.vxy) | *"Build a lighthouse on the coast, then show me a picture."* The sentence from Try it, on seed 3: 1 min 43 s, $0.56, 17 tool calls, 2,252 blocks. Its first check warned about an overhang and two dim rooms; it fixed them over three more checks. The picture is the agent's own. [Open in the browser](https://apps-for-ai-agents.github.io/voxyard/?world=lighthouse.vxy) |

## Install

```sh
# Linux x86-64
curl -sSL https://github.com/apps-for-ai-agents/voxyard/releases/latest/download/voxyard-linux-x86_64.tar.gz | tar xz --strip-components=1 voxyard-linux-x86_64/voxyard
# macOS, Apple Silicon
curl -sSL https://github.com/apps-for-ai-agents/voxyard/releases/latest/download/voxyard-macos-arm64.tar.gz | tar xz --strip-components=1 voxyard-macos-arm64/voxyard
# macOS, Intel
curl -sSL https://github.com/apps-for-ai-agents/voxyard/releases/latest/download/voxyard-macos-x86_64.tar.gz | tar xz --strip-components=1 voxyard-macos-x86_64/voxyard
# Windows x86-64 (PowerShell)
irm https://github.com/apps-for-ai-agents/voxyard/releases/latest/download/voxyard-windows-x86_64.zip -OutFile voxyard.zip; Expand-Archive voxyard.zip .
# from source, any platform with Rust
cargo install --locked --git https://github.com/apps-for-ai-agents/voxyard voxyard
```

The download lines put a single `voxyard` binary in the current folder (on Windows, `voxyard-windows-x86_64\voxyard.exe`); move it onto your PATH. `cargo install` puts it in `~/.cargo/bin`. The macOS binaries are not signed: if you download one with a browser instead of `curl`, clear the quarantine flag once with `xattr -d com.apple.quarantine voxyard`.

## Numbers

- **Against a Minecraft server** (Java Edition 26.1, same machine, medians of 5 runs; the method and every variant are in `DESIGN.md`). A fresh world starts in 26 ms; the server takes 6.4 s to `Done`. On disk: 1.6 MB against 372 MB for the server and Java. Building a 213-block cottage: 3.9 ms against 44.6 ms with `/setblock` (6.6 ms with the server's tick loop sprinting). Replaying the 32,450 block changes of an earlier agent-built town: 111 ms against 567 ms.
- **Game time costs no wall time.** 1,000 agent actions (moves, jumps, place, mine, craft, observe and a build check every tenth action, through the same text API the agent uses, on a small build) run in about 8 ms and cover 270 s of game time at 20 ticks per second. A full check of the town above, 30,000 placed blocks, takes about half a second on an Apple Silicon Mac. A session takes as long as the model thinks.
- **Small.** The whole program (world, terrain, physics, checks, MCP server, ray-traced PNG renderer) is one binary with no runtime dependencies: 1.2 MB on macOS arm64, 1.6 MB static on Linux x86-64. The browser viewer is 377 KB of WebAssembly, 579 KB as one HTML file with a world inlined.
- **Checks with coordinates and fixes.** Roof holes, unreachable doors, a top floor nobody can reach, unsupported spans, steep stairs, dark rooms, floating structures and blueprint-vs-built diffs, as text or JSON. Each fix is an action script, tried on a copy of the world before it is printed; when none fits, the issue says why. In creative mode a fix works from wherever the agent stands; in survival it also lists the blocks it needs. `check --fix` applies them and checks again. Thirteen worlds built by Claude in real sessions, castles and towns included, are regression tests.
- **Deterministic.** Integer-only terrain and physics: the same seed and actions give bit-identical worlds on Linux, Windows and macOS. The pinned hashes in `crates/voxyard-core/tests/determinism.rs` are checked on all three.

## Use it from an agent (MCP)

```json
{
  "mcpServers": {
    "voxyard": { "command": "voxyard", "args": ["mcp", "world.vxy"] }
  }
}
```

Tools: `new_world`, `load_world`, `save_world`, `observe`, `survey` (a wide height map and flat building sites), `act`, `build`, `fill`, `check` (with `apply_fixes`), `render` (returns the PNG), `reference`. Acting tools take an optional `agent`, so several agents can build in one world.

## Use it from a shell

In a clone of this repository (the blueprint is `demo/cottage.json`):

```sh
voxyard new w.vxy --seed 19
voxyard act w.vxy "fill -4 51 -9 2 52 -3 rubble keep" "build demo/cottage.json at -5 53 -10"
voxyard check w.vxy
voxyard check w.vxy --fix
voxyard render w.vxy house.png
```

What `check` says about the cottage before the fix (the blueprint has two typos in the roof, and the site slopes away from the door). Exit code 1 means there are errors; `--json` gives the same report as data:

```
voxyard check: FAIL  2 errors, 0 warnings  (1 structure, region (-6,50,-11)-(4,60,-1))
#1 house  9x9x9  (-5,51,-10)-(3,59,-2)  274 blocks, 1 door
  error   door_unreachable  door at (-1,54,-3) unreachable from ground: its threshold is 3 blocks above the ground at (-1,50,-2) and no stairs or ladder lead up to it
          fix: place stairs -1 53 -2; fill -1 51 -2 -1 52 -2 rubble; place stairs -2 52 -2; fill -2 51 -2 -2 51 -2 rubble; place stairs -3 51 -2
  error   roof_hole         house has 2 holes in the roof at (-1,58,-7), (1,59,-6)
          fix: place thatch -1 58 -7; place thatch 1 59 -6
```

`voxyard check w.vxy --fix` applies both fixes (7 actions) and the next check passes.

Actions: `move`, `goto`, `jump`, `mine`, `place`, `craft`, `fill`, `build` (blueprint, with rotation), `wait`, and in creative mode `give` and `tp`. Blueprints are JSON with one string per row, so an LLM can write them. Common Minecraft block ids (`oak_planks`, `stone_bricks`, `grass_block`, ...) work as aliases. `voxyard actions`, `voxyard blocks` and `voxyard recipes` print the full reference.

## Browser viewer

`web/dist/viewer.html` (also `voxyard-viewer.html` on each release) is one self-contained file: open it and drop a `.vxy` world on it to replay every step the agent took, with the check result for the current step on screen. Drag to orbit, scroll to zoom, play or scrub. To build it: `web/build.sh [world.vxy]` (needs the `wasm32-unknown-unknown` Rust target; `wasm-opt` is optional).

`DESIGN.md` explains how everything works, what each check means and how the numbers were measured.

## Not affiliated

voxyard is not an official Minecraft product. It is not approved by or associated with Mojang or Microsoft. "Minecraft" is a trademark of Mojang Synergies AB and is used here only to describe what voxyard is comparable to. voxyard uses no Mojang code, textures, sounds, logos or fonts: its blocks, names, colours and procedural textures are its own.
