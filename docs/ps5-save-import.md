# Bringing a save over from the PS5 version

A save of the PS5 version of the game can be continued here. Both consoles
write the same save file; only the wrapping around it differs, and Neo makes
that wrapping.

The format and the way to get the file out of the console were worked out by
[ScarlettPort](https://github.com/ZigZagBoi1/ScarlettPort) (GPL-3.0-or-later);
the code here is a port of its `launcher/src/ps5save.rs`, with one change
that matters ([below](#what-is-done-differently-from-scarlettport)).

This is for your own save from your own console. It needs a PS5 on which an
FTP server can run while the game runs, which in practice means a console
with custom firmware. A stock console only gives encrypted save images (the
`sdimg_` files, or the PS Plus cloud), and nobody but the console can read
those.

## 1. Get the readable save file

Follow ScarlettPort's guide for this part, which is theirs and is kept up to
date there:
[docs/PS5_SAVE_IMPORT.md](https://github.com/ZigZagBoi1/ScarlettPort/blob/main/docs/PS5_SAVE_IMPORT.md),
steps 1 and 2, with its script `scripts/ps5-save-grab.py`. In short: the
game has a save open for under a second each time it saves or loads, and the
script copies it over FTP in that moment.

What you end up with is a file of a few hundred kilobytes whose name starts
with `SARC` and four digits (`SARC0000` is slot 1, `SARC0015` the autosave)
and whose first four letters are `ASAV`.

## 2. Import it

Either way the save goes into the **first free manual slot**. Nothing is
replaced, and the saves as they are are zipped first.

**With the game closed:**

```
victory.exe import-ps5-save C:\path\to\SARC0001
```

It answers with the slot it used, for example
`Imported "Gear Up" into slot 2`, and where the zip of your saves as they
were went (`save-backups` in the game's data folder under
`%LOCALAPPDATA%\victory\data`).

**From the game:** put the file into the `Saves` folder beside
`game_scarlett_master.exe` (F1's EXPORT SAVE makes that folder; make it by
hand if it is not there), then F1, IMPORT SAVE, pick the file, Enter twice.
The game restarts with the save in a free slot; the log says which (a line
starting "PS5 save import"). The zip of your saves as they were goes into
`Saves`.

Neo must have been played once before, to the first autosave, so that its
save folder exists.

## 3. Load it

In the game: Game, Load Game. The save is listed with its own name,
percentage and date. Load it, then save once in the game: from then on it is
an ordinary save of this PC.

## What was tested, and what was not

Tested here on 1 December 2026 (RTX 3090 Ti, the Series X build):

- The header built for a save file is, byte for byte, the header the game
  itself wrote for that file (all three containers of a test save folder).
- A save file imported with the command into manual slot 1, as the only save
  there: the game's Load menu lists it with its name, percentage and date,
  and loads it (the prologue's cell, 33 frames a second, the picture as
  ever).
- The same with one byte of the header's check value spoilt: the game does
  not take it and starts a new story. So the check values are what gets a
  save listed.

**Not tested here: a file copied from a PS5.** The file used was an autosave
this layer's own game wrote, taken out of its container and imported into
another slot as if it had come from a console. ScarlettPort reports one real
PS5 save (11 %, game version 01.002.001, firmware 13.60) loaded with its
importer; a field in the file that names the platform (1 on PS5, 2 on Xbox)
is left as it is there and here. If you try this with a console's file,
please say how it went in an
[issue](https://github.com/KyleS98/VIctory-Neo/issues), either way.

## What is done differently from ScarlettPort

ScarlettPort's importer writes the new slot's name and number into the save
file (at 0x128 and 0x15c) when the save goes into another slot than it came
from. Tried here, that makes the game **list the save and then answer
"Couldn't load"** when it is picked:

| the file in manual slot 1 | listed | loads |
|---|---|---|
| untouched (still calls itself `SARC0015`, slot 15) | yes | **yes** |
| only the slot's name rewritten | yes | no: "Couldn't load" |
| only the slot's number rewritten | yes | no: "Couldn't load" |
| both rewritten (as the importer does) | yes | no: "Couldn't load" |

So Neo leaves the file byte for byte and only builds the header around it.
The file has a 32-bit value at 0x160 that is none of the hashes tried (the
game's own hash over any stretch of the file's header, CRC-32, Adler-32); it
may be what covers those fields. An import into the same slot the save came
from changes nothing in the file, which may be why this did not show there.

## If it does not work

| What you see | What it means |
|---|---|
| "not a readable save file" | An `sdimg_` image or another file. Use the file from step 1. |
| "the game's settings or profile file" | Pick the file named `SARC` and four digits. |
| "incomplete" | It was copied while the game was writing it. Catch it again, during a load. |
| "no saves yet" | Start the game here once and let it reach the first autosave. |
| "all fifteen manual slots are taken" | Delete one in the game's Load menu. |
| Listed, but "Couldn't load" | The file was cut short or changed on the way. Catch it again during a load, and do not edit it. |

## The format, for the record

The save file starts with `ASAV` and a header of 0x170 bytes: the kind at 8
(1 for a save slot), the packed and unpacked sizes at 0x18, the time at
0x20, the save's name at 0x28 (UTF-16), the slot's name at 0x128 and number
at 0x15c, the file's length at 0x168.

The Xbox version keeps it in a container (`SARC0003~<FNV-1a of the name>`)
of two blobs: `Save Game Data`, the file, and `Save Game Header`, 296 bytes:
6, the file's length, a hash of the file at 8, the header's own check value
at 12, then the time, a field from the file's 0x154, the two sizes and the
name. Both check values are Jenkins one-at-a-time hashes with the bytes
taken as signed; the header's own is chained over its time, name, three
4-byte fields and the first hash. The code is
`crates/victory-gpu/src/ps5save.rs`.
