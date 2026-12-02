# Neo, Mandy and SandBar side by side: the bench (2 December 2026)

One command per row, the same scenes, the same checks before each run and one summary line after it, so that a later
change is judged against a table with a known spread and not against a single run taken by hand. This page says how
the table is made and what is in it so far. **The harness is built and checked for Neo and Mandy; the timed queue
has not been run yet, so the table's cells are empty except where said. SandBar is not measurable on this PC: its
working set grows past 42 GB during the cell's load and the memory guard stopped it both times (below). Its ideas are
judged instead by porting them into Neo behind switches, each measured with this bench.**

## The PC

Ryzen 9 9950X3D (16 cores in two dies), GeForce RTX 3090 Ti 24 GB (driver 616.92; the PC has two of these cards, and
the runs use the one the monitor is on, named in each run's adapter line: Neo and SandBar name the same card), 64 GB
RAM, Windows 11 build 26200. Free memory before a run was 38 to 42 GB: the PC's other programs hold about 12.5 GB of
working sets, and the kernel's and drivers' pools about 9 GB more. SandBar's card pools (resizable BAR, the card's memory mapped for the CPU) are made on this PC:
its log shows its 47 MB card part mapped at the first try.

## The builds

| Build | Source | Commit | How built |
|---|---|---|---|
| Neo | this repository, `neo/main` | 9ad502e1 | release (`cargo build --release --locked -p victory`), `victory-tools\bin\neo97` |
| Mandy | ProjectLeonida/mandy, d3d12 runtime | 99a29d10e | its launcher's `play` profile with diagnostics, `mandy-src\d3d12\target\play\leonida.exe` |
| SandBar | SandBar-developer/VIctory-SandBar, `main` | e8d65e5a (0.3.0) | release (`cargo build --release --locked -p victory` in its own folder, its own target folder), `victory-tools\bin\sandbar-e8d65e5a` |

SandBar's build was read before it was built: the toolchain is the same as Neo's (1.98.1), every crate in its lock
file comes from crates.io and is also in Neo's, `.cargo/config.toml` holds only an alias, and its build scripts read
files and run read-only `git` commands as Neo's do. The one difference that matters for a run is in
`apps/victory/build.rs`: the program is linked `/HIGHENTROPYVA:NO` so that the card's memory mapped for the CPU lands
in the title's address window.

## The method

Scripts, all outside the repository in `victory-tools`:

- `bench.sh [--dry] <build> <scene> [run] [extra options]`: one run. It refuses to start while a game or a build
  (`cargo`, `rustc`) runs, with under 20 GB free on C: or under 30 GB of free memory (`MINFREE`). It samples
  `nvidia-smi` every 2 s (`runs\<run>.smi`), writes what ran (`runs\<run>.bench`: build, exe, its SHA-256, its commit,
  the command, the date) and ends with `benchsum.py`'s line, also appended to `bench-results.tsv`.
