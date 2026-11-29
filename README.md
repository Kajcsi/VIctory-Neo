# VIctory-Neo

**The Xbox Series build of the title, running on a Windows PC from your own
files: about 39 frames a second at the game's own speed, and 73 on screen with
frame generation.**

VIctory-Neo is a build of [VIctory](https://github.com/Marvisak/VIctory), the
compatibility layer that runs an Xbox Series title natively on Windows. The
title's own x86-64 code runs on your processor; the layer provides the
console's system calls and translates its graphics to Direct3D 12.

> **No game files are here, and none ever will be.** You need your own legally
> obtained dump of the title's Xbox Series build v1.0.2.1. This project is not
> affiliated with or endorsed by the title's developer or publisher, nor by
> NVIDIA. See [docs/asset-policy.md](docs/asset-policy.md).

## What it does today

Measured on one PC: **GeForce RTX 3090 Ti 24 GB** (driver 616.92), Ryzen 9
9950X3D, 64 GB RAM, Windows 11. Frame rates are the layer's own count (F3
shows it), medians over the 5-second readings of a run, hands off.

| Scene | Profile | Frames a second |
|---|---|---|
| Prologue, the cell (4,300 to 4,700 draws a frame) | Series S, 1920x1080 out | **39** (runs of this build: 39.5, 39.3, 39.3, 39.0 and 38.8; frames of 25 ms at the median, 31 at the 95th percentile, 35 at the 99th; 30.7 on the build of 27 November, the same draws) |
| the same | Series S, DLSS Quality and AMD FSR 3 frame generation | **36 rendered, 73 shown** on the build of the morning of 28 November (27 and 53 the day before). Not measured on this build: the one run was stopped before the scene by a guard on memory, the process at 42.5 GB and 1.5 GB of the PC's left |
| The first house, from a shared save (views of 5,300 to 7,400 draws a frame) | Series S | 27 to 31 by view |
| Prologue, the cell | Series X at 2560x1440, DLSS Performance (the scene 1280x720) and AMD FSR 3 frame generation | **33 rendered, 66 shown** (runs of 32.9, 32.5 and 32.3; frames of 30 ms at the median, 37 at the 95th percentile) |
| The first house's bathroom; the deck outside; a new game's opening | the same | 26 to 38; 24 to 27; 23 to 48 by shot |

Measured on the build before (27 November), not again since:

| Scene | Profile | Frames a second |
|---|---|---|
| Prologue, the cell | Series S, DLSS Quality and DLSS frame generation through MFG Unlocker (a mod, below), 2x / 3x / 4x / 6x | 24 / 23 / 22.5 / 22 rendered; 48 / 72 / 92 / 132 shown |
| Opening cutscene | Series S | about 28 on average, 20 to 37 by shot |
| Prologue, the cell | Series X, scene 1920x1080, 2560x1440 out | 26 |
| Prologue, the cell | Series X, native 2560x1440 | 23 |

- The boot screens, the account picker, the loading art and the opening
  cutscene play in order, and the prologue's first room stands.
