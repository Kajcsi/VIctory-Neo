# Neo, Mandy and SandBar side by side: the bench (2 December 2026)

One command per row, the same scenes, the same checks before each run and one summary line after it, so that a later
change is judged against a table with a known spread and not against a single run taken by hand. This page says how
the table is made and what is in it so far. **This first round built the harness and ran one short check of it; the
timed queue has not been run yet, so the table's cells are empty except where said.**

## The PC

Ryzen 9 9950X3D (16 cores in two dies), GeForce RTX 3090 Ti 24 GB (driver 616.92; the PC has two of these cards, and
the runs use the one the monitor is on, named in each run's adapter line), 64 GB RAM, Windows 11 build 26200. Free
memory before a run was 38 to 41 GB. Whether SandBar's card pools (resizable BAR) can be made on this PC: not known
yet, SandBar has not been run here.

## The builds

| Build | Source | Commit | How built |
|---|---|---|---|
| Neo | this repository, `neo/main` | 9ad502e1 | release (`cargo build --release --locked -p victory`), `victory-tools\bin\neo97` |
| Mandy | ProjectLeonida/mandy, d3d12 runtime | 99a29d10e | its launcher's `play` profile with diagnostics, `mandy-src\d3d12\target\play\leonida.exe` |
| SandBar | SandBar-developer/VIctory-SandBar, `main` | e8d65e5a (0.3.0) | **not built in this round** (see below) |

SandBar was cloned and its build was read before building: the toolchain is the same as Neo's (1.98.1), every crate
in its lock file comes from crates.io and is also in Neo's, `.cargo/config.toml` holds only an alias, and its build
scripts read files and run read-only `git` commands as Neo's do. The one difference that matters for a run is in
`apps/victory/build.rs`: the program is linked `/HIGHENTROPYVA:NO` so that the card's memory mapped for the CPU lands
in the title's address window. The build itself was not run in this round: the session's permission system refused
building that project's code. A row for SandBar needs that build first.

## The method

Scripts, all outside the repository in `victory-tools`:

- `bench.sh [--dry] <build> <scene> [run] [extra options]`: one run. It refuses to start while a game or a build
  (`cargo`, `rustc`) runs, with under 20 GB free on C: or under 30 GB of free memory (`MINFREE`). It samples
  `nvidia-smi` every 2 s (`runs\<run>.smi`), writes what ran (`runs\<run>.bench`: build, exe, its SHA-256, its commit,
  the command, the date) and ends with `benchsum.py`'s line, also appended to `bench-results.tsv`.
- `savetest.sh` (Neo), `mandytest.sh` (Mandy) and `sandbartest.sh` (SandBar) start the game with the tests' own
  saves: the prison cell, hands off, Enter pressed every 5 s from 15 to 150 s to get through the menus.
  `sandbartest.sh` gives SandBar a settings home, a data folder and a shader cache of its own, because it writes
  into its home and deletes a shader cache another translator made when the cache is not named.
- `benchsum.py <run> [--md] [--tsv] [--selftest]`: the summary.

Scenes and each build's options (all three on the same save, the same Enter presses):

| Scene | Neo | SandBar | Mandy |
|---|---|---|---|
| stand1440, 240 s | `--res 1440 --dlss performance --native-mouse --keys pc` | `--res 1440 --dlss performance --no-framegen-ready` with keyboard and mouse on (`VICTORY_MNK=1`) | its launcher's settings: Series X, 2560x1440, the title's own upscaler from render scale 0.75, no DLSS; every frame's time written (`LEONIDA_FRAME_TIMES`) |
| stand4k, 240 s | as stand1440 with `--res 4k` | as stand1440 with `--res 4k` | not available: a 3840x2160 output stops at the title's breakpoint (`0x80000003`) |
| stand1440c8, 240 s | stand1440 on the first die's 8 cores (`pin.sh FFFF`), a stand-in for an 8-core part | the same | the same |
| walk, 262 s | `turn.sh` with its walk: frame generation 2x (FSR), memory stack off; from 165 s the mouse and keys walk and turn in the cell | the same steps, driven by `bench.sh` itself; SandBar's memory stack as shipped | not available: no native mouse aiming, so the same mouse counts do not turn the same angle |

Every SandBar run also has `VICTORY_CARD_POOLS_POPUP=0` (no message box if its card pools cannot be made),
`VICTORY_MFG_UNLOCKER=0` and `VICTORY_MOUSE_CAPTURE=0`, as Neo's runs have the last two.

The command per row is `bash bench.sh neo=neo97 stand1440 <run>`, `bash bench.sh sandbar=<bin folder> stand1440 <run>`
or `bash bench.sh mandy stand1440 <run>`, with the scene changed; `bash bench.sh --dry ...` prints the full command.

What each column is (`benchsum.py`):

- **World frame rate**: the 5-second frame-rate lines with 1,000 to 9,999 draws a frame (the cell, not the menus or
  the load). A standing run leaves out its first 6 such readings (30 s) and takes the rest to the end; a walk takes
  the readings from its first step to 5 s after its last. Median and 25th percentile (inclusive method), the number
  of readings, the median draws a frame, and when the cell was first drawn.
- **Frames over 50 ms**, over 100 ms and the longest, in the same window: Neo and SandBar from their once-a-second
  frame-time lines; Mandy from every frame's time (its own lines only count frames over 100 ms).
- **Card**: the median of the layer's once-a-second "the card's clock per frame" line: how long nothing of ours was
  queued on the card, and how long the submitting thread stood waiting for it. Beside it, `nvidia-smi`'s busy share,
  the one measure that is the same instrument for all three builds.
- **Memory**: the game's highest working set (every 5 s), whether the memory guard stopped it, the card's highest
  memory in use.
- **First-chance**: how many first-chance exceptions the log reports, and their codes and addresses.

A run is marked not valid when it did not last to its timeout, the memory guard stopped it, a standing run has fewer
than 20 readings in its window, a shader preload ran inside it, a DLSS scene found no NVIDIA files, or a walk's window
was not in front or its steps did not finish.

## The table

| Scene | Neo (9ad502e1) | SandBar (e8d65e5a) | Mandy (99a29d10e) |
|---|---|---|---|
| stand1440 | not measured yet | not built | not measured yet |
| stand4k | not measured yet | not built | not available |
| stand1440c8 | not measured yet | not built | not measured yet |
| walk | not measured yet | not built | not available |

The one run of this round was a short check of the harness: `bench.sh neo=neo97 stand1440` with 150 s instead of
240. It started, drew the world from 64 s (over 1,000 draws a frame) and ran to its timeout with no first-chance
exception, peak working set 40,124 MB, the card's memory in use at most 15,251 MB; `benchsum.py` marks it not valid
(5 readings in its window, under 20), as a 150-second run must be. Its last picture, at 142 s, is still the cutscene
that comes before the cell, so it is no measurement of the cell.

In this save the cutscene before the cell also draws 1,000 to 6,000 draws a frame, so the window of a 240-second run
(from the 6th such reading, about 90 s in) holds the last part of the cutscene as well as the cell. That is the same
for all three builds and the same rule the earlier numbers below were read with; it is a reason to compare medians
only between runs of the same scene and length.

### Earlier runs read the same way (for reference only)

These are runs taken by hand on 30 November to 2 December, on earlier Neo builds than 9ad502e1, read again with
`benchsum.py`. They show what the columns look like and roughly where the rows should land; they are not the table.
Single runs each.

| Run | Build | Scene | World fps median | p25 | Over 50 ms (per 1,000 frames) | Card idle / submit wait (ms) | Peak working set (MB) |
|---|---|---|---|---|---|---|---|
| neo8b | Neo, 1 December | 1440 DLSS performance, 8 cores | 34.4 | 32.65 | 165 (35.5) | 2.1 / 0.1 | 40,812 |
| mandy8b | Mandy 99a29d10e | its 1440 settings, 8 cores | 35.2 | 34.18 | not recorded (3 over 100 ms) | 0.4 / 0.6 | 30,224 |
| neo4k | Neo, 1 December | 4K DLSS performance | 28.5 | 27.75 | 204 (61.8) | 0.2 / 4.6 | 38,674 |
| r5_k | Neo, 2 December, DLSS model K | 4K DLSS performance | 30.1 | 29.70 | 277 (62.4) | 0.2 / 1.6 | 40,495 |
| v3 | Neo, 30 November | walk | 29.8 (whole run 29.5) | 29.20 | 53 (28.4) | 0.5 / 0.6 | 41,587 |

## Run-to-run spread

Not measured in this round: the queue has two stand1440 runs of Neo and two of SandBar for it. From earlier work on
this PC, two runs of one build differ by 0.4 to 1 frame a second at the median and more at the 25th percentile, so
**differences under about 1 frame a second between single runs are not differences**.

## What is not like for like

- Mandy runs without DLSS (the title's own upscaler), with no 4K output and no walk, and its build has diagnostics in it.
- Neo uses DLSS model K on RTX 20 and 30 cards (about 1.7 ms a frame cheaper at 4K than NVIDIA's default); SandBar
  uses NVIDIA's default model.
- In the walk, frame generation is on for both, and the memory stack is off for Neo only (as `cell.sh` runs it);
  SandBar's mouse sensitivity is its own, so its turns may not be the same angles.
- SandBar commits much more memory by its own account (about 50 GB) and moves some of it to the card: the working
  set is not commit, so the card's memory in use is printed beside it.
- SandBar does not turn off the NVIDIA driver's background work as Neo does; a load stop of half a minute is SandBar as
  shipped and shows in "world at" and in the frames over 50 ms.

## Not measured

Everything in the table above: the SandBar build, its shader preload and warm-up run, the 13 timed runs (11 standing,
2 walks) and the Mandy 4K crash record, the picture comparisons between runs, and the run-to-run spread.