- `savetest.sh` (Neo), `mandytest.sh` (Mandy) and `sandbartest.sh` (SandBar) start the game with the tests' own
  saves: the prison cell, hands off, Enter pressed every 5 s from 15 to 150 s to get through the menus.
  `sandbartest.sh` gives SandBar a settings home, a data folder (a copy of the tests' saves) and a shader cache of its
  own, because it writes into its home and deletes a shader cache another translator made when the cache is not
  named; it refuses any other cache.
- `benchsum.py <run> [--md] [--tsv] [--selftest]`: the summary.

Scenes and each build's options (all three on the same save, the same Enter presses):

| Scene | Neo | SandBar | Mandy |
|---|---|---|---|
| stand1440, 270 s | `--res 1440 --dlss performance --native-mouse --keys pc` | `--res 1440 --dlss performance --no-framegen-ready` with keyboard and mouse on (`VICTORY_MNK=1`) | its launcher's settings: Series X, 2560x1440, the title's own upscaler from render scale 0.75, no DLSS; every frame's time written (`LEONIDA_FRAME_TIMES`) |
| stand4k, 270 s | as stand1440 with `--res 4k` | as stand1440 with `--res 4k` | not available: a 3840x2160 output stops at the title's breakpoint (`0x80000003`) |
| stand1440c8, 270 s | stand1440 on the first die's 8 cores (`pin.sh FFFF`), a stand-in for an 8-core part | the same | the same |
| walk, 262 s | `turn.sh` with its walk: frame generation 2x (FSR), memory stack off; from 165 s the mouse and keys walk and turn in the cell | the same steps, driven by `bench.sh` itself; SandBar's memory stack as shipped | not available: no native mouse aiming, so the same mouse counts do not turn the same angle |

Every SandBar run also has `VICTORY_CARD_POOLS_POPUP=0` (no message box if its card pools cannot be made),
`VICTORY_MFG_UNLOCKER=0` and `VICTORY_MOUSE_CAPTURE=0`, as Neo's runs have the last two, and
`VICTORY_ADVISOR_FIRST=0`: without it SandBar shows an explainer over the picture for the first minute of a new build's
first start and writes a mark for it into the user's own settings folder, outside the run's home.

The command per row is `bash bench.sh neo=neo97 stand1440 <run>`, `bash bench.sh sandbar=sandbar-e8d65e5a stand1440
<run>` or `bash bench.sh mandy stand1440 <run>`, with the scene changed; `bash bench.sh --dry ...` prints the full
command.

### The window: the same span of the scene for every build

In this save the first world frames are a cutscene: from the first frame drawn with over 1,000 draws, it runs 60 to
66 s (every Neo and Mandy run of 1 and 2 December, at 1440 and 4K, with 8 or 16 cores), with 1,000 to 6,000 draws a
frame and frame rates from 15 to 45; the cell follows, steady at about 4,700 to 5,000 draws a frame. The window of a
standing run is therefore **the 90 seconds from 70 s after the first world reading** (t0 + 70 < t <= t0 + 160), for
every build: the same span of the scene, whatever a build's load time was. A standing run lasts 270 s so that the
window closes for a world drawn as late as 110 s; a run that ends before its window closes is not valid. The scripted
Enter presses (to 150 s) still fall in the first part of the window, the same for every build.

An earlier rule (leave out the first 6 world readings, about 30 s, and take the rest) put the last half minute of
the cutscene into the window. Read again with the new rule, eight runs of Neo and Mandy give medians within 0.3 frames a second of
the old ones (Neo from 0.2 lower to 0.3 higher, Mandy from 0.3 lower to 0.2
higher), a 25th percentile 0 to 1.5 higher, and far fewer frames over 50 ms (Neo, 8 cores: 165 of 4,647 frames
with the old window, 11 of 3,088 with the new): most of the long frames were the cutscene's.

A walk takes the readings from its first step to 5 s after its last ("done" in `steps.txt`).

### The columns (`benchsum.py`)

- **World frame rate**: the 5-second frame-rate lines with 1,000 to 9,999 draws a frame, in the window. Median and
  25th percentile (inclusive method), the number of readings, the median draws a frame, and when the world was first
  drawn.
- **Frames over 50 ms**, over 100 ms and the longest, in the same window: Neo and SandBar from their once-a-second
  frame-time lines; Mandy from every frame's time (its own lines only count frames over 100 ms).
- **Card**: the median of the layer's once-a-second "the card's clock per frame" line: how long nothing of ours was
  queued on the card, and how long the submitting thread stood waiting for it. Beside it, `nvidia-smi`'s busy share,
  the one measure that is the same instrument for all three builds.
- **Memory**: the game's highest working set (every 5 s), whether the memory guard stopped it, the card's highest
  memory in use.
- **First-chance**: how many first-chance exceptions the log reports, and their codes and addresses.

A run is marked not valid when it did not last to its timeout, the memory guard stopped it, its window had not
closed when it ended, a standing run has fewer than 15 readings in its window (18 expected), a shader preload ran
inside it, a DLSS scene found no NVIDIA files, or a walk's window was not in front or its steps did not finish.

The memory guard stops the game when the PC's free memory falls under a line: 1,500 MB for Neo and Mandy (their
scripts' setting), 600 MB for SandBar (the line earlier runs here used), because SandBar's first start was stopped at
1,500 MB at the title screen.

## SandBar's preparation and the check of the harness

- **Preload** (`play --preload` with the stand1440 options, through `bench.sh`, run `sb_prep`): 25,789 shaders
  translated in 57 s (196 do not translate), the preload done in 1.0 min; the pipeline book was still empty, so no
  pipelines were made from it. The shader cache (`cache-sandbar`) holds 1.3 GB after it.
- **The game after it**: DLSS Super Resolution loaded from the same NVIDIA files Neo uses (frame generation off), the
  card pools made, the adapter the same card as Neo's. The game was stopped by the memory guard (1,500 MB) at the
  title screen: the working set had grown to 41,419 MB and the PC's free memory fell to 755 MB.
- **Smoke run** (`SECS=180 bash bench.sh sandbar=sandbar-e8d65e5a stand1440 sb_smoke`, guard 600 MB): the same, a
  little later: during the world's load (10 draws a frame, 4 frames a second) the working set grew by about 3.8 GB
  every 6 s to 42,156 MB, the free memory fell from 2,435 to 210 MB in 6 s, and the guard stopped it. No first-chance
  exception, no "No NVIDIA files" line, nothing written outside its own folders.
- Neo's working set at the same point grows to about 40,100 MB and stops there with about 2,200 MB of the PC's
  memory still free. SandBar's own account is 18.5 GB of RAM on a 32 GB PC: Windows takes the working set back
  under pressure there.

**Decision: SandBar is not measurable on this PC, and is not run again.** Twice its working set passed 42 GB during
the load, and the memory guard stopped it at 1,500 MB and at 600 MB free. Closing programs would not make the room:
of the roughly 22 GB the rest of the PC holds, about 9 GB are the kernel's and drivers' pools, and the rest are
working sets of about 12.5 GB that would not all go. A run with the guard off would page, and a paging run does not
give frame rates that can stand beside the others. SandBar's ideas (card pools mapped for the CPU, one write-watch
sweep and one batched upload a submission, descriptor heaps tracked by hooks, the title a frame ahead) are judged
instead by porting them into Neo behind switches, off by default, and measuring each with this bench against Neo
with the switch off. `sandbartest.sh` and the SandBar column of `bench.sh` stay in `victory-tools` for a PC with
more memory.

