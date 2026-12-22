**Minecraft for AI agents.** A 1 MB voxel world your agent can build in, 25,000× faster than a Java server, and it tells the agent what's wrong with every build.

# voxyard

![An agent builds a cottage from a blueprint, voxyard check finds an unreachable door and two roof holes, the agent applies the fixes, all checks pass, then the browser viewer orbits the house](demo/demo.gif)

*Above: a scripted agent talks to `voxyard mcp`, builds a cottage from a blueprint with two typos in the roof, `check` reports "door unreachable" and "roof hole ×2" with coordinates and fixes, the agent applies the fixes, the check goes green, and the browser viewer orbits the result.*

```sh
cargo install --path crates/voxyard
```

- **Fast.** 16 agents walking and jumping with full collision physics run at 590,000 to 1,150,000 world ticks per second on one core, against a Java server's fixed 20: 29,000× to 57,000×. A single agent runs at 10 to 23 million ticks per second. (`voxyard bench`, AMD EPYC 7B13 Linux and Apple Silicon macOS.)
- **1,000 agent actions in 4 to 7 ms.** Moves, jumps, place, mine, craft, observe and a full build check every tenth action, through the same text API the agent uses. They cover 5,400 game ticks, which is 270 seconds on a 20-tick server.
- **Small.** The whole program (world, terrain, physics, checks, MCP server, PNG renderer) is an 865 KB binary on macOS arm64 and 1.0 MB on Linux x86-64, with no runtime dependencies. The browser viewer is WASM_SIZE of WebAssembly.
- **Checks with coordinates and fixes.** Roof holes, unreachable doors, unsupported bridge spans, stairs too steep, dark rooms, floating structures and blueprint-vs-built diffs, as text or JSON. Every issue carries a fix that is itself a valid action script; the golden tests apply it and require the next check to pass.
- **Deterministic.** Integer-only terrain and physics: the same seed and actions give bit-identical worlds on macOS arm64 and Linux x86-64 (pinned hashes in `tests/determinism.rs`).

## Use it from an agent (MCP)

```json
{
  "mcpServers": {
    "voxyard": { "command": "voxyard", "args": ["mcp", "world.vxy"] }
  }
}
```

Claude Code: `claude mcp add voxyard -- voxyard mcp world.vxy`. Tools: `new_world`, `load_world`, `save_world`, `observe`, `act`, `build`, `fill`, `check`, `render` (returns the PNG), `reference`.

## Use it from a shell

```sh
voxyard new w.vxy --seed 19
voxyard observe w.vxy
voxyard act w.vxy "build demo/cottage.json at 1 53 -9"
voxyard check w.vxy
voxyard render w.vxy house.png
```

What `check` says about the demo cottage before the agent fixes it:

```
CHECK_SAMPLE
```

Actions: `move`, `goto`, `jump`, `mine`, `place`, `craft`, `fill`, `build` (blueprint, with rotation), `wait`, and in creative mode `give` and `tp`. Blueprints are JSON with one string per row, so an LLM can write them. `voxyard actions`, `voxyard blocks` and `voxyard recipes` print the full reference.

## Browser viewer

`web/dist/viewer.html` is one self-contained file: open it and drop a `.vxy` world on it to orbit the build and replay every step the agent took. To build it: `web/build.sh`.

## What it is not

No mobs, redstone, multiplayer networking, flowing water, fall damage or survival hunger. It is a building ground: terrain, blocks, an avatar with physics, crafting for the basics, and an inspector that tells an agent exactly what is wrong. See `STATUS.md` for what works and what does not, and `DESIGN.md` for how it works.

## Not affiliated

voxyard is not an official Minecraft product. It is not approved by or associated with Mojang or Microsoft. "Minecraft" is a trademark of Mojang Synergies AB and is used here only to describe what voxyard is comparable to. voxyard uses no Mojang code, textures, sounds, logos or fonts: its blocks, names, colours and procedural textures are its own.