- Characters, hair, clothes and their prints, textures, sky and sun are drawn.
- No crash and no lost graphics device in the runs these numbers come from
  (some hundred on 28 November, 3 to 5 minutes each, hands off; one more, with
  the tree's sampling profiler switched on, ended in that profiler). Keyboard and
  mouse were checked by a script in one scene (the mouse turns the camera, W
  walks), and a shared save from after the prologue loads and plays in the
  first house. Long sessions and play by hand are **not measured here yet**;
  the projects this is built on have played to the first boat mission (see
  [Built on](#built-on)).

On the same PC, fxceless/victory-fork's `main` of the same day runs the same
cell at 17 to 19 frames a second.

### What is not right yet

- **No ray tracing.** The title traces its indirect light, reflections and
  some shadows itself, and no layer runs that fast enough yet. An estimate
  stands in for indirect light and reflections (foxhound's work): rooms are
  lit, reflections are blurry, lamps cast no shadows of their own. Mirrors
  reflect without it (below). `VICTORY_BVH_BUILDER=1` with
  `VICTORY_BVH_SIZE_COPY=1` runs the title's own rays: in the first house the
  room is then lit as it should be, at 28 to 31 frames a second where the
  estimate runs 42, and 13 to 24 where it runs 34 (Series S, DLSS Quality).
- **A room is dark while no window is in the picture.** The estimate works
  from what the picture shows: with the window behind the camera the room
  gets little light, and it brightens when the camera turns.
- **Haze through windows.** Bright views through glass (the cell's window)
  are smeared; cause not found yet.
- **A dark patch on a wall, in some runs.** In about one run in eight (on
  28 November 7 of some 55, on builds with and without the changes below), the
  wall to the left of the character in the cell shows a dark patch with
  blocky edges for the whole run; cause not found yet.
- **Windows seen from a dark room are very bright**, with a wide glow: the
  room gets less light than the title's own rays would bring it, and the
  picture is exposed for the room.
- **Hitches** when the title streams a new scene in, and during the first
  launches while shaders are translated and pipelines made (see below).
- **Rendered frames stop at 60 a second.** The title steps its world at
  least one frame of its own rate, 30, however short the frame was, so above
  30 it ran fast. `victory play` now gives it the rate 60 (as its own code
  takes it; `VICTORY_FRAME_INTERVAL_MS=16.667`), and the game keeps its
  speed up to 60 rendered frames a second: the same loop of an idle
  animation took 7.43 s at 36.9 frames a second, 7.33 s at 30, and 6.07 s at
  36.8 without the setting (measured on the build of the morning, at 37). `--fps 30` is the title's own rate. (Frames made
  by frame generation do not count.)
- **Frame generation adds latency** (about one rendered frame), as it does
  in any game, and its in-between frames can smear fast motion.
- **Memory.** On this PC it takes 36 to 42 GB of RAM (44 to 46 GB at
  2560x1440 with frame generation; one run there was stopped with 273 MB
  left), with a 24 GB card that it fills with textures. Close what you can. foxhound measures 20 GB in use
  (28 GB committed) on a 32 GB PC with a 12 GB card.

## Quick start

You need: Windows 10 or 11, a Direct3D 12 card with mesh shaders and shader
model 6.6 (measured on NVIDIA RTX; AMD runs, with less attention), 32 GB of
RAM or more, an SSD, [Rust](https://rustup.rs) and the Visual Studio Build
Tools with "Desktop development with C++".

```powershell
git clone https://github.com/KyleS98/VIctory-Neo
cd VIctory-Neo
cargo build --release --locked -p victory
target\release\victory.exe play "D:\MyDump\game_scarlett_master.exe" --series-s
```

Put the path of **your** `game_scarlett_master.exe` in the last line. That is
all: the settings these numbers were measured with are built in.

**More on screen on an RTX 20 or 30** (AMD FSR 3 frame generation, with DLSS
doing the upscaling; 53 shown here):

```powershell
target\release\victory.exe get-dlss     # once: NVIDIA's DLSS files, from NVIDIA's GitHub
target\release\victory.exe get-fsr      # once: AMD's FSR 3 files, from AMD's GitHub
target\release\victory.exe play "D:\MyDump\game_scarlett_master.exe" --series-s --dlss quality --framegen 2 --fg-type fsr
```

On an RTX 40 or 50, `--framegen 2` (or more, on an RTX 50) uses DLSS frame
generation instead; that was not measured here.

**Up to 132 on screen on an RTX 20 or 30, with a mod.**
[MFG Unlocker](https://github.com/dashdogy/MFG-Unlocker) is someone else's
mod (MIT licence, not signed): it lets DLSS frame generation, and more than
one generated frame per real one, run on RTX 20 and 30 cards. The launcher
fetches the release it was written for and checks it against its published
SHA-256 (`get-mfg`); it is loaded into `victory.exe` only when you turn it on:

```powershell
target\release\victory.exe get-dlss
target\release\victory.exe get-mfg
target\release\victory.exe play "D:\MyDump\game_scarlett_master.exe" --series-s --dlss quality --framegen 4 --fg-type dlss --set VICTORY_MFG_UNLOCKER=1
```

`--framegen` takes 2 to 6; F1, MFG UNLOCKER switches it on and off later.
Backspace opens the mod's own menu, which also opens by itself on its first
start. **The trade-off:** DLSS frame generation costs this card more than
FSR 3 does (22 to 24 real frames a second instead of 27), and frame
generation never makes the game answer faster: at 4x you see 92 frames a
second, but the game still reacts at about 22. For the quickest response
use FSR 3 at 2x, or no frame generation (39). Keep the shown rate under your
monitor's refresh rate.

- **The first launches are slow, and that is expected.** The first start
  translates the title's shaders (minutes) and the driver compiles each
  pipeline the first time it is drawn. A launch may even end in the title's
  own watchdog while that goes on; start it again. Each launch writes down
  what it needed, so it gets smoother over the first two or three.
- **The first start asks once whether to download NVIDIA's DLSS files**
  (RTX cards). Either way works: in the cell DLSS Quality measured 31.4 and
  Performance 31.7 against 30.9 without it (on the build of 27 November).
  The card's time there goes to the number of commands, not to pixels.
- **Known crash, with a way round it:** with AMD's FSR 3 files fetched and
  `--dlss off`, the start prepares FSR 3 and the program ends during the boot
  screens ([report](https://github.com/trustno1-coder/VIctory-NVIDIA/issues/459)). Add `--no-framegen-ready`.
- **F3** shows the stats panel, **F1** the settings menu (console profile,
  picture size, frame rate cap, the light estimate and the main switches).
- Nothing is written into your game folder: caches, saves, settings and logs
  are under `%LOCALAPPDATA%\victory`.

Other ways to run it:

| | |
|---|---|
| `victory.exe play <exe>` | Series X profile at 2560x1440: sharper, slower (23 here) |
| `victory.exe play <exe> --res 1440 --dlss performance --framegen 2 --fg-type fsr` | Series X at 2560x1440 from a 1280x720 scene, with frame generation (33 rendered, 66 shown here) |
| `victory.exe play <exe> --series-s --s-1440 --dlss performance` | experimental: the Series S profile with a 2560x1440 picture (38 here, 34 and 68 with frame generation). Only with DLSS Performance: another scene size stops the title at its start |
| `victory.exe play <exe> --res 1080to1440` | Series X, scene at 1920x1080 (26 here) |
| `victory.exe play <exe> --series-s --fps 30` | the title's own frame rate |
| `victory.exe play <exe> --series-s --set VICTORY_MOUSE_CAPTURE=1 --set VICTORY_PAD_KEYS=pc` | keyboard and mouse (below) |
| `victory.exe play <exe> --series-s --set VICTORY_X=1` | add or override a switch |
| `scripts\play-foxhound.ps1 -Exe <exe> -SeriesS` | the same from PowerShell, with a log file |

**DLSS**, **DLSS frame generation** (RTX 40 and 50) and **AMD FSR 3 frame
generation** (any card) come with the tree this is built on. Their files are
NVIDIA's and AMD's, under their licences, fetched from their own GitHub by
`victory.exe get-dlss` and `get-fsr` and never part of this repository;
[docs/dlss.md](docs/dlss.md) has the details.

### Keyboard and mouse

The title takes its camera from a controller's right stick alone. With
`--set VICTORY_MOUSE_CAPTURE=1` (or F1, MOUSE CAPTURE) the mouse is that
stick: it turns the camera, the left button is the right trigger, the right
button the left one, the middle button a press of the stick. With
`--set VICTORY_PAD_KEYS=pc` the keyboard has this layout (the names are the
Xbox buttons; what each does is the game's choice):

| Key | Button | Key | Button |
|---|---|---|---|
| W A S D | left stick | Left Shift | A |
| Space | X | F | Y |
| R | B | Tab | LB |
| Q or E | RB | Left Ctrl | left stick's press |
| C or H | right stick's press | V | View |
| Enter | A | Backspace | B |
| Esc | Menu | arrows | D-pad |

`VICTORY_PAD_KEYS=pc,G=Y,Space=A` changes single keys. The mouse's feel:
`VICTORY_MOUSE_LOOK_SPEED` (pixels a second that are the whole stick, 2400:
lower turns more for the same hand), `VICTORY_MOUSE_LOOK_DEADZONE` (percent,
20: raise it if slow motion does nothing), `VICTORY_MOUSE_LOOK_VERTICAL`
(percent; negative turns up and down round), `VICTORY_MOUSE_LOOK_BANK`
(milliseconds of full turning kept after a fast flick, 350),
`VICTORY_MOUSE_LOOK=0` (off). Checked by a script, not yet tuned by hand.

## What Neo adds

Changes on top of the tree it is built on, each measured in the game on the
PC above. The first three were sent to that project as pull requests; the
others have not been sent yet:

1. **The Series S profile keeps the title's own upscaler** where no DLSS is
   set up. The title picks FSR 4 on a Series S; translated, that is the
   dearer of the two. 28.5 to 30.9 frames a second in the cell, 88 to 38 MB
   of title memory copied a frame. (With DLSS or frame generation set up the
   title's FidelityFX path is left as it is: they need it.)
2. **A pipeline cache left by other launches is dropped once.** Here a cache
   filled by launches of other configurations drew a shirt without its
   print, and a fresh one drew it right. Neo drops a cache it has not
   written its list of static samplers beside, once; every launch then
   makes those samplers in the same order. That order is what goes wrong
   on fxceless's tree ([measured](https://github.com/fxceless/victory-fork/issues/1459)),
   but on this tree pipelines with static samplers never come from the
   cache, so **the cause of the missing print here is not known yet**: the
   fresh cache is what fixed it, not the order. (Pull request in draft
   until that is tested.)
3. **The console's per-lane descriptor loops run once instead of once per
   distinct value** (a [pull request](https://github.com/trustno1-coder/VIctory-NVIDIA/pull/458),
   in draft). The translator proves only some of these loops and runs the
   rest as loops that cost four group barriers a pass on a card whose waves
   are half as wide as the console's. A check of the loop's shape proves
   32,106 more of them: the title's commands take the card 24.4 ms a frame
   in the cell where they took 27.6 (each command timed on its own), one
   program alone 3.5 ms less. It was out of the build for a day because a
   wall in the cell showed a dark patch in 3 runs of 5 with it; the patch
   turns up as often without it (see above), so it is back in.
4. **The layer's threads stopped standing in each other's way** (28
   November). A timeline of the frame showed where they did:
   - The eight threads that record the title's lists each lost 3.3 of the
     22 ms a frame they work waiting for one lock, to hand back objects the
     title had let go of. Each now has a queue of its own.
   - On a processor of two dies the title keeps its threads on one die
     (its own choice of sixteen processors) and the layer's ran on both,
     half the time beside the title's, whose main thread's own work is the
     longest part of a frame. They now keep to the other die
     (`VICTORY_OWN_CPUS=auto`), and the lists are translated by four
     threads there where eight ran everywhere.
   - Five to eight of the title's threads at a time stood 2 ms and more in
     their write faults behind the write tracker's lock
     (`VICTORY_FAULT_UNLOCKED=1`, a switch of the tree's, now on), a store
     that faults is done beside the guard (`VICTORY_STORE_BESIDE=1`, the
     same), and a fault asks about its one page where it asked about a
     region of hundreds of megabytes (17 to 3 ms a frame of the title's
     threads' time).
   - The loop that kept the card's clocks up took a tenth of the card here
     (`VICTORY_CARD_AWAKE=0`).
   Together with the loops above: 30.7 to 38.9 frames a second in the cell,
   the same draws, the picture the same within what two runs differ by.
   What limits it now, each at about 25 ms a frame: the title's own main
   thread (22 ms of its own work), the layer's thread that prepares the
   card's work (23 ms), and the card (23 ms). (A later test took the card
   off that list: with half the pixels to draw the frame rate is the same.)
5. **The game keeps its speed above 30 frames a second**, and **keyboard and
   mouse** (both above).
6. **Rooms without the white glow** (28 November). In the first house of the
   story a terrarium's glass was a white box, a table top, a patch of floor,
   a microwave's door and a wall clock were white, and white specks stood in
   the air. Two things, both the sky's light getting into a room because the
   title's rays, which would find the walls, do not run:
   - The reflections the title resolves after tracing hold the sky's light.
     [Ahyildiz's change](https://github.com/trustno1-coder/VIctory-NVIDIA/pull/818)
     (from TaynanGT/Vice-Tay and Serph91P's work on avatarmanz's tree, an
     idea of beloooo's) holds them to the light around; Neo has it on. With
     it the glass is clear, the snake behind it is seen, and table, floor,
     door and clock are as they should be.
   - The dust in the air takes its light from a volume the title's rays
     fill, which held the sky's light too. `VICTORY_AMBIENT_ALPHA` (new in
     Neo) bounds it as the tree bounds the air's light: in a dark part of the
     picture 20 specks without it, 3 with it.
   Each was flipped on and off inside one run, in one view, because that
   save starts in a room of its own choosing every time; on the deck outside
   the picture is the same with and without, but for a glass door that is
   darker. Neither costs frame rate that can be measured (39.3 against 39.4
   in the cell).
7. **The tree it is built on, as of 28 November** (its `main` at `63b902f`):
   frames are shown as soon as they are presented (38.5 against 37.7 here),
   the keyboard's stand-in pad reads its letter keys by their place, not
   by their letter, and there are fixes to shaders and to the loader. One of its new defaults is left off: the memory stack
   (`VICTORY_SLOT_EVICT`, `VICTORY_ALLOCATOR_TRIM`, `VICTORY_BUDGET_PACK`)
   ran 38.5 frames a second here where 39.4 ran without, and the process
   held as much memory either way.

8. **Mirrors reflect** (28 November, evening). The bathroom mirror of the
   first house showed the sky. The title draws what a mirror shows as a
   second view of its own, and two things kept that view empty and then
   black:
   - The title marks the mirror's pixels by writing the view's depth image
     from a pixel program, in the same list of commands that then draws the
     view against it. The layer keeps such writes beside the depth image and
     brought them over only when the list closed, so every draw of the view
     was tested against the image as it had been and drew nothing. They are
     now brought over before the next draw that tests against the image.
     (invismann's
     [pull request 1541](https://github.com/trustno1-coder/VIctory-NVIDIA/pull/1541)
     to the tree this is built on does the same thing more generally, found
     independently; it had not been tied to mirrors.)
   - The title lights the view from the probes its rays fill, so without
     the rays the view had the sun's direct light alone: a black room.
     Right before the title draws the sky into the view, Neo adds the light
     around (what the estimate gives the room itself) times each surface's
     own colour. `VICTORY_MIRROR_AMBIENT=<multiple>` scales it, `0` turns it
     off.
   The mirror now shows the character and the room behind him, about as
   bright as the room beside it; its light has no direction, so faces in it
   are flatter than on the console. Checked in that bathroom at 1920x1080 and
   at 2560x1440. The cell ran 38.8 frames a second in one run where the
   builds before ran 39.0 to 39.5, and 32.9 against 32.3 to 32.5 at
   2560x1440 with frame generation: no cost that stands out of the runs'
   own spread.
9. **2560x1440.** The interface is the right size there (menus and HUD were
   1.5 times too large): Remorc-e's
   [pull request 541](https://github.com/trustno1-coder/VIctory-NVIDIA/pull/541)
   is carried. New in Neo, and experimental: the Series S profile with a
   2560x1440 picture (`--series-s --s-1440`), which is that console's
   lighter scene shown at the larger size.
10. **For the title's own rays** (`VICTORY_BVH_BUILDER=1`, still off):
    gtport646 found ([issue 3](https://github.com/KyleS98/VIctory-Neo/issues/3))
    that one program of 64-lane waves, which sums the shader bins' offsets,
    was run as two halves each summing alone; it now takes the exact form.
    CowboyBingus's
    [pull request 1161](https://github.com/trustno1-coder/VIctory-NVIDIA/pull/1161)
    (`VICTORY_BVH_SIZE_COPY=1`) is carried. With both, the first house is no
    longer grey and blotchy with the rays on. And
    `VICTORY_BVH_WATCH=1` counts what the title asks its builder for (it
    asks in Direct3D 12's own structures: in the cell, per frame, about 50
    bottom-level structures, refits where read, and one top-level build of
    1,800 instances).
11. **Carried from open pull requests to that tree and measured here, with no
    gain on this PC** (39.5 against 39.4 in the cell; 32.3 against 32.5 at
    2560x1440): 1014 (Mikael Järvinen), 1038 (shreezzz), 394
    (BlackBookOfficial), 1094 (Ethan Anderson). Their authors measured gains
    on other cards and with less memory. 1093, by the same author as 1094,
    is not carried: together with Neo's own placement of threads it stalled
    the game here (28.6 frames a second with frames of seconds).

12. **A full card frees textures again while the PC is short of memory**
    (28 November, late;
    [issue 7](https://github.com/KyleS98/VIctory-Neo/issues/7), reported on
    an RX 6900 XT with 16 GB beside 32 GB of RAM). Idle textures leave the
    card by two rules: the card's own, as it nears its limit, and one for
    the PC's memory, which takes only textures whose title memory is no
    longer mapped. Since pull request 394 was carried, the PC's rule was the
    only one asked while the PC's memory was tight (under 8 GB of commit
    left, or under a quarter of RAM): a card at its limit let nothing else
    go, new textures waited ("no room, new textures wait" for 12 of that
    session's 21 minutes), and walls stayed black. Both rules are asked now
    (`VICTORY_SWEEP_BOTH=0`: as it was). Imitated here with the card's
    budget held to 11 GB (`VICTORY_VRAM_BUDGET_MB`) and the PC's room to
    3.7 GB (`VICTORY_HOST_ROOM_MB`, new, a test): no room in 22 of 53
    samples and 9,500 textures waiting before; room in all 53 and 700
    waiting after, with the cell's wall textures back.

13. **Upstream's main of 29 November is in** (`f9dfb76f`, 388 commits past
    the base before: faces that showed only eyes and teeth, the trees' culling
    on NVIDIA cards, the title's own temporal pass as an option, a
    mouse-and-keyboard bindings file, and much more; that tree's README has
    them). Where Neo goes another way than that tree:
    - **No compute program of the title is refused on an NVIDIA card.**
      Upstream's main refuses 38 of them there since two stricter rules in
      its translator (its pull request 43, a proof for writes to a wave's
      shared memory, and a rule that keeps a skip around any loop): the
      reflections' ray prepass, the temporal resolves, the particles'
      updates, the shadows' classification. Merged as it was, rooms and
      title cards came out white here, and with the worst of it mended the
      sun still did not reach characters (the cell's window: no light on
      the hair and the shoulder). Neo takes both rules back out and carries
      aventureroestelar-source's open
      [pull request 1504](https://github.com/trustno1-coder/VIctory-NVIDIA/pull/1504)
      (the shader part: wave64 programs folded exactly onto 32-lane cards),
      with which 17 of those programs have an exact form where they had an
      approximate one. A full preload leaves no shader untranslated (6
      before the merge).
    - **Neo's own placement of threads stays, upstream's is off**
      (`VICTORY_CACHE_CORES=0`, `VICTORY_SUBMIT_CORE=0`). Together they
      stalled on a Ryzen 9 9950X3D: 31.9 frames a second with frames of up
      to 2.2 s, and upstream's alone 8.1, where Neo's alone ran 34.9.
    - The fix of item 12 is in this tree's shape (its sweep also has a
      flush on F7 and F8).
    - Of the pull requests of items 10 and 11, 394 and 1161 are upstream's
      own now, and 1094, closed there, is no longer carried; 1014 and 1038
      still are.
    - Upstream leaves the reflections' miss program out for opaque and
      transparent surfaces; that is kept here (`VICTORY_RAYMISS_KEEP=1` runs
      it, and Neo's stand-in after it, as before the merge: 32.2 and 33.1
      frames a second in the cell where it runs 33.5 without).
    The prologue's cell at 2560x1440 with frame generation: 33.5 frames a
    second in two runs (33.0 and 33.1 before), frames of 29.4 ms at the
    median and 41.5 at the 99th percentile (30.0 and 44 to 45). Over the
    opening and the cell its frames match the build before's as closely as
    two runs of that build match each other.

**What else was measured** for speed on 28 November, method by method, with
frame times: [docs/speed-methods.md](docs/speed-methods.md). In short: on
this PC the frame is no longer the card's (half the pixels to draw changes
nothing) but the title's own main thread and the layer's thread that
prepares the card's work, and where the threads run is worth more than any
switch (nothing pinned: 34.8; as shipped: 39.4).

Tried on 28 November and left out, for no gain measured: asking the write
tracker about a submission's memory on a helper thread beside its start
(view memory and the kernel's part), reading the pages' last writes with no
lock, leaving out a barrier's wait where no shader ran since the one before
(67 of 694 a frame), `VICTORY_GUARD_HOT`, a core of its own for the
preparing thread, two frames in the line in place of one, more submissions
joined into one (it seemed to bring the dark patch more often: 3 runs of 5).

Also in the tree, off by default: `VICTORY_GUARDS_SPIN=<microseconds>`, a
shorter wait on the write tracker's lock. A profile had the thread that
prepares the card's work asleep behind that lock 2 ms of every 32 ms frame.
With the switch at 40 that thread's time fell by 2 ms in one pair of runs
and by nothing in another, and the frame rate did not move in either: the
graphics card is as close to its limit as that thread is. It is there for
whoever measures on a faster card.

Found with the tree's own tools: its frame line and timing run, its sampling
profiler, and A/B switches that flip while the game runs.

## Built on

Neo is the newest link of a chain, and nearly all of the code is other
people's:

- **[Marvisak/VIctory](https://github.com/Marvisak/VIctory)**: the loader, the
  runtime, the Direct3D 12 back end and the shader recompiler.
- **[fxceless/victory-fork](https://github.com/fxceless/victory-fork)** and the
  people whose pull requests it carries: where most of the layer grew up.
- **[readmet3xt-lab/foxhound](https://github.com/readmet3xt-lab/foxhound)**:
  the base that first held 30 frames a second: list calls translated on
  eight threads, work done on the card instead of waited for, the light
  estimate, fewer stalls.
- **[trustno1-coder/VIctory-NVIDIA](https://github.com/trustno1-coder/VIctory-NVIDIA)**:
  the tree this one is taken from (its `main` of 2026-11-27): the launcher
  built into the program, the F1 menu, the stats panel, DLSS and frame
  generation, and the pull requests of its contributors.
- **Ahyildiz** ([#818](https://github.com/trustno1-coder/VIctory-NVIDIA/pull/818):
  the reflections held indoors) and **ballsimulation**
  ([#501](https://github.com/trustno1-coder/VIctory-NVIDIA/pull/501): the big
  card copies compared where written lately, in the tree and off unless
  asked for), whose open pull requests to that tree are carried here.
- **Remorc-e** (541: the interface's size at 2560x1440), **CowboyBingus**
  (1161), **Mikael Järvinen** (1014), **shreezzz** (1038),
  **BlackBookOfficial** (394) and **Ethan Anderson** (1094), whose open pull
  requests to that tree are carried too, and **gtport646**, who found the
  shader bins' fault and wrote it up here.
- And everyone those name: avatarmanz, DexNom, Belobug, Vice-Tay and more.
  Their READMEs are kept here: [VIctory on NVIDIA](docs/README-nvidia.md),
  [foxhound](docs/README-foxhound.md), [fxceless](docs/README-fxceless.md),
  with what each found in [docs/findings.md](docs/findings.md).

Before 2026-11-27 `main` held an earlier snapshot of fxceless's line. It is
still in `main`'s history, and our frame-rate work on that line (20 to 22
frames a second in the same cell, with a print missing from the picture) is
on the `integration/*` branches.

## Reporting a problem

Open an issue with your card, driver, processor, RAM, the command you ran
and what you saw, in words. The log of a run is under
`%LOCALAPPDATA%\victory\logs`. **Never attach anything from the game**: no
files, dumps, shader dumps or screenshots.

## License

GPL-3.0-or-later, as VIctory. See [LICENSE](LICENSE); the one file that is
not covered is named in [docs/asset-policy.md](docs/asset-policy.md).

Much of this code, in every link of the chain, was written with AI
assistance (here: Claude Code).