So **the harness runs Neo and Mandy; it starts SandBar, but no SandBar row can be measured on this PC.**
For Neo: one short check of the harness, 150 s (`bp_smoke_n1440`): it started, drew the world from 64 s and ran to its
timeout with no first-chance exception, peak working set 40,124 MB, the card's memory in use at most 15,251 MB; not
valid by design (it ends before its window closes).

## The table

| Scene | Neo (9ad502e1) | SandBar (e8d65e5a) | Mandy (99a29d10e) |
|---|---|---|---|
| stand1440 | not measured yet | not measurable on this PC (memory guard, twice, before the world) | not measured yet |
| stand4k | not measured yet | not measurable on this PC | not available |
| stand1440c8 | not measured yet | not measurable on this PC | not measured yet |
| walk | not measured yet | not measurable on this PC | not available |

### Earlier runs read the same way (for reference only)

These are runs taken by hand on 30 November to 2 December, on earlier Neo builds than 9ad502e1, read again with
`benchsum.py` and the window above. They show what the columns look like and roughly where the rows should land; they
are not the table. Single runs each, 220 to 240 s long.

| Run | Build | Scene | World fps median | p25 | Over 50 ms (per 1,000 frames) | Card idle / submit wait (ms) | Peak working set (MB) |
|---|---|---|---|---|---|---|---|
| neoC1a | Neo, 1 December | 1440 DLSS performance | 36.2 | 35.82 | 1 (0.3) | 0.6 / 0.1 | 40,164 |
| mandyC1a | Mandy 99a29d10e | its 1440 settings | 35.0 | 34.32 | not recorded (0 over 100 ms) | 0.4 / 0.7 | 30,057 |
| neo8b | Neo, 1 December | 1440 DLSS performance, 8 cores | 34.5 | 34.15 | 11 (3.6) | 2.0 / 0.0 | 40,812 |
| mandy8b | Mandy 99a29d10e | its 1440 settings, 8 cores | 35.3 | 34.90 | not recorded (1 over 100 ms) | 0.3 / 0.6 | 30,224 |
| r5_k | Neo, 2 December, DLSS model K | 4K DLSS performance | 29.9 | 29.75 | 117 (43.5) | 0.2 / 1.8 | 40,495 |
| v3 | Neo, 30 November | walk | 29.8 (whole run 29.5) | 29.20 | 53 (28.4) | 0.5 / 0.6 | 41,587 |

## Run-to-run spread

Not measured in this round: the queue has two stand1440 runs of Neo for it. From earlier work on
this PC, two runs of one build differ by 0.4 to 1 frame a second at the median and more at the 25th percentile, so
**differences under about 1 frame a second between single runs are not differences**.

## What is not like for like

- Mandy runs without DLSS (the title's own upscaler), with no 4K output and no walk, and its build has diagnostics in it.
For a SandBar row on a PC where it can run (none here), these would also hold:

- Neo uses DLSS model K on RTX 20 and 30 cards (about 1.7 ms a frame cheaper at 4K than NVIDIA's default); SandBar
  uses NVIDIA's default model.
- In the walk, frame generation is on for both, and the memory stack is off for Neo only (as `cell.sh` runs it);
  SandBar's mouse sensitivity is its own, so its turns may not be the same angles.
- SandBar commits much more memory by its own account (about 50 GB) and moves some of it to the card: the working
  set is not commit, so the card's memory in use is printed beside it.
- SandBar does not turn off the NVIDIA driver's background work as Neo does; a load stop of half a minute is SandBar as
  shipped and shows in "world at" and in the frames over 50 ms.
- SandBar's runner uses a lower memory guard than the other two (600 against 1,500 MB).

## Not measured

Everything in the table above: the timed runs of Neo and Mandy (6 standing: Neo 1440 twice, 4K and 8 cores, Mandy 1440 and 8 cores; Neo's walk) and the Mandy 4K crash record,
the picture comparisons between runs, and the run-to-run spread. SandBar: no row, by the decision above; it was not
run again after its two stops, and its second preload (pipelines from its book) was not run either.
