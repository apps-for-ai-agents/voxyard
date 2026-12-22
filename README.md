# voxyard

Minecraft for AI agents. A 1 MB voxel world your agent can build in, running 25,000× faster than real time, and it tells the agent what's wrong with every build.

*Not an official Minecraft product. Not approved by or associated with Mojang or Microsoft.*

![An agent builds a cottage from a blueprint, voxyard check finds an unreachable door and two roof holes, the agent applies the fixes, all checks pass, then the browser viewer orbits the house](demo/demo.gif)

*Above: a scripted agent talks to `voxyard mcp`, builds a cottage from a blueprint with two typos in the roof, `check` reports "door unreachable" and "roof hole ×2" with coordinates and fixes, the agent applies the fixes, the check goes green, and the browser viewer orbits the result.*

Watch the replay in your browser: [mikamika06.github.io/voxyard](https://mikamika06.github.io/voxyard/)

## Install

```sh
# Linux x86-64
curl -sSL https://github.com/mikamika06/voxyard/releases/latest/download/voxyard-linux-x86_64.tar.gz | tar xz --strip-components=1 voxyard-linux-x86_64/voxyard
# macOS, Apple Silicon
curl -sSL https://github.com/mikamika06/voxyard/releases/latest/download/voxyard-macos-arm64.tar.gz | tar xz --strip-components=1 voxyard-macos-arm64/voxyard
# macOS, Intel
curl -sSL https://github.com/mikamika06/voxyard/releases/latest/download/voxyard-macos-x86_64.tar.gz | tar xz --strip-components=1 voxyard-macos-x86_64/voxyard
# Windows x86-64 (PowerShell)
irm https://github.com/mikamika06/voxyard/releases/latest/download/voxyard-windows-x86_64.zip -OutFile voxyard.zip; Expand-Archive voxyard.zip .
# from source, any platform with Rust
cargo install --locked --git https://github.com/mikamika06/voxyard voxyard
```

The download lines put a single `voxyard` binary in the current folder (on Windows, `voxyard-windows-x86_64\voxyard.exe`); move it onto your PATH. `cargo install` puts it in `~/.cargo/bin`. The macOS binaries are not signed: if you download one with a browser instead of `curl`, clear the quarantine flag once with `xattr -d com.apple.quarantine voxyard`.

## Numbers

- **Fast.** 16 agents walking and jumping with full collision physics run at 520,000 to 1,150,000 world ticks per second on one core, against a Java server's fixed 20: 26,000× to 57,000×. A single agent runs at 8.8 to 23 million ticks per second. (`voxyard bench`, 13 runs on a shared AMD EPYC 7B13 Linux machine and an Apple Silicon Mac, both under load.)
- **1,000 agent actions in about 7 ms** (3.8 to 11.5 ms across the same runs). Moves, jumps, place, mine, craft, observe and a full build check every tenth action, through the same text API the agent uses. They cover 5,400 game ticks, which is 270 seconds on a 20-tick server.
- **Small.** The whole program (world, terrain, physics, checks, MCP server, PNG renderer) is an 865 KB binary on macOS arm64 and 1.0 MB on Linux x86-64, with no runtime dependencies. The browser viewer is 94 KB of WebAssembly (161 KB as one HTML file with the demo world inlined).
- **Checks with coordinates and fixes.** Roof holes, unreachable doors, unsupported bridge spans, stairs too steep, dark rooms, floating structures and blueprint-vs-built diffs, as text or JSON. Every issue carries a fix that is itself a valid action script; the golden tests apply it and require the next check to pass.
- **Deterministic.** Integer-only terrain and physics: the same seed and actions give bit-identical worlds on Linux, Windows and macOS. The pinned hashes in `crates/voxyard-core/tests/determinism.rs` and the demo agent's saved world, which must match `web/demo.vxy` byte for byte, are checked on all three.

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

In a clone of this repository (the blueprint is `demo/cottage.json`):

```sh
voxyard new w.vxy --seed 19
voxyard observe w.vxy
voxyard act w.vxy "fill -4 51 -9 2 52 -3 rubble keep" "build demo/cottage.json at -5 53 -10"
voxyard check w.vxy
voxyard render w.vxy house.png
```

What `check` says about the demo cottage before the agent fixes it (the blueprint has two typos in the roof, and the site slopes away from the door). Exit code 1 means there are errors; `--json` gives the same report as data:

```
voxyard check: FAIL  2 errors, 0 warnings  (1 structure, region (-6,50,-11)-(4,60,-1))
#1 house  9x9x9  (-5,51,-10)-(3,59,-2)  274 blocks, 1 door
  error   door_unreachable  door at (-1,54,-3) unreachable from ground: its threshold is 3 blocks above the ground at (-1,50,-2) and no stairs or ladder lead up to it
          fix: place stairs -1 53 -2; fill -1 51 -2 -1 52 -2 rubble; place stairs -1 52 -1; fill -1 51 -1 -1 51 -1 rubble; place stairs -1 51 0; fill -1 50 0 -1 50 0 rubble; place stairs -1 50 1
  error   roof_hole         house has 2 holes in the roof at (-1,58,-7), (1,59,-6)
          fix: place thatch -1 58 -7; place thatch 1 59 -6
```

Actions: `move`, `goto`, `jump`, `mine`, `place`, `craft`, `fill`, `build` (blueprint, with rotation), `wait`, and in creative mode `give` and `tp`. Blueprints are JSON with one string per row, so an LLM can write them. `voxyard actions`, `voxyard blocks` and `voxyard recipes` print the full reference.

## Browser viewer

`web/dist/viewer.html` (also `voxyard-viewer.html` on each release) is one self-contained file: open it and drop a `.vxy` world on it to orbit the build and replay every step the agent took. Drag to orbit, scroll to zoom, play or scrub through the steps. To build it: `web/build.sh` (needs the `wasm32-unknown-unknown` Rust target; `wasm-opt` is optional).

## What it is not

No mobs, redstone, multiplayer networking, flowing water, fall damage or survival hunger. It is a building ground: terrain, blocks, an avatar with physics, crafting for the basics, and an inspector that tells an agent exactly what is wrong. `DESIGN.md` explains how it works and what each check means.

## Not affiliated

voxyard is not an official Minecraft product. It is not approved by or associated with Mojang or Microsoft. "Minecraft" is a trademark of Mojang Synergies AB and is used here only to describe what voxyard is comparable to. voxyard uses no Mojang code, textures, sounds, logos or fonts: its blocks, names, colours and procedural textures are its own.
