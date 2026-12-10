# Maniac Mansion (V2 enhanced, DOS) — machine-executable winning path

Derived from the decompiled scripts in this directory and from the raw `mansiond/NN.LFL` bytes. Nothing was run. Game knowledge from memory is marked **[memory]**; everything else is quoted from scripts.

## 0. Read this first

### 0.1 The room dumps are shifted by 4 bytes

Every `;; verb N` block and every ENTRY/EXIT block in `room-NN.txt` starts 4 bytes late. `descumm -u` skipped a 4-byte header that is not there, so the first instruction(s) of each handler are missing and the next few lines can be garbage until the decoder resyncs. Global `script-NNN.txt` files are correct.

Evidence, room 51 door 177, raw bytes of the `Open` handler at object offset 0x1B: `42 79 07 3b 00 00` = `startScript(121); setState08(59); stop`. `room-51.txt` shows `stopObjectCode(); stopObjectCode(); startScript(122)` there, which is the code 4 bytes further on. Same for room 21 ENTRY: bytes `42 37 48 ac 01 00 02 00 1c 14` = `startScript(55); if (Var[172]==1) startSound(20)`, dumped as `putActor(0,2,0); startSound(20)`.

Fix for `tools/dump_scripts.py`: pass `data[obcd + voff - 4 : obcd + osize]` (and `data[excd - 4 : ...]`, `data[encd - 4 : ...]`) to descumm.

Because of this I re-disassembled all object code from the LFL bytes with a small Python disassembler (opcode table taken from `scummvm/engines/scumm/script_v2.cpp`). Appendix B holds the corrected listings for every object on the route. The disassembler is at `/private/tmp/claude-501/-Users-janez-Repos-claude-mansion/0aedd329-afc5-4d1e-b8be-70ca9d2c8b43/scratchpad/dis.py` (temporary location).

### 0.2 Proof references

- `B:61@003C` = Appendix B, object 61, object-relative offset 0x003C. To find the same line in `room-NN.txt`: inside the `;; verb N` block whose table entry is `N@voff`, dump offset = object offset − voff − 4. If that is negative the line is one of the lost bytes.
- `s044 [00AD]` = `script-044.txt`, offset 00AD (these are reliable as dumped).

### 0.3 Conventions

- Sentence = `verb objA [objB]`. The handler that runs is always **objA's** (sentence script, s002 [01A9] `doSentence(VAR_ACTIVE_VERB,OBJ1,OBJ2,1)`). I give the form that hits the handler directly. Most inventory items also carry a swap handler `doSentence(11,OBJ2,OBJ1,0)`, so "Use item in thing" works too; noted where relevant.
- Give to an actor: `3 obj actorId` (s002 [0031]–[00AA]). The kid walks to within 4 of the actor first, and must end within 4 or it prints "I'd better get closer."
- Any other verb: the kid walks to the object and must end within distance 2, else "I can't reach it." and nothing happens (s002 [0177]–[0195]). So teleport the kid near the object's walk-to point; Appendix B gives it per object as `putActor(x,y)` (x in 8-px cells, y = walk cell × 4; approximate).
- State bits (names from `script_v2.cpp`): `st08` = "state08" (door open / item gone / switch thrown), `st04` = locked, `st02` = untouchable, `st01` = pickupable. Scripts 10 and 11 are the generic open/close: set/clear st08 of the active object (s010, s011).
- `owner(o)`: 15 = lying in a room, 1..7 = kid, 14 = "inside something", 0 = gone.
- Variables: `VAR_EGO` = Var[0], `VAR_ROOM` = Var[4], cursor mode = Var[21].
- Bit variables: `setBitVar(base, i, v)` touches bit `(base+i) & 15` of `Var[(base+i) >> 4]`.
  - strong kid k: `Var[184] & (1 << k)` (base 2944)
  - kid k frozen/caught: `Var[184] & (1 << (8+k))` (base 2952)
  - room r dark: base 2816, i.e. `Var[176 + (r >> 4)] & (1 << (r & 15))`
- Actor ids (s001): 1 Syd, 2 Razor, 3 Dave, 4 Michael, 5 Bernard, 6 Wendy, 7 Jeff, 8 kid in radiation suit, 9 Dr Fred, 10 Nurse Edna, 11 Weird Ed, 12 Dead Cousin Ted, 13 Purple Tentacle, 14 Green Tentacle, 15 Meteor Police officer, 16 Meteor, 19 Plant, 23 Sandy.
- `running(n)` = isScriptRunning(n), `room(a)` = getActorRoom(a).
- `delay(n)` is in 1/60 s. `cutscene()` freezes all other scripts (ScummVM `o2_cutscene` → `USERSTATE_FREEZE_ON`), and so does keypad mode (`cursorCommand(31,3)`, s044 [0009]). All timers below are therefore in *unfrozen* ticks; use the predicates in section 3, not wall-clock time.

## 1. Summary

**Ending:** script 63 is the good ending (`"Congratulations! You won the game!"`, s063 [028D]). It is started from three places: s118 [00D8] (publishing contract), s130 [009C] (meteor launched in the Edsel, Var[162]==2) and s126 [018B] (Meteor Police, Var[162]==3).

**Route chosen: Meteor Police, with Bernard (5) and Dave (3).** Why:

- It is the only ending that needs no radiation suit, no handling of the meteor and no item chain beyond one radio tube. Once the police cutscene (script 43) has set Var[162]=3, the win is a single sentence: turn off the switch in the meteor room (`5 176` → script 126 → script 63).
- The same police visit drops the badge (object 214) that removes Purple Tentacle (script 157), so no second puzzle is needed for him. The other two ways past him need Weird Ed's plans (Var[93], s093) or the Green Tentacle's record contract (bit 2960, s110).
- Bernard is mandatory: only he may take the tube (B:73@001F) and fit it (B:398@0020). Dave is the second pair of hands; any non-Bernard kid would do.
- Resident contact is limited to one deliberate capture by Nurse Edna (used as the legitimate way into the dungeon), one Weird Ed errand that is waited out, and Purple Tentacle, who is handed the badge.

**What must be true for the police to succeed** (s043 [0076]–[007E]): both dungeon doors open, `st08(160)` and `st08(163)`, at the moment script 43 runs. 160 needs both padlocks opened with the glowing key 141 (pool bottom). 163 needs the keypad (script 46).

**Lab door code:** Var[59..62]. It is 100,0,0,0 at start (s131 [0000]) and only becomes a real code when Dr Fred plays Meteor Mess (script 101 → script 102), which requires the attic wires to be fixed. See section 5: the keypad script accepts any entry whose 4th digit is *wrong*, so the main route does not need the real code. This is read from the bytes, not confirmed in a running engine.

**Two ways to use the table in section 2:**

- Full legitimate route: every row, 2 kids, 77 rows, about 120 sentences (most are opening and walking through doors) plus 16 keypad presses.
- Teleport-minimal: only the rows marked **E** (10 sentences plus 8 keypad presses). Everything else exists to reach places or make things clickable. Section 2.3 lists them.

## 2. Ordered steps

Class column: **E** = state change needed even if you teleport; **L** = only needed to get somewhere or to make an object clickable in the UI; **S** = walk-to handler with side effects worth knowing (it starts a timer or a resident).

Door rows: `1 door` is only needed while `st08(door)==0`. A `13 door` row can be replaced by a teleport unless marked S.

### 2.1 Full legitimate route (Dave = 3, Bernard = 5)

#### Phase A — front door

| # | Kid | Room | Sentence | Meaning | Preconditions | Expected effect | Proof | Cl |
|---|---|---|---|---|---|---|---|---|
| A1 | 3 | 44 sign | `13 258` | Walk to left edge | — | Dave → room 1 | B:258@0013 | L |
| A2 | 5 | 44 | `13 258` | same | — | Bernard → room 1 | B:258@0013 | L |
| A3 | 3 | 1 front | `10 54` | Pull door mat | st08(54)=0 | st08(54)=1. Key 55 is a child of the mat (parent state 1) and becomes clickable | B:54@001F, @0038 | L |
| A4 | 3 | 1 | `14 55` | Pick up key | — | owner(55)=3 | B:55@0018 | L |
| A5 | 3 | 1 | `11 55 61` | Use key in front door | owner(55)=3, st04(61)=1 | st04(61)=0, then queued `1 61` → script 10: st08(61)=1, st08(67)=1 | B:55@001B–0024, B:61@0027–002D, s010 | L |
| A6 | 3 | 1 | `13 61` | Walk through front door | st08(61)=1 | First time only: Var[138] 0→1, scripts 148 and 152 start, Edna (10) placed in room 7, st08(89)=1. Dave → room 10 | B:61@005B–007A | L, S |
| A7 | 5 | 1 | `13 61` | same | st08(61)=1 | Bernard → room 10 | B:61@007A | L |

Alternative for A5: `8 61 55` (B:61@003C).

#### Phase B — while Edna is in the kitchen (do not enter room 7 until W1, section 3)

| # | Kid | Room | Sentence | Meaning | Preconditions | Expected effect | Proof | Cl |
|---|---|---|---|---|---|---|---|---|
| B1 | 5 | 10 hall | `1 70`, `13 70` | Open / walk through right door | — | st08(70)=st08(71)=1; Bernard → room 3 | B:70@001B, @0027 | L |
| B2 | 5 | 3 living | `1 72` | Open old fashion radio | — | st08(72)=1 (tube 73 is its child, becomes clickable) | B:72@002E | L |
| B3 | 5 | 3 | `14 73` | Pick up radio tube | VAR_EGO==5 | owner(73)=5. Any other kid: "I don't know how this stuff works!" | B:73@001F–0025 | **E** |
| B4 | 5 | 3 | `13 71` | Back to hall | st08(71)=1 | Bernard → room 10 | B:71@0027 | L |
| B5 | 5 | 10 | `9 351` | Push gargoyle | — | Script 149: st08(69)=1 for as long as Bernard's x/y do not change; it clears st08(69) the moment he moves | B:351@001D, s149 | L |
| B6 | 3 | 10 | `13 69` | Walk through secret door | st08(69)=1 (Bernard still holding) | Dave → room 8 | B:69@0032 | L |
| B7 | 3 | 8 basement | `4 335` | Turn on light | optional | dark bit of room 8 cleared (Var[176] bit 8) | B:335@0021 | L |
| B8 | 3 | 8 | `14 158` | Pick up silver key | — | owner(158)=3 | B:158@001F | L |
| B9 | 3 | 8 | `13 154` | Stairs up | — | Dave → room 10 (Bernard may let go now) | B:154@0019 | L |
| B10 | 3 | 10 | `13 230` | Stairs up | — | Dave → room 11 | B:230@0019 | L |
| B11 | 3 | 11 hall 2 | `1 180`, `13 180` | Left door | — | Dave → room 14 | B:180@001B, @0027 | L |
| B12 | 3 | 14 art | `14 198` | Pick up bowl of wax fruit | — | owner(198)=3 | B:198@0026 | L |
| B13 | 3 | 14 | `13 197` | Back | — | Dave → room 11 | B:197@0027 | L |

#### Phase C — steel security door (copy-protection keypad)

| # | Kid | Room | Sentence | Meaning | Preconditions | Expected effect | Proof | Cl |
|---|---|---|---|---|---|---|---|---|
| C1 | 3 | 11 | `11 500` | Use keypad | st08(182)=0, Var[192] ≤ 2 | Var[192]++; script 167 computes Var[63..66], sets Var[128]=1, starts script 44: current room 43, camera 60, Var[69]=1 | B:500@0019–0030, s167 [0004]–[011C] | L |
| C2 | — | 43 | four presses: `13 (520+Var[63])`, `13 (520+Var[64])`, `13 (520+Var[65])`, `13 (520+Var[66])` | Enter access code | Var[69]==1; before each press Var[68]==255 | Var[67]==0; after delay(120): st08(182)=1, st08(193)=1, Var[192]=0 | s044 [0066]–[00B6], s167 [0125]–[0144] | L |
| C3 | 3 | 11 | `13 182` | Walk through | st08(182)=1, Ed not within 2 | Dave → room 13 | B:182@0038–0049 | L |

A wrong entry is a hazard (H1). See section 5.3 for the symbol objects. Do not `1 182` or `11 500` while the door is open: the handler first closes it and then prompts again (B:500@0019–0028).

#### Phase D — pantry, then feed Green Tentacle

| # | Kid | Room | Sentence | Meaning | Preconditions | Expected effect | Proof | Cl |
|---|---|---|---|---|---|---|---|---|
| D1 | 3 | 13→11→10 | `13 193`, `13 179` | Back down | st08(193)=1 | Dave → room 10 | B:193@005F, B:179@0019 | L |
| D2 | 3 | 10 | `1 68`, `13 68` | Kitchen door | **W1**: !running(152) and room(10)≠7 | Dave → room 7. If script 152 is still running this starts script 153 and Edna captures him | B:68@001B, @0027–003C | L, S |
| D3 | 3 | 7 kitchen | `1 82`, `13 82` | Right door | — | Dave → room 37 | B:82@001B, @0027 | L |
| D4 | 3 | 37 dining | `1 98`, `13 98` | Right door | — | Dave → room 36 | B:98@001B, @0027 | L |
| D5 | 3 | 36 pantry | `14 130` | Pick up fruit drinks | — | owner(130)=3 | B:130@0021 | L |
| D6 | 3 | 36 | `11 125 158` | Unlock pool door with silver key | owner(158)=3 | st04(125)=st04(137)=0, queued `1 125` → st08(125)=st08(137)=1 | B:125@0036–0041, @0021 | L |
| D7 | 3 | 36 | `13 124` | Back to dining room | st08(124)=1 | Dave → room 37. First time: Var[129]=1, script 139 starts (harmless Ed/Edna cutscene about 7.5 min later) | B:124@0027–0037 | L, S |
| D8 | 3 | 37→7→10→11→13 | `13 95`, `13 81`, `13 230`, `13 182` | Walk back up | doors already open | Dave → room 13 | B:95@0027, B:81@0027 | L |
| D9 | 3 | 13 | `13 194` | Stairs up | Var[105]≠1 | Dave → room 12. ENTRY: Green Tentacle (14) at (17,52), script 51 starts, Var[105]=1 | B:194@0019–0054, room 12 ENTRY | L |
| D10 | 3 | 12 | `3 198 14` | Give wax fruit to Green Tentacle | owner(198)=3 | Var[98]=7, owner(198)=0 | B:198@0029, s103 [000D]–[0049] | L |
| D11 | 3 | 12 | `3 130 14` | Give fruit drinks | Var[98]≥7 | Var[99]=1, owner(130)=0; script 51 then ends with Var[105]=0 | s104 [0044], s051 [00BA]–[00DA] | L |

Keep Bernard out of room 12 until Var[99]==1 (H9).

#### Phase E — top floor: Hunk-O-Matic, radio, card key

| # | Kid | Room | Sentence | Meaning | Preconditions | Expected effect | Proof | Cl |
|---|---|---|---|---|---|---|---|---|
| E1 | 3 | 12 | `13 457` | Stairs up | **W2** (Edna settled) | Dave → room 38. First use: Var[103]=1, script 111 starts (package timer, see W3) | B:457@0019–0025 | L, S |
| E2 | 5 | 10→11→13→12→38 | `13 230`, `13 182`, `13 194`, `13 457` | Walk up | Var[99]==1, Var[105]==0, W2 | Bernard → room 38 | as above | L |
| E3 | 5 | 38 | `1 463`, `13 463` | Fourth door | — | Bernard → room 25 | B:463 | L |
| E4 | 5 | 25 Ted | `11 111` | Use Hunk-O-Matic | — | Script 29 (about 7.5 s, others frozen): `Var[184] & 0x20` set. Prints "Ah. I feel much stronger now!" | B:111@002C, s029 [0032]–[003D] | L |
| E5 | 5 | 25→38→21 | `13 109`, `1 460`, `13 460` | To radio room | — | Bernard → room 21 | B:109@0027, B:460 | L |
| E6 | 5 | 21 radio | `6 398 73` | Fix tube socket with radio tube | VAR_EGO==5, owner(73)=5 | owner(73)=14, st08(212)=0, st02(212)=0 | B:398@0020–0033 | **E** |
| E7 | 5 | 21 | `4 399` | Turn on radio | st08(212)=0, st08(157)=0 (power on) | Var[172]=1 | B:399@002C–003C | **E** |
| E8 | 3 | 38 | `13 463` | Park in Ted's room | — | Dave → room 25, off Ed's path | B:463 | L |
| — | | | *wait for W3* | Ed leaves for his package | | | s111, s087 | |
| E9 | 3 | 25→38→26 | `13 109`, `1 462`, `13 462` | Into Ed's room | room(11)∉{26,38} | Dave → room 26. If Ed is in 26 this starts script 91 instead | B:462@0027–0036 | L, S |
| E10 | 3 | 26 Ed | `14 34` | Pick up hamster | room(11)≠26 | Script 116 → pickupObject: owner(34)=3, st08(34)=1. Card key 104 is the hamster's child (parent state 1) and becomes clickable | B:34@001E, s116 [0030]–[003F] | L |
| E11 | 3 | 26 | `14 104` | Pick up card key | — | owner(104)=3 | B:104@001F | L |
| E12 | 3 | 26→38→25 | `13 39`, `13 463` | Park again | — | Dave → room 25 until **W4** | B:39@0027 | L |

Alternatives for E6: `11 398 73`, `11 73 398` (B:73@0049 forwards to Fix), `6 399 73` (B:399@001E forwards to the socket).

#### Phase F — drain the pool, glowing key

| # | Kid | Room | Sentence | Meaning | Preconditions | Expected effect | Proof | Cl |
|---|---|---|---|---|---|---|---|---|
| F1 | 5 | 21→38→12→13 | `13 465`, `13 229`, `13 456` | Walk down | W4 | Bernard → room 13 | B:465, B:229@0019, B:456@0019 | L |
| F2 | 5 | 13 | `11 540` + four presses as C2 | Keypad from inside | st08(193)=0 (Ed's passage closed the door, s087 [0162]) | st08(193)=st08(182)=1 | B:540@0019, s167 | L |
| F3 | 5 | 13→11→10 | `13 193`, `13 179`, `1 67`, `13 67` | Out the front door | — | `1 67` works from inside although Ed re-locked it (no lock check): st08(67)=st08(61)=1. Bernard → room 1 | B:193@005F, B:67@0021, @002D; s095 [011C]–[0122] | L |
| F4 | 5 | 1 | `1 53` | Open grating | `Var[184] & 0x20` | Prints "Easy!"; st08(53)=1, st08(234)=1 | B:53@0028–0068 | L |
| F5 | 5 | 1 | `13 53` | Down | st08(53)=1 | Bernard → room 29 | B:53@009A | L |
| F6 | 3 | 25→38→12→13→11→10→7→37→36 | `13 109`, `13 229`, `13 456`, `13 193`, `13 179`, `13 68`, `13 82`, `13 98` | Walk to pantry and wait there | W4, st08(193)=1 (after F2) | Dave → room 36 | — | L |
| F7 | 5 | 29 under house | `4 66` | Turn on water valve | st08(66)=0 | st08(66)=1; script 75: after 120 ticks st08(139)=1, st02(172)=0, script 12 starts (meltdown clock, H3) | B:66@0024, s075 [0010]–[0024] | L |
| F8 | 3 | 36 | `13 125` | To the pool | st08(139)=1 already (so room 6 ENTRY sets the walk boxes for an empty pool) | Dave → room 6 | B:125@005B, room 6 ENTRY | L |
| F9 | 3 | 6 pool | `13 172` | Ladder down | — | Dave → room 2 | B:172@0019 | L |
| F10 | 3 | 2 pool bottom | `14 141` | Pick up glowing key | — | owner(141)=3 | B:141@0020 | **E** |
| F11 | 3 | 2 | `13 171` | Ladder up | — | Dave → room 6 | B:171@0019 | L |
| F12 | 5 | 29 | `5 66` | Turn off water valve | no kid in room 2, st08(157)=0 | st08(66)=0; script 75: after 120 ticks st08(139)=0, script 13 runs and stops script 12 | B:66@002D, s075 [0029]–[0031], s013 | L |

F7→F12 must fit inside script 12's budget, and nobody may be in the basement (room 8) meanwhile. See W5.

#### Phase G — into the dungeon, open both doors, call the police

| # | Kid | Room | Sentence | Meaning | Preconditions | Expected effect | Proof | Cl |
|---|---|---|---|---|---|---|---|---|
| G1 | 5 | 29→1→10→11→13→12→38→21 | `13 234`, `13 61`, `13 230`, `13 182`, `13 194`, `13 457`, `13 460` | Back to the radio | doors still open from F2/F3 | Bernard → room 21 | B:234@002C | L |
| G2 | 3 | 6→36→37→7→10→11→13→12→38 | `13 137`, `13 124`, `13 95`, `13 81`, `13 230`, `13 182`, `13 194`, `13 457` | Walk to top hall | — | Dave → room 38 | B:137@005B | L |
| G3 | 3 | 38 | `1 461`, `13 461` | Walk into Edna's room | room(10)==19, Var[125]==0, !running(35) | Edna placed at (34,64), script 39 → 36 → 37. Dave ends in room 4 at x=52..54, y=63, inventory intact | B:461@0027–004F, s036 [0073]–[0089], s037 [002A]–[0035] | L |
| G4 | 3 | 4 dungeon | `11 161 141` | Unlock top padlock with glowing key | owner(141)=3 | st08(161)=1 | B:161@0024–0037 | **E** |
| G5 | 3 | 4 | `11 162 141` | Unlock bottom padlock | owner(141)=3 | st08(162)=1 and, both open, st04(160)=0 | B:162@0027–003A | **E** |
| G6 | 3 | 4 | `1 160` | Open outer door | st04(160)=0 | script 10: st08(160)=1 | B:160@001F | **E** |
| G7 | 3 | 4 | `1 163` + four presses | Open inner door, enter code | st08(160)=1, st08(163)=0 | Script 46 → script 44 (room 43, camera 20). With Var[67]==0: st04(163)=0, st08(163)=1, st08(166)=1 | B:163@002B, s046 | **E** |
| G8 | 5 | 21 | `12 397` | Read wanted poster | optional | Prints the police number (script 53) | B:397@0020, s053 | L |
| G9 | 5 | 21 | `11 399` + four presses | Use radio, enter number | Var[172]==1, Var[162]≠3, !running(136), Var[75]≤2 | Script 41 → script 44. With Var[67]==0: script 42 (cutscene), st08(224)=1, Var[75]++, script 136 starts | B:399@00BA–0105, s041, s042 [0161]–[0173] | **E** |
| G10 | — | — | *wait* | Police arrive | st08(160)=1 and st08(163)=1 throughout | Script 136: delay(18000), delay(600), then script 43. Success: Var[162]==3, st02(45)=1, badge st08(214)=0 and st02(214)=0 | s136, s043 [0022]–[002F], [020C]–[020F] | **E** |

Digits for G7: see section 5.2. Digits for G9: Var[77], Var[78], Var[79], Var[80] (section 5.1).

**Do not send anyone through the inner door (`13 163`) between G9 and the end of script 43.** Its handler does `stopScript(136)` (B:163@0074) and the police never come.

#### Phase H — lab and win

| # | Kid | Room | Sentence | Meaning | Preconditions | Expected effect | Proof | Cl |
|---|---|---|---|---|---|---|---|---|
| H1 | 3 | 4 | `14 214` | Pick up badge | Var[162]==3, !running(43) | owner(214)=3 | B:214@001C | L |
| H2 | 3 | 4 | `13 163` | Walk through inner door | st08(163)=1 | Dr Fred (9) → room 30; Purple Tentacle (13) → room 31 at (44,63) and script 117 (because Var[151]==0); Var[175]=1; scripts 136, 143, 101 stopped. Dave → room 31 | B:163@003C–007A | L, S |
| H3 | 3 | 31 lab entry | `3 214 13` | Give badge to Purple Tentacle | owner(214)=3, tentacle within 4 after the walk | Script 157: scripts 117 and 49 stopped, tentacle leaves, Var[151]=1 | B:214@003E, s157 | L |
| H4 | 3 | 31 | `1 168` | Open door | !running(49) | st08(168)=st08(169)=1 | B:168@001B–0026 | L |
| H5 | 3 | 31 | `13 168` | Walk through | st08(168)=1 | Script 147: Var[116]=3, st08(143)=0, st04(143)=1, Dave → room 30. Room 30 ENTRY: Var[108] 0→1, script 125 (Dr Fred arms the self-destruct, H7) | B:168@003F, s147, room 30 ENTRY | L, S |
| H6 | 3 | 30 lab | `11 415 104` | Use card key in card slot | owner(104)=3 | st04(255)=0, queued `1 255` → script 121: st08(255)=1, st08(267)=1 | B:415@003F–004A, B:255@0021–0027 | L |
| H7 | 3 | 30 | `13 255` | Walk through | st08(255)=1 | Dave → room 51. ENTRY does nothing dangerous because Var[162]≠0 | B:255@0043, room 51 ENTRY | L |
| H8 | 3 | 51 meteor room | `5 176` | Turn off switch | Var[162]==3, st08(176)=0 | st08(176)=1, script 125 stopped, script 126 starts: cutscene, Dr Fred "I did it!", `stopScript(123)`, `startScript(63)` | B:176@001F–002B, s126 [00CD], [0174]–[018B] | **E** |
| H9 | — | — | *assert* | Win | — | running(63); "Congratulations! You won the game!" | s063 [028D] | |

Alternatives for H6: `11 104 415`, `11 255 104`, `8 255 104` (B:255@004E forwards to the slot). For H8: `9 176`, `10 176`, `11 176` share the handler.

If H3 prints "I'd better get closer." (the tentacle moved while Dave walked), issue `3 214 13` again. It still works after he has caught Dave: Give skips the walk when the kid is frozen and the tentacle is then within 2 (s002 [004C]–[0061], s049 [0021]–[002F]). The window closes when script 49 reaches its cutscene at [00E9], i.e. after three messages and delay(180).

### 2.2 Keypad presses

Script 44 puts the game in keypad mode (Var[21]=3) and waits four times for Var[68] to leave 255 (s044 [0066]–[00AD]). Each key is an object in room 43 whose only handler is the default verb 255, which sets Var[68]. In keypad mode the input script executes a click immediately with the current verb (s004 [003A]–[0040]) and the sentence script skips walking (s002 [0134]), so `13 <keyObject>` is what a click produces. Any verb id reaches the 255 handler.

Wait for Var[68]==255 again before the next press (the script needs one frame to consume it). After the fourth press Var[69] returns to 0.

| Value | Digit pad object (camera 20) | Cell x,y | Symbol pad object (camera 60, security door) | Cell x,y |
|---|---|---|---|---|
| 0 | 300 | 19,12 | 520 | 57,3 |
| 1 | 429 | 16,6 | 521 | 60,3 |
| 2 | 430 | 19,6 | 522 | 57,5 |
| 3 | 431 | 22,6 | 523 | 60,5 |
| 4 | 432 | 16,8 | 524 | 57,7 |
| 5 | 433 | 19,8 | 525 | 60,7 |
| 6 | 434 | 22,8 | 526 | 57,9 |
| 7 | 435 | 16,10 | 527 | 60,9 |
| 8 | 436 | 19,10 | 528 | 57,11 |
| 9 | 437 | 22,10 | 529 | 60,11 |
| 10 | 299 (`*`) | 16,12 | 530 | 57,13 |
| 11 | 301 (`#`) | 22,12 | 531 | 60,13 |

Cells are room coordinates in 8-px units; digit keys are 2×2 cells, symbol keys 2×1. Source: room 43 objects, each `startSound(19); Var[68]=n; print(...)`.

### 2.3 Teleport-minimal subset

If kids are teleported instead of walked, only these rows change state that the ending depends on:

| Order | Row | Kid, room | Sentence |
|---|---|---|---|
| 1 | B3 | Bernard, room 3 | `14 73` |
| 2 | E6 | Bernard, room 21 | `6 398 73` |
| 3 | E7 | Bernard, room 21 | `4 399` |
| 4 | F10 | any kid, room 2 | `14 141` (no drain needed; nothing checks the water) |
| 5 | G4, G5 | same kid, room 4 | `11 161 141`, `11 162 141` |
| 6 | G6 | room 4 | `1 160` |
| 7 | G7 | room 4 | `1 163` + four digits |
| 8 | G9 | Bernard, room 21 | `11 399` + four digits |
| 9 | G10 | — | wait for Var[162]==3 and !running(43) |
| 10 | H8 | any kid, room 51 | `5 176` |

Notes for this variant:

- Never put a kid in room 51 before Var[162]==3. The room 51 ENTRY script starts script 128 while Var[162]==0, and without the radiation suit that ends in script 62 (H6).
- If `13 61` is never executed, Edna never leaves limbo, script 148 never runs, and there is no kitchen hazard. If `13 457` is never executed, Ed never makes his package trip.
- If `13 163` is never executed, Purple Tentacle is never placed in room 31, so the badge, card key, rooms 31 and 30 can all be skipped. Script 126 loads room 30 and places Dr Fred itself (s126 [0009]–[000E]).

## 3. Schedules, timers, cutscenes — what controls them and how to detect "safe"

| Id | Affects | Controlled by | Safe when |
|---|---|---|---|
| W1 | D2 (kitchen) | First `13 61` puts Edna in room 7 and starts script 152 = `delay(18000)`, then fridge closes and script 38 removes her (B:61@0065–0078, s152). Door 68 starts script 153 only if script 152 is running; script 153 fires when `VAR_CAMERA_POS_X >= 47` (s153 [000D]) | `!running(152) && room(10) != 7` |
| W2 | E1, E2, anything in room 38 | Script 38: Edna in room 0 for delay(900), then room 38 at the stairs; script 40 walks her into room 19 and she chases any kid in her room meanwhile (s038, s040, s036) | `room(10) ∈ {19, 0} && !running(38) && !running(40)` |
| W3 | E9–E11 (card key) | Script 111, started by the first `13 457`: delay(18000), then when the current room is not 1 or 26 and Ed is in 26: doorbell sound, package 57 appears, delay(480), Var[143]=1, script 87 (s111). Script 87 moves Ed 26 → 38 → 12 → 13 → 11 → 10 with delay(300) in each, then script 95 at the front door, then script 98 keeps him in room 0 for delay(1500) and returns him to room 38 and 26 (s087 [00C3]–[019B], s095, s098 [001E]–[0074]) | Start: `(running(87) or running(95)) && room(11) ∉ {26, 38}`. Leave rooms 26 and 38 before script 98's delay(1500) ends |
| W4 | F1, F6 and any later use of rooms 38, 12, 13, 11, 10 | Same chain. While Ed walks, script 91 looks for a kid in Ed's room and chains script 88 (capture) unless Var[92]==1 (s091 [0029]–[00D5]) | `room(11) == 26 && !running(87) && !running(95) && !running(98)`. After the package trip Var[92]==2 and Ed stays home |
| W5 | F7–F12 (pool) | Script 12, started by script 75 when the valve opens: delay(300), delay(300), startScript(47), delay(7200), delay(180), startScript(62) (s012). Script 47 is a cutscene; it then starts script 48: delay(1200), Purple Tentacle appears in room 8 and chases any kid there (s048 [0000]–[009F]). Closing the valve with power on runs script 13 = stopScript(12) | Close the valve while `running(12)` and before it has consumed about 7980 unfrozen ticks. Check `room(k) != 2` for every kid first. Keep room 8 empty until `room(13) != 8 && !running(48)` |
| W6 | G10 (police) | Script 136 (s136): 18600 unfrozen ticks after the call, then script 43 | Done when `Var[162] == 3 && !running(43)`. If script 43 ended and Var[162]≠3 the doors were not both open; fix and call again (Var[75] must be ≤2) |
| W7 | H3 (Purple Tentacle) | Script 117 waits for `getActorX(VAR_EGO) >= 20` in room 31, then script 49 chases the nearest kid and catches at distance ≤2 (s117, s049) | Success when `Var[151] == 1`. `1 168` needs `!running(49)` |
| W8 | H5–H8 (self-destruct) | Room 30 ENTRY starts script 125 once (Var[108]==0). It waits for VAR_EGO x ≥ 20, then x ≥ 37, then starts script 123: 10800 unfrozen ticks to script 62 (s125, s123). `5 176` stops 125; script 126's cutscene freezes 123 and then stops it | Issue H8 before script 123 finishes; about 3 minutes of unfrozen time |
| W9 | G3 (capture by Edna) | Door 461 handler places Edna and starts script 39 only if `room(10)==19 && Var[125]==0 && !running(35)` (B:461@002B–004D). Script 36 then captures, immediately if Edna's room ≠ VAR_ROOM (s036 [002D]–[0089]) | Captured when `room(3) == 4 && !running(37)` |

Cutscenes that will fire on the full route (each freezes other scripts and moves the camera): script 148 (60 s after the first `13 61`), 47 and 48 (pool), 87 and 95 (Ed's package), 37 (Edna capture), 42 (police phone), 43 (police visit), 157 (badge), 126 → 63 (win). Possible extras: 140 (via script 139, after D7), 155 (45 min after script 148, via script 156). Most have `beginOverride()`, so the cutscene-exit key skips them.

Doorbell alternative for W3 (useful if `13 457` is never executed): a kid in room 1 does `9 394`. If Var[92]==0, script 87 is not running and Ed is in room 26, it sets Var[143]=1 and starts script 87 (B:394@001F–003D). At the door Ed only shouts; afterwards he closes and locks the front door (s095 [007D]–[0122]). It stops working once Var[92]≠0.

## 4. Hazards on or next to this route

| Id | Trigger | Result | Script / var |
|---|---|---|---|
| H1 | Wrong code on the security keypad 500/540 | Alarm, then script 62 (lose) after delay(2700) unless a new attempt succeeds. The 4th attempt without success is an immediate script 62 | s167 [0125]–[0133]; B:500@0028–0035 (Var[192]) |
| H2 | Bernard reads the Warning Sign in room 11 (`12 501`) | Script 166: he "cracks" the system; script 62 unless he is walked away before the message ends | B:501@00AD, s166 [00B6] |
| H3 | Pool empty, or circuit breakers off (`5 157`), for too long | Script 12 → script 62 "nuclear meltdown". Turning the breakers off also zeroes Var[172] (radio off) | s012 [003D]; B:157@0049–007A |
| H4 | Closing the valve while a kid is in room 2 | Var[95]=2, script 61: that kid drowns | s075 [0036]–[0047] |
| H5 | Red button in room 2 (`9 288` / `11 288`) | Script 62 at once | B:288@0021 |
| H6 | Any kid in room 51 while Var[162]==0 without the suit on | Script 128: "YOWL!", script 62 | room 51 ENTRY, s128 [0039]–[0052] |
| H7 | Self-destruct countdown in the lab | Script 62 | s123 [016A] |
| H8 | Caught by Purple Tentacle (script 49) | Kid to dungeon **and** everything re-locked: st04(163), st04(160) set; st08 of 163, 166, 161, 162, 160 cleared. If the inner door was open, script 101 also starts. Redo G4–G7 | s049 [0164]–[0176], [011E]–[014E] |
| H9 | Bernard enters room 12 while Var[99]==0 | Script 51: within 10 of Green Tentacle he screams and walks back down. No capture, but he cannot pass | s051 [001B]–[005F] |
| H10 | `13 163` while script 136 is pending | Police timer killed | B:163@0074 |
| H11 | Caught by Weird Ed (kid in his current room during a trip, or touching hamster/piggy bank while he is home) | Kid to dungeon (scripts 88/89). Dungeon locks untouched | s091 [00CC]–[00D5], s116 [0045]–[00AD], s089 |
| H12 | Caught by Edna (kitchen during W1, room 38 during W2, room 19 any time) | Kid to dungeon (script 37). Dungeon locks untouched | s153, s036, s037 |
| H13 | Three kids dead | Script 61 → script 62 when Var[97]==3. If Dave (3) dies Var[115]=1 and the ending text changes | s061 [0130]–[0187] |
| H14 | `1 182`, `1 193`, `11 500` or `11 540` while the security door is open | Door closes and a new code is demanded | B:500@0019–0028 |
| H15 | Picking the tube back out of the socket (`14 212`) | owner(73)=ego again, st08(212)=1, Var[172]=0: radio dead until refitted and switched on again | B:212@001D–0025 |
| H16 | Closing a dungeon door (`2 160`, `2 163`) or a padlock (`2 161`, `2 162`) before the police arrive | st08 cleared / st04 set; police fail | B:160@002B, B:163@002E, B:161@0040 |

Not hazards, despite appearances: script 155 (cutscene only), script 148, Ed at the front door (shouts only, s095 [007D]–[00F4]).

## 5. Codes

### 5.1 Police phone number — Var[77..80]

Chosen at start by `Var[76] = getRandomNr(4)` (s001 [0457]–[049B]):

| Var[76] | Digits | Poster text (s053) |
|---|---|---|
| 0 | 3,4,1,2 | "3412." |
| 1 | 1,1,3,8 | "1138." |
| 2 | 9,1,1,1 | "9111." |
| 3 | 1,9,7,7 | "1977." |
| 4 | 0,5,2,5 | "0525." |

Legit way to see it: Bernard, room 21, `12 397` (G8). Entry is on the digit pad (section 2.2).

### 5.2 Lab (dungeon inner door) code — Var[59..62]

- Start value: Var[59]=100 (s131 [0000]), Var[60..62]=0. 100 can never be typed, so at this point no entry matches all four digits.
- Real code: set only by script 102, `Var[111] = getRandomNr(3)` → `[7,5,7,2]`, `[5,8,5,8]`, `[3,3,0,1]` or `[8,6,4,0]`, and it sets st08 on object 248, 249, 250 or 251 (the high-score lines shown in room 39).
- Script 102 is called only from script 101 [0089], and only if `st08(225)` (attic wires fixed), power is on, and no kid is in rooms 18, 13, 19, 26 (s101 [0008]–[0044]).
- Script 46 copies Var[59..62] to Var[63..66] and runs the keypad; success is Var[67]==0.

**The 4th-digit quirk.** Script 44 checks the four presses like this (s044 [0071]–[00B2]; bytes checked in `43.LFL`: `88 44 42 04 00 1a 43 00 00`):

```
[0071] if (Var[68] != Var[63]) Var[67] = 1;
[0085] if (Var[68] != Var[64]) Var[67] = 1;
[0099] if (Var[68] != Var[65]) Var[67] = 1;
[00AD] if (Var[68] != Var[66]) Var[67] = 0;     <- 0, not 1
```

So a wrong 4th digit *clears* the failure flag. Any entry whose 4th digit differs from Var[66] is accepted; the only rejected entries are those with the right 4th digit and a wrong earlier one. This applies to every use of script 44: lab door (s046), police number (s041), wall safe (s045), security door (s167).

Recommended entry for G7: if Var[59]≠100 enter Var[59..62] exactly. Otherwise enter any three digits and then a 4th digit ≠ Var[62]. `9` is never a valid 4th digit for the lab code (the candidates end in 2, 8, 1, 0, and the unset value is 0), so `9,9,9,9` is always accepted. I have not seen this run; if your engine rejects it, use Appendix A.

### 5.3 Security door code — Var[63..66] at prompt time

Script 167 draws Var[191] (1..9), Var[190] (1..37), Var[197] (1..7), derives four values 0..11 into Var[65], Var[66], Var[64], Var[63] (in that order) and shows "Access key is: section …". The answer comes from the printed code chart that shipped with the game; it cannot be learned in-game. For a replay, read Var[63..66] after `11 500` once Var[69]==1 and press `520+value` four times. The 4th-digit quirk applies here too (4th symbol ≠ Var[66] is enough), which is the safer choice given H1.

## 6. Unverified or uncertain

- **Nothing was executed.** All effects are read from scripts; none was observed.
- **The 4th-digit quirk** (5.2) is my reading of the bytes and of `o5_isNotEqual`/`jumpRelative` in ScummVM. I recall hearing of an "any code works" behaviour in this version **[memory]**, but treat it as unconfirmed.
- **Keypad presses as sentences.** That `13 <keyObject>` reaches the verb-255 handler relies on `getVerbEntrypoint` matching 0xFF for any verb and on Var[21]==3 skipping the walk. If your sentence injection differs from a UI click, click the cells in section 2.2 instead (screen x = (cell x − camera + 20) × 8; I did not work out the vertical screen offset).
- **Stand positions.** The `putActor(x,y)` values in Appendix B are the objects' walk-to cells with y×4. I did not read walk boxes, so reachability is not checked. In particular I did not decode the box flags set by room 6 ENTRY (`setBoxFlags(5,64)` vs `(5,5)`); "enter room 6 after the pool is empty" (F8) is a precaution.
- **Scripts that read VAR_EGO, VAR_ROOM or the camera.** Script 153 (camera x ≥ 47), 36 (VAR_ROOM), 117 and 125 (VAR_EGO x), 111 (VAR_ROOM), 98 (VAR_ROOM), 149 (pusher's position). With several kids driven at once, which kid is VAR_EGO and which room is current will change how these behave. I described the single-ego behaviour.
- **Whether room ENTRY scripts run when you teleport.** Rows that rely on an ENTRY script: D9 (places Green Tentacle, starts script 51), F8 (box flags), H5 (starts script 125 — not needed for the win), and the room 51 hazard H6.
- **Hamster then card key (E10/E11).** That the card key is unclickable until the hamster is taken follows from the object header (parent = 3rd object, parent state 1) and ScummVM's `findObject`; a directly injected `14 104` probably works without E10.
- **Timing figures** assume 60 ticks per second and ScummVM's rule that cutscenes and keypad mode freeze other scripts. Use the predicates, not the seconds.
- **Capture keeps inventory.** Scripts 37, 49 and 89 move the kid and never touch object owners, so I conclude the glowing key and card key survive G3. Not observed.
- **Ed's package trip reaching room 1.** If a kid stands in room 1 or 26 as the current room, script 111 keeps waiting (s111 [0008]–[0020]).
- **Appendix A** is an outline only; I traced the handlers named there but did not order or cross-check them to the standard of section 2.
- ScummVM carries Maniac Mansion workarounds that touch scripts 87, 143 and 155 (`script_v2.cpp`, `MM_SCRIPT(82)`, `MM_SCRIPT(138)`, `MM_SCRIPT(150)`). They do not change this route, but your modified engine may differ from the original interpreter there.

## Appendix A — legitimate way to make the lab code exist and to see it (outline)

The code is only generated after Dr Fred plays Meteor Mess, and that needs the arcade to have power (attic wires 225).

1. Tools 152: in the Edsel's trunk, room 16. Yellow key 215 is in Green Tentacle's room 20 (`13 235` from room 21, then `14 215`). Garage via the pool-area gate (`1 138`, `13 138` in room 6). The Edsel is behind the garage door: `1 144` needs a strong kid (bit 2944, script 14), and room 16 ENTRY only unblocks boxes 2–4 once st08(149) is clear. `8 151 215` unlocks the trunk (st08(151)=1), `14 152`.
2. Flashlight 84: kitchen, `14 84`. Batteries: `14 142` (radio at the bottom of the drained pool), `1 142` → owner(167)=ego, `11 167 84` → Var[50]=2. `4 84` → Var[156]=1. The fridge's old batteries 133 give Var[50]=1 and die after about a minute (script 150).
3. Attic: `14 200` (paint remover, room 14); room 27 (`13 464` from room 38): `11 200 101` reveals door 102; `1 102`, `13 102` → room 15.
4. Second kid in the basement: `1 156` (fuse box), `5 157` (breakers off). This starts script 12 (H3) and brings Purple Tentacle to room 8 about 30 s later, so that kid must step out and come back.
5. Attic kid: `6 225 152` with the lit flashlight in inventory and power off → st08(225)=1, "There, that should do it.", script 101 starts (room 15 object 225, offsets 0028–005F). With power on the same sentence only gives "YOWL!!!".
6. Basement kid: `4 157` (power on) inside script 12's budget.
7. Wait: script 101 = delay(10800), then every delay(3600) it checks that no kid is in rooms 18, 13, 19, 26 and power is on; then cutscene and script 102 sets Var[59..62].
8. Read it in-game: a quarter (object 221) into Meteor Mess, `11 442 221` in room 18 → script 27 shows room 39 with the high score. The quarter comes from the sealed envelope 222 in the wall safe of room 9 (above Edna's room; `1 218`, `1 219` → script 45 keypad with Var[55..58], `14 222`, `1 222` → script 85 gives owner(221)=ego). Opening the safe starts script 141 → 142 → 143 (a 5-minute power cut later).

## Appendix B — corrected handler listings for objects on the route

Decoded from `mansiond/NN.LFL`. Offsets are object-relative (ENTRY/EXIT: block-relative). `verbs: N@off` is the object's verb table. `if X else goto @L` means the following lines run when X holds. `V[EGO]`=Var[0], `V[OBJ1]`=Var[9], `V[OBJ2]`=Var[10], `V[1]`=VAR_RESULT, `V[4]`=VAR_ROOM. `resource(n,op=0x51)` etc. are load/lock calls and can be ignored. Verb 255 is the default handler; verb 16 is an unused "lock" slot.

### Room 1 (front of mansion)

```
== EXIT
  [0000] stopScript(57)
  [0002] stopSound(38)
  [0004] if state08(58) else goto @002A
  [0009] if (V[83] == 1) else goto @002A
  [000F] if (V[104] == 1) else goto @002A
  [0015] if !state08(50) else goto @002A
  [001A] if state08(51) else goto @002A
  [001F] V[1]=isScriptRunning(105)
  [0022] if (V[1] == 0) else goto @002A
  [0028] startScript(105)
  [002A] V[1]=isScriptRunning(12)
  [002D] if (V[1] == 1) else goto @0035
  [0033] startSound(32)
  [0035] stopObjectCode
== ENTRY
  [0000] lights(11,0,0)
  [0004] stopSound(32)
  [0006] stopObjectCode
== OBJECT 394 'doorbell' rect x=44 y=3 w=1 h=1 (8px cells); walk-to cell (44,9) ~ putActor(44,36)
   verbs: 9@001F, 11@001F, 12@0045
  [001F] startSound(39)
  [0021] if (V[92] == 0) else goto @0044
  [0027] V[1]=isScriptRunning(87)
  [002A] if (V[1] == 0) else goto @0042
  [0030] V[1]=getActorRoom(11)
  [0033] if (V[1] == 26) else goto @003F
  [0039] V[143]=1
  [003D] startScript(87)
  [003F] goto @0044
  [0042] startScript(97)
  [0044] stopObjectCode
  [0045] printEgo("This is the home of Dr. Fred,\3Nurse Edna, Weird Ed, Dead Cousin Ted,\3Green Tentacle and Purple Tentacle.")
  [009F] stopObjectCode
== OBJECT 61 'front door' rect x=42 y=0 w=11 h=10 (8px cells); walk-to cell (48,10) ~ putActor(48,40)
   verbs: 1@0027, 2@0036, 8@003C, 11@003C, 13@005B, 16@0051
  [0027] if !state04(V[OBJ1]) else goto @0033
  [002B] startScript(10)
  [002D] setState08(67)
  [0030] goto @0035
  [0033] startScript(69)
  [0035] stopObjectCode
  [0036] startScript(11)
  [0038] clearState08(67)
  [003B] stopObjectCode
  [003C] if (V[OBJ2] == 55) else goto @004E
  [0042] clearState04(V[OBJ1])
  [0044] doSentence(1,61,0,0)
  [004B] goto @0050
  [004E] startScript(71)
  [0050] stopObjectCode
  [0051] setState04(V[OBJ1])
  [0053] doSentence(2,61,0,0)
  [005A] stopObjectCode
  [005B] if state08(V[OBJ1]) else goto @0080
  [005F] if (V[138] == 0) else goto @007A
  [0065] V[138]=1
  [0069] startScript(148)
  [006B] putActorInRoom(10,7)
  [006E] putActor(10,62,56)
  [0072] animateActor(10,251)
  [0075] setState08(89)
  [0078] startScript(152)
  [007A] loadRoomWithEgo(obj=67,room=10,255,255)
  [0080] stopObjectCode
== OBJECT 55 'key' rect x=51 y=10 w=2 h=1 (8px cells); walk-to cell (51,10) ~ putActor(51,40)
   verbs: 11@001B, 14@0018
  [0018] pickupObject(V[OBJ1])
  [001A] stopObjectCode
  [001B] if (V[OBJ2] == 61) else goto @002E
  [0021] clearState04(61)
  [0024] doSentence(1,61,0,0)
  [002B] goto @003E
  [002E] printEgo("It doesn't work.")
  [003E] stopObjectCode
== OBJECT 54 'door mat' rect x=42 y=10 w=11 h=1 (8px cells); walk-to cell (47,10) ~ putActor(47,40)
   verbs: 9@003B, 10@001F, 14@001F
  [001F] if state08(V[OBJ1]) else goto @0038
  [0023] printEgo("I'll leave it here.")
  [0035] goto @003A
  [0038] setState08(V[OBJ1])
  [003A] stopObjectCode
  [003B] clearState08(V[OBJ1])
  [003D] stopObjectCode
== OBJECT 53 'grating' rect x=31 y=11 w=8 h=4 (8px cells); walk-to cell (35,15) ~ putActor(35,60)
   verbs: 1@0028, 2@006E, 6@008A, 8@008A, 9@0074, 10@0074, 11@008A, 13@009A
  [0028] if state04(V[OBJ1]) else goto @0066
  [002C] V[1]=getBitVar(2944,V[EGO])
  [0031] if (V[1] == 1) else goto @0044
  [0037] printEgo("Easy!")
  [003E] goto @0066
  [0041] goto @0063
  [0044] printEgo("I can't budge it. It's rusted shut.")
  [0063] goto @006D
  [0066] setState08(V[OBJ1])
  [0068] setState08(234)
  [006B] startSound(8)
  [006D] stopObjectCode
  [006E] clearState08(V[OBJ1])
  [0070] clearState08(234)
  [0073] stopObjectCode
  [0074] if !state08(V[OBJ1]) else goto @0082
  [0078] doSentence(1,53,0,0)
  [007F] goto @0089
  [0082] doSentence(2,53,0,0)
  [0089] stopObjectCode
  [008A] if (V[OBJ2] == 152) else goto @0099
  [0090] clearState04(V[OBJ1])
  [0092] doSentence(1,53,0,0)
  [0099] stopObjectCode
  [009A] if state08(V[OBJ1]) else goto @00A4
  [009E] loadRoomWithEgo(obj=234,room=29,255,255)
  [00A4] stopObjectCode
```

### Room 44 (driveway/sign)

```
== EXIT
  [0000] stopScript(57)
  [0002] stopSound(38)
  [0004] stopSound(58)
  [0006] V[1]=isScriptRunning(12)
  [0009] if (V[1] == 1) else goto @0011
  [000F] startSound(32)
  [0011] startScript(168)
  [0013] stopObjectCode
== ENTRY
  [0000] lights(11,0,0)
  [0004] stopSound(32)
  [0006] stopObjectCode
== OBJECT 258 '' rect x=0 y=0 w=2 h=16 (8px cells); walk-to cell (0,15) ~ putActor(0,60)
   verbs: 13@0013
  [0013] loadRoomWithEgo(obj=257,room=1,255,255)
  [0019] stopObjectCode
```

### Room 10 (entry hall)

```
== EXIT
  [0000] stopScript(24)
  [0002] stopObjectCode
== ENTRY
  [0000] startScript(55)
  [0002] startScript(24)
  [0004] resource(28,op=0x61)
  [0007] stopObjectCode
== OBJECT 67 'front door' rect x=2 y=1 w=5 h=15 (8px cells); walk-to cell (6,15) ~ putActor(6,60)
   verbs: 1@0021, 2@0027, 13@002D
  [0021] startScript(10)
  [0023] setState08(61)
  [0026] stopObjectCode
  [0027] startScript(11)
  [0029] clearState08(61)
  [002C] stopObjectCode
  [002D] if state08(V[OBJ1]) else goto @0037
  [0031] loadRoomWithEgo(obj=61,room=1,255,255)
  [0037] stopObjectCode
== OBJECT 68 'door' rect x=20 y=2 w=5 h=11 (8px cells); walk-to cell (20,13) ~ putActor(20,52)
   verbs: 1@001B, 2@0021, 13@0027
  [001B] startScript(10)
  [001D] setState08(81)
  [0020] stopObjectCode
  [0021] startScript(11)
  [0023] clearState08(81)
  [0026] stopObjectCode
  [0027] if state08(V[OBJ1]) else goto @0042
  [002B] V[1]=isScriptRunning(152)
  [002E] if (V[1] == 1) else goto @003C
  [0034] startScript(153)
  [0036] resource(36,op=0x51)
  [0039] resource(36,op=0x53)
  [003C] loadRoomWithEgo(obj=81,room=7,255,255)
  [0042] stopObjectCode
== OBJECT 69 'door' rect x=55 y=2 w=5 h=11 (8px cells); walk-to cell (56,13) ~ putActor(56,52)
   verbs: 1@001B, 2@001B, 13@0032
  [001B] printEgo("There's no handle here!")
  [0031] stopObjectCode
  [0032] if state08(V[OBJ1]) else goto @003E
  [0036] loadRoomWithEgo(obj=154,room=8,255,255)
  [003C] startScript(154)
  [003E] stopObjectCode
== OBJECT 70 'door' rect x=73 y=1 w=4 h=15 (8px cells); walk-to cell (71,15) ~ putActor(71,60)
   verbs: 1@001B, 2@0021, 13@0027
  [001B] startScript(10)
  [001D] setState08(71)
  [0020] stopObjectCode
  [0021] startScript(11)
  [0023] clearState08(71)
  [0026] stopObjectCode
  [0027] if state08(V[OBJ1]) else goto @0031
  [002B] loadRoomWithEgo(obj=71,room=3,255,255)
  [0031] stopObjectCode
== OBJECT 230 'stairs' rect x=38 y=0 w=7 h=2 (8px cells); walk-to cell (41,2) ~ putActor(41,8)
   verbs: 13@0019
  [0019] loadRoomWithEgo(obj=179,room=11,255,255)
  [001F] stopObjectCode
== OBJECT 351 'gargoyle' rect x=41 y=8 w=3 h=2 (8px cells); walk-to cell (42,14) ~ putActor(42,56)
   verbs: 9@001D, 10@001D
  [001D] startScript(149)
  [001F] stopObjectCode
```

### Room 3 (living room)

```
== EXIT
  [0000] stopSound(25)
  [0002] stopSound(20)
  [0004] stopSound(29)
  [0006] stopSound(44)
  [0008] stopMusic
  [0009] stopObjectCode
== ENTRY
  [0000] startScript(55)
  [0002] V[1]=isScriptRunning(21)
  [0005] if (V[1] == 1) else goto @000D
  [000B] startSound(25)
  [000D] if state08(228) else goto @0018
  [0012] if (V[157] == 44) else goto @0018
  [0018] if (V[173] == 1) else goto @0020
  [001E] startSound(20)
  [0020] stopObjectCode
== OBJECT 71 'door' rect x=3 y=2 w=4 h=14 (8px cells); walk-to cell (7,15) ~ putActor(7,60)
   verbs: 1@001B, 2@0021, 13@0027
  [001B] startScript(10)
  [001D] setState08(70)
  [0020] stopObjectCode
  [0021] startScript(11)
  [0023] clearState08(70)
  [0026] stopObjectCode
  [0027] if state08(V[OBJ1]) else goto @0031
  [002B] loadRoomWithEgo(obj=70,room=10,255,255)
  [0031] stopObjectCode
== OBJECT 73 'radio tube' rect x=15 y=8 w=1 h=2 (8px cells); walk-to cell (15,14) ~ putActor(15,56)
   verbs: 11@0049, 14@001F
  [001F] if (V[EGO] == 5) else goto @002A
  [0025] pickupObject(V[OBJ1])
  [0027] goto @0048
  [002A] printEgo("I don't know how this stuff works!")
  [0048] stopObjectCode
  [0049] doSentence(6,V[OBJ2],V[OBJ1],0)
  [004E] stopObjectCode
== OBJECT 72 'old fashion radio' rect x=13 y=7 w=8 h=4 (8px cells); walk-to cell (15,15) ~ putActor(15,60)
   verbs: 1@002E, 2@0039, 4@006D, 5@009D, 6@003C, 11@00BE
  [002E] setState08(V[OBJ1])
  [0030] V[173]=0
  [0034] stopSound(20)
  [0036] stopSound(29)
  [0038] stopObjectCode
  [0039] clearState08(V[OBJ1])
  [003B] stopObjectCode
  [003C] if (V[OBJ2] == 73) else goto @004F
  [0042] clearState08(73)
  [0045] clearState02(73)
  [0048] setOwnerOf(73,0)
  [004C] goto @006C
  [004F] if state08(73) else goto @006C
  [0054] printEgo("That doesn't seem to work.")
  [006C] stopObjectCode
  [006D] clearState08(V[OBJ1])
  [006F] if !state08(73) else goto @0088
  [0074] if !state08(157) else goto @0085
  [0079] if (V[173] == 0) else goto @0085
  [007F] V[173]=1
  [0083] startSound(20)
  [0085] goto @009C
  [0088] printEgo("I can't get it to work.")
  [009C] stopObjectCode
  [009D] clearState08(V[OBJ1])
  [009F] if (V[173] == 0) else goto @00B5
  [00A5] printEgo("It wasn't on.")
  [00B2] goto @00BD
  [00B5] V[173]=0
  [00B9] stopSound(20)
  [00BB] stopSound(29)
  [00BD] stopObjectCode
  [00BE] clearState08(V[OBJ1])
  [00C0] if (V[173] == 0) else goto @00DB
  [00C6] printEgo("It's not turned on.")
  [00D8] goto @00DD
  [00DB] startSound(29)
  [00DD] stopObjectCode
```

### Room 8 (basement)

```
== EXIT
  [0000] stopScript(154)
  [0002] stopObjectCode
== ENTRY
  [0000] startScript(55)
  [0002] startScript(154)
  [0004] stopObjectCode
== OBJECT 157 'circuit breakers' rect x=8 y=6 w=4 h=4 (8px cells); walk-to cell (9,13) ~ putActor(9,52)
   verbs: 2@007F, 4@0029, 5@0049, 12@0083
  [0029] V[1]=isScriptRunning(143)
  [002C] if (V[1] == 1) else goto @0037
  [0032] startSound(12)
  [0034] goto @0048
  [0037] if state08(V[OBJ1]) else goto @0048
  [003B] clearState08(V[OBJ1])
  [003D] startSound(12)
  [003F] startScript(55)
  [0041] if !state08(139) else goto @0048
  [0046] startScript(13)
  [0048] stopObjectCode
  [0049] if !state08(V[OBJ1]) else goto @007E
  [004D] stopScript(143)
  [004F] setState08(V[OBJ1])
  [0051] startSound(12)
  [0053] startScript(55)
  [0055] startScript(12)
  [0057] stopScript(143)
  [0059] V[173]=0
  [005D] clearState08(228)
  [0060] clearState08(190)
  [0063] clearState08(191)
  [0066] clearState08(164)
  [0069] stopScript(21)
  [006B] clearState08(202)
  [006E] clearState08(203)
  [0071] clearState08(204)
  [0074] clearState08(205)
  [0077] clearState08(207)
  [007A] V[172]=0
  [007E] stopObjectCode
  [007F] clearState08(156)
  [0082] stopObjectCode
  [0083] printEgo("MAIN POWER")
  [008E] stopObjectCode
== OBJECT 154 'stairs' rect x=69 y=0 w=7 h=2 (8px cells); walk-to cell (71,3) ~ putActor(71,12)
   verbs: 13@0019
  [0019] loadRoomWithEgo(obj=69,room=10,255,255)
  [001F] stopObjectCode
== OBJECT 335 'light switch' rect x=67 y=7 w=3 h=3 (8px cells); walk-to cell (68,13) ~ putActor(68,52)
   verbs: 4@0021, 5@002B
  [0021] startSound(12)
  [0023] setBitVar(2816,V[4],0)
  [0028] startScript(55)
  [002A] stopObjectCode
  [002B] startSound(12)
  [002D] setBitVar(2816,V[4],1)
  [0032] startScript(55)
  [0034] stopObjectCode
== OBJECT 155 'door' rect x=2 y=2 w=4 h=13 (8px cells); walk-to cell (7,14) ~ putActor(7,56)
   verbs: 1@0021, 2@0028, 8@002B, 11@002B, 13@003C, 16@0028
  [0021] if !state08(V[OBJ1]) else goto @0027
  [0025] startScript(69)
  [0027] stopObjectCode
  [0028] startScript(56)
  [002A] stopObjectCode
  [002B] if (V[OBJ2] == 76) else goto @0039
  [0031] startScript(10)
  [0033] setState08(159)
  [0036] goto @003B
  [0039] startScript(71)
  [003B] stopObjectCode
  [003C] if state08(V[OBJ1]) else goto @004D
  [0040] doSentence(2,155,0,1)
  [0047] loadRoomWithEgo(obj=159,room=4,255,255)
  [004D] stopObjectCode
== OBJECT 158 'silver key' rect x=12 y=6 w=1 h=3 (8px cells); walk-to cell (11,13) ~ putActor(11,52)
   verbs: 11@0022, 14@001F
  [001F] pickupObject(V[OBJ1])
  [0021] stopObjectCode
  [0022] doSentence(11,V[OBJ2],V[OBJ1],0)
  [0027] stopObjectCode
```

### Room 11 (2nd-floor hall)

```
== ENTRY
  [0000] startScript(55)
  [0002] stopObjectCode
== OBJECT 501 'Warning Sign' rect x=38 y=3 w=1 h=1 (8px cells); walk-to cell (37,12) ~ putActor(37,48)
   verbs: 12@001F
  [001F] printEgo("WARNING!\3Use of unauthorized access codes may\1cause mondo-damage. Use with caution!\3Call 1-800-555-NUKM for other fine\1security products from Nuke'm Alarms.")
  [00AC] waitForMessage
  [00AD] startScript(166)
  [00AF] stopObjectCode
== OBJECT 182 'steel security door' rect x=34 y=1 w=9 h=11 (8px cells); walk-to cell (36,12) ~ putActor(36,48)
   verbs: 1@002A, 2@0032, 13@0038
  [002A] doSentence(11,500,0,0)
  [0031] stopObjectCode
  [0032] startScript(11)
  [0034] clearState08(193)
  [0037] stopObjectCode
  [0038] if state08(V[OBJ1]) else goto @004F
  [003C] breakHere
  [003D] breakHere
  [003E] V[1]=getDist(V[EGO],11)
  [0043] if (V[1] > 2) else goto @004F
  [0049] loadRoomWithEgo(obj=193,room=13,255,255)
  [004F] stopObjectCode
== OBJECT 180 'door' rect x=3 y=1 w=4 h=14 (8px cells); walk-to cell (8,14) ~ putActor(8,56)
   verbs: 1@001B, 2@0021, 13@0027
  [001B] startScript(10)
  [001D] setState08(197)
  [0020] stopObjectCode
  [0021] startScript(11)
  [0023] clearState08(197)
  [0026] stopObjectCode
  [0027] if state08(V[OBJ1]) else goto @0031
  [002B] loadRoomWithEgo(obj=197,room=14,255,255)
  [0031] stopObjectCode
== OBJECT 500 'keypad' rect x=43 y=5 w=1 h=2 (8px cells); walk-to cell (43,5) ~ putActor(43,20)
   verbs: 11@0019
  [0019] if state08(182) else goto @0028
  [001E] clearState08(182)
  [0021] clearState08(193)
  [0024] startSound(9)
  [0026] breakHere
  [0027] breakHere
  [0028] V[192]++
  [002A] if (V[192] < 4) else goto @0035
  [0030] startScript(167)
  [0032] goto @0037
  [0035] startScript(62)
  [0037] stopObjectCode
== OBJECT 179 'stairs' rect x=37 y=15 w=7 h=1 (8px cells); walk-to cell (39,16) ~ putActor(39,64)
   verbs: 13@0019
  [0019] loadRoomWithEgo(obj=230,room=10,255,255)
  [001F] stopObjectCode
```

### Room 14 (art room)

```
== ENTRY
  [0000] startScript(55)
  [0002] stopObjectCode
== OBJECT 197 'door' rect x=6 y=0 w=7 h=11 (8px cells); walk-to cell (9,11) ~ putActor(9,44)
   verbs: 1@001B, 2@0021, 13@0027
  [001B] startScript(10)
  [001D] setState08(180)
  [0020] stopObjectCode
  [0021] startScript(11)
  [0023] clearState08(180)
  [0026] stopObjectCode
  [0027] if state08(V[OBJ1]) else goto @0031
  [002B] loadRoomWithEgo(obj=180,room=11,255,255)
  [0031] stopObjectCode
== OBJECT 198 'bowl of wax fruit' rect x=2 y=11 w=5 h=3 (8px cells); walk-to cell (3,15) ~ putActor(3,60)
   verbs: 3@0029, 14@0026
  [0026] pickupObject(V[OBJ1])
  [0028] stopObjectCode
  [0029] V[123]=198
  [002D] startScript(103)
  [002F] stopObjectCode
```

### Room 7 (kitchen)

```
== EXIT
  [0000] stopSound(17)
  [0002] resource(36,op=0x52)
  [0005] stopObjectCode
== ENTRY
  [0000] startScript(55)
  [0002] if !state08(88) else goto @0009
  [0007] startSound(17)
  [0009] startScript(81)
  [000B] stopObjectCode
== OBJECT 81 'door' rect x=3 y=1 w=4 h=15 (8px cells); walk-to cell (7,15) ~ putActor(7,60)
   verbs: 1@001B, 2@0021, 13@0027
  [001B] startScript(10)
  [001D] setState08(68)
  [0020] stopObjectCode
  [0021] startScript(11)
  [0023] clearState08(68)
  [0026] stopObjectCode
  [0027] if state08(V[OBJ1]) else goto @0031
  [002B] loadRoomWithEgo(obj=68,room=10,255,255)
  [0031] stopObjectCode
== OBJECT 82 'door' rect x=73 y=1 w=4 h=15 (8px cells); walk-to cell (70,15) ~ putActor(70,60)
   verbs: 1@001B, 2@0021, 13@0027
  [001B] startScript(10)
  [001D] setState08(95)
  [0020] stopObjectCode
  [0021] startScript(11)
  [0023] clearState08(95)
  [0026] stopObjectCode
  [0027] if state08(V[OBJ1]) else goto @0031
  [002B] loadRoomWithEgo(obj=95,room=37,255,255)
  [0031] stopObjectCode
```

### Room 37 (dining room)

```
== ENTRY
  [0000] startScript(55)
  [0002] stopObjectCode
== OBJECT 95 'door' rect x=2 y=1 w=4 h=13 (8px cells); walk-to cell (5,14) ~ putActor(5,56)
   verbs: 1@001B, 2@0021, 13@0027
  [001B] startScript(10)
  [001D] setState08(82)
  [0020] stopObjectCode
  [0021] startScript(11)
  [0023] clearState08(82)
  [0026] stopObjectCode
  [0027] if state08(V[OBJ1]) else goto @0031
  [002B] loadRoomWithEgo(obj=82,room=7,255,255)
  [0031] stopObjectCode
== OBJECT 98 'door' rect x=116 y=1 w=4 h=13 (8px cells); walk-to cell (114,14) ~ putActor(114,56)
   verbs: 1@001B, 2@0021, 13@0027
  [001B] startScript(10)
  [001D] setState08(124)
  [0020] stopObjectCode
  [0021] startScript(11)
  [0023] clearState08(124)
  [0026] stopObjectCode
  [0027] if state08(V[OBJ1]) else goto @0031
  [002B] loadRoomWithEgo(obj=124,room=36,255,255)
  [0031] stopObjectCode
```

### Room 36 (pantry)

```
== ENTRY
  [0000] startScript(55)
  [0002] resource(10,op=0x61)
  [0005] stopObjectCode
== OBJECT 124 'door' rect x=1 y=1 w=4 h=14 (8px cells); walk-to cell (4,15) ~ putActor(4,60)
   verbs: 1@001B, 2@0021, 13@0027
  [001B] startScript(10)
  [001D] setState08(98)
  [0020] stopObjectCode
  [0021] startScript(11)
  [0023] clearState08(98)
  [0026] stopObjectCode
  [0027] if state08(V[OBJ1]) else goto @003D
  [002B] if (V[129] == 0) else goto @0037
  [0031] V[129]=1
  [0035] startScript(139)
  [0037] loadRoomWithEgo(obj=98,room=37,255,255)
  [003D] stopObjectCode
== OBJECT 125 'door' rect x=11 y=1 w=8 h=12 (8px cells); walk-to cell (13,13) ~ putActor(13,52)
   verbs: 1@0021, 2@0030, 8@0036, 11@0036, 13@005B, 16@004E
  [0021] if !state04(V[OBJ1]) else goto @002D
  [0025] startScript(10)
  [0027] setState08(137)
  [002A] goto @002F
  [002D] startScript(69)
  [002F] stopObjectCode
  [0030] startScript(11)
  [0032] clearState08(137)
  [0035] stopObjectCode
  [0036] if (V[OBJ2] == 158) else goto @004B
  [003C] clearState04(V[OBJ1])
  [003E] clearState04(137)
  [0041] doSentence(1,125,0,0)
  [0048] goto @004D
  [004B] startScript(71)
  [004D] stopObjectCode
  [004E] setState04(V[OBJ1])
  [0050] setState04(137)
  [0053] doSentence(2,125,0,0)
  [005A] stopObjectCode
  [005B] if state08(V[OBJ1]) else goto @0065
  [005F] loadRoomWithEgo(obj=137,room=6,255,255)
  [0065] stopObjectCode
== OBJECT 130 'fruit drinks' rect x=21 y=8 w=4 h=3 (8px cells); walk-to cell (23,13) ~ putActor(23,52)
   verbs: 3@0024, 14@0021
  [0021] pickupObject(V[OBJ1])
  [0023] stopObjectCode
  [0024] startScript(104)
  [0026] stopObjectCode
```

### Room 6 (pool area)

```
== EXIT
  [0000] V[1]=isScriptRunning(12)
  [0003] if (V[1] == 1) else goto @000B
  [0009] startSound(32)
  [000B] stopObjectCode
== ENTRY
  [0000] lights(11,0,0)
  [0004] stopSound(32)
  [0006] if !state08(139) else goto @0011
  [000B] setBoxFlags(5,64)
  [000E] goto @0014
  [0011] setBoxFlags(5,5)
  [0014] stopObjectCode
== OBJECT 137 'door' rect x=4 y=4 w=3 h=12 (8px cells); walk-to cell (7,16) ~ putActor(7,64)
   verbs: 1@0021, 2@0030, 8@0036, 11@0036, 13@005B, 16@004E
  [0021] if !state04(V[OBJ1]) else goto @002D
  [0025] startScript(10)
  [0027] setState08(125)
  [002A] goto @002F
  [002D] startScript(69)
  [002F] stopObjectCode
  [0030] startScript(11)
  [0032] clearState08(125)
  [0035] stopObjectCode
  [0036] if (V[OBJ2] == 158) else goto @004B
  [003C] clearState04(V[OBJ1])
  [003E] clearState04(125)
  [0041] doSentence(1,137,0,0)
  [0048] goto @004D
  [004B] startScript(71)
  [004D] stopObjectCode
  [004E] setState04(V[OBJ1])
  [0050] setState04(125)
  [0053] doSentence(2,137,0,0)
  [005A] stopObjectCode
  [005B] if state08(V[OBJ1]) else goto @0065
  [005F] loadRoomWithEgo(obj=125,room=36,255,255)
  [0065] stopObjectCode
== OBJECT 172 'ladder' rect x=36 y=9 w=3 h=6 (8px cells); walk-to cell (37,13) ~ putActor(37,52)
   verbs: 13@0019
  [0019] loadRoomWithEgo(obj=171,room=2,255,255)
  [001F] stopObjectCode
== OBJECT 139 'swimming pool' rect x=21 y=9 w=38 h=5 (8px cells); walk-to cell (37,9) ~ putActor(37,36)
   verbs: 11@005E, 13@0022
  [0022] if !state08(V[OBJ1]) else goto @003E
  [0026] printEgo("I don't want to get wet!")
  [003B] goto @005D
  [003E] printEgo("I'd better use the ladder.")
  [0056] doSentence(13,172,0,0)
  [005D] stopObjectCode
  [005E] if !state08(V[OBJ1]) else goto @007A
  [0062] if (V[OBJ2] == 123) else goto @006E
  [0068] V[168]=2
  [006C] startScript(80)
  [006E] if (V[OBJ2] == 132) else goto @007A
  [0074] V[166]=2
  [0078] startScript(79)
  [007A] stopObjectCode
```

### Room 2 (pool bottom)

```
== EXIT
  [0000] V[1]=isScriptRunning(12)
  [0003] if (V[1] == 1) else goto @000B
  [0009] startSound(32)
  [000B] stopObjectCode
== ENTRY
  [0000] lights(11,0,0)
  [0004] stopSound(32)
  [0006] resource(27,op=0x61)
  [0009] stopObjectCode
== OBJECT 141 'glowing key' rect x=4 y=15 w=2 h=1 (8px cells); walk-to cell (4,15) ~ putActor(4,60)
   verbs: 11@0023, 14@0020
  [0020] pickupObject(V[OBJ1])
  [0022] stopObjectCode
  [0023] doSentence(11,V[OBJ2],V[OBJ1],0)
  [0028] stopObjectCode
== OBJECT 171 'ladder' rect x=18 y=0 w=3 h=13 (8px cells); walk-to cell (19,2) ~ putActor(19,8)
   verbs: 13@0019
  [0019] loadRoomWithEgo(obj=172,room=6,255,255)
  [001F] stopObjectCode
== OBJECT 288 'red button' rect x=22 y=8 w=3 h=3 (8px cells); walk-to cell (23,13) ~ putActor(23,52)
   verbs: 9@0021, 11@0021, 12@0026
  [0021] startSound(27)
  [0023] startScript(62)
  [0025] stopObjectCode
  [0026] printEgo("DO NOT PRESS UNDER ANY CIRCUMSTANCES!")
  [0048] stopObjectCode
```

### Room 29 (under the house)

```
== EXIT
  [0000] stopSound(17)
  [0002] stopObjectCode
== ENTRY
  [0000] startScript(55)
  [0002] stopObjectCode
== OBJECT 66 'water valve' rect x=98 y=7 w=3 h=3 (8px cells); walk-to cell (97,13) ~ putActor(97,52)
   verbs: 1@0024, 2@002D, 4@0024, 5@002D
  [0024] if !state08(V[OBJ1]) else goto @002C
  [0028] setState08(V[OBJ1])
  [002A] startScript(75)
  [002C] stopObjectCode
  [002D] if state08(V[OBJ1]) else goto @0035
  [0031] clearState08(V[OBJ1])
  [0033] startScript(75)
  [0035] stopObjectCode
== OBJECT 234 'grate' rect x=0 y=8 w=9 h=4 (8px cells); walk-to cell (3,13) ~ putActor(3,52)
   verbs: 1@0020, 2@0026, 9@0026, 10@0020, 13@002C
  [0020] setState08(V[OBJ1])
  [0022] setState08(53)
  [0025] stopObjectCode
  [0026] clearState08(V[OBJ1])
  [0028] clearState08(53)
  [002B] stopObjectCode
  [002C] if state08(V[OBJ1]) else goto @0036
  [0030] loadRoomWithEgo(obj=53,room=1,255,255)
  [0036] stopObjectCode
```

### Room 13 (3rd-floor landing)

```
== ENTRY
  [0000] startScript(55)
  [0002] stopObjectCode
== OBJECT 193 'steel security door' rect x=14 y=2 w=9 h=11 (8px cells); walk-to cell (15,13) ~ putActor(15,52)
   verbs: 1@002A, 2@0059, 13@005F
  [002A] printEgo("I think I'll need that silly chart again")
  [004D] animateActor(V[EGO],246)
  [0050] waitForMessage
  [0051] doSentence(11,540,0,0)
  [0058] stopObjectCode
  [0059] startScript(11)
  [005B] clearState08(182)
  [005E] stopObjectCode
  [005F] if state08(V[OBJ1]) else goto @0069
  [0063] loadRoomWithEgo(obj=182,room=11,255,255)
  [0069] stopObjectCode
== OBJECT 194 'stairs' rect x=67 y=0 w=8 h=3 (8px cells); walk-to cell (70,3) ~ putActor(70,12)
   verbs: 13@0019
  [0019] if (V[105] == 1) else goto @0054
  [001F] printEgo("I'm not going up there\1that monster's got my friend!")
  [004D] walkActorTo(V[EGO],78,69)
  [0051] goto @005A
  [0054] loadRoomWithEgo(obj=456,room=12,255,255)
  [005A] stopObjectCode
== OBJECT 540 'keypad' rect x=23 y=5 w=2 h=4 (8px cells); walk-to cell (21,13) ~ putActor(21,52)
   verbs: 11@0019
  [0019] if state08(193) else goto @0028
  [001E] clearState08(193)
  [0021] clearState08(182)
  [0024] startSound(9)
  [0026] breakHere
  [0027] breakHere
  [0028] V[192]++
  [002A] if (V[192] < 4) else goto @0035
  [0030] startScript(167)
  [0032] goto @0037
  [0035] startScript(62)
  [0037] stopObjectCode
```

### Room 12 (stairwell (Green Tentacle))

```
== EXIT
  [0000] stopScript(51)
  [0002] stopScript(161)
  [0004] if (V[99] == 1) else goto @0015
  [000A] putActorInRoom(14,20)
  [000D] putActor(14,68,58)
  [0011] V[105]=0
  [0015] stopObjectCode
== ENTRY
  [0000] startScript(55)
  [0002] if (V[99] == 0) else goto @0020
  [0008] if (V[105] == 0) else goto @0015
  [000E] putActorInRoom(14,12)
  [0011] putActor(14,17,52)
  [0015] V[1]=getActorRoom(11)
  [0018] if (V[1] != 12) else goto @0020
  [001E] startScript(51)
  [0020] stopObjectCode
== OBJECT 456 'stairs' rect x=55 y=11 w=10 h=4 (8px cells); walk-to cell (55,14) ~ putActor(55,56)
   verbs: 13@0019
  [0019] V[105]=0
  [001D] cursorCommand(63233)
  [0020] loadRoomWithEgo(obj=194,room=13,255,255)
  [0026] stopObjectCode
== OBJECT 457 'stairs' rect x=7 y=0 w=8 h=2 (8px cells); walk-to cell (9,2) ~ putActor(9,8)
   verbs: 13@0019
  [0019] if (V[103] == 0) else goto @0025
  [001F] V[103]=1
  [0023] startScript(111)
  [0025] loadRoomWithEgo(obj=229,room=38,255,255)
  [002B] stopObjectCode
```

### Room 38 (top-floor hall)

```
== ENTRY
  [0000] startScript(55)
  [0002] stopObjectCode
== OBJECT 229 'stairs' rect x=3 y=4 w=5 h=11 (8px cells); walk-to cell (7,15) ~ putActor(7,60)
   verbs: 13@0019
  [0019] loadRoomWithEgo(obj=457,room=12,255,255)
  [001F] stopObjectCode
== OBJECT 460 'door' rect x=15 y=3 w=5 h=10 (8px cells); walk-to cell (14,13) ~ putActor(14,52)
   verbs: 1@001B, 2@0021, 13@0027
  [001B] startScript(10)
  [001D] setState08(465)
  [0020] stopObjectCode
  [0021] startScript(11)
  [0023] clearState08(465)
  [0026] stopObjectCode
  [0027] if state08(V[OBJ1]) else goto @0031
  [002B] loadRoomWithEgo(obj=465,room=21,255,255)
  [0031] stopObjectCode
== OBJECT 461 'door' rect x=30 y=3 w=5 h=10 (8px cells); walk-to cell (30,13) ~ putActor(30,52)
   verbs: 1@001B, 2@0021, 13@0027
  [001B] startScript(10)
  [001D] setState08(103)
  [0020] stopObjectCode
  [0021] startScript(11)
  [0023] clearState08(103)
  [0026] stopObjectCode
  [0027] if state08(V[OBJ1]) else goto @0055
  [002B] V[1]=getActorRoom(10)
  [002E] if (V[1] == 19) else goto @004F
  [0034] if (V[125] == 0) else goto @004F
  [003A] V[1]=isScriptRunning(35)
  [003D] if (V[1] == 0) else goto @004D
  [0043] putActorInRoom(10,19)
  [0046] putActor(10,34,64)
  [004A] animateActor(10,250)
  [004D] startScript(39)
  [004F] loadRoomWithEgo(obj=103,room=19,255,255)
  [0055] stopObjectCode
== OBJECT 462 'door' rect x=45 y=3 w=5 h=10 (8px cells); walk-to cell (44,13) ~ putActor(44,52)
   verbs: 1@001B, 2@0021, 13@0027
  [001B] startScript(10)
  [001D] setState08(39)
  [0020] stopObjectCode
  [0021] startScript(11)
  [0023] clearState08(39)
  [0026] stopObjectCode
  [0027] if state08(V[OBJ1]) else goto @003C
  [002B] V[1]=getActorRoom(11)
  [002E] if (V[1] == 26) else goto @0036
  [0034] startScript(91)
  [0036] loadRoomWithEgo(obj=39,room=26,255,255)
  [003C] stopObjectCode
== OBJECT 463 'door' rect x=60 y=3 w=5 h=10 (8px cells); walk-to cell (59,13) ~ putActor(59,52)
   verbs: 1@001B, 2@0021, 13@0027
  [001B] startScript(10)
  [001D] setState08(109)
  [0020] stopObjectCode
  [0021] startScript(11)
  [0023] clearState08(109)
  [0026] stopObjectCode
  [0027] if state08(V[OBJ1]) else goto @0031
  [002B] loadRoomWithEgo(obj=109,room=25,255,255)
  [0031] stopObjectCode
```

### Room 25 (Ted's room)

```
== ENTRY
  [0000] startScript(55)
  [0002] resource(30,op=0x61)
  [0005] resource(31,op=0x61)
  [0008] stopObjectCode
== OBJECT 109 'door' rect x=2 y=1 w=4 h=14 (8px cells); walk-to cell (5,14) ~ putActor(5,56)
   verbs: 1@001B, 2@0021, 13@0027
  [001B] startScript(10)
  [001D] setState08(463)
  [0020] stopObjectCode
  [0021] startScript(11)
  [0023] clearState08(463)
  [0026] stopObjectCode
  [0027] if state08(V[OBJ1]) else goto @0031
  [002B] loadRoomWithEgo(obj=463,room=38,255,255)
  [0031] stopObjectCode
== OBJECT 111 'Hunk-O-Matic Machine (TM)' rect x=27 y=4 w=6 h=10 (8px cells); walk-to cell (29,14) ~ putActor(29,56)
   verbs: 11@002C
  [002C] startScript(29)
  [002E] stopObjectCode
```

### Room 21 (radio room)

```
== EXIT
  [0000] stopSound(20)
  [0002] stopSound(29)
  [0004] stopObjectCode
== ENTRY
  [0000] startScript(55)
  [0002] if (V[172] == 1) else goto @000A
  [0008] startSound(20)
  [000A] stopObjectCode
== OBJECT 212 'radio tube' rect x=28 y=8 w=2 h=2 (8px cells); walk-to cell (27,14) ~ putActor(27,56)
   verbs: 14@001D
  [001D] setOwnerOf(73,V[EGO])
  [0021] setState08(V[OBJ1])
  [0023] setState02(V[OBJ1])
  [0025] V[172]=0
  [0029] stopSound(20)
  [002B] stopSound(29)
  [002D] stopObjectCode
== OBJECT 397 'wanted poster' rect x=20 y=3 w=5 h=6 (8px cells); walk-to cell (21,13) ~ putActor(21,52)
   verbs: 12@0020
  [0020] startScript(53)
  [0022] stopObjectCode
== OBJECT 398 'tube socket' rect x=27 y=10 w=3 h=1 (8px cells); walk-to cell (27,14) ~ putActor(27,56)
   verbs: 6@0020, 11@0020
  [0020] if (V[EGO] == 5) else goto @0059
  [0026] if (V[OBJ2] == 73) else goto @0039
  [002C] setOwnerOf(73,14)
  [0030] clearState08(212)
  [0033] clearState02(212)
  [0036] goto @0056
  [0039] if state08(212) else goto @0056
  [003E] printEgo("That doesn't seem to work.")
  [0056] goto @0069
  [0059] printEgo("I don't know how!")
  [0069] stopObjectCode
== OBJECT 399 'radio' rect x=30 y=6 w=7 h=5 (8px cells); walk-to cell (35,14) ~ putActor(35,56)
   verbs: 4@002C, 5@009B, 6@001E, 11@00BA
  [001E] if (V[OBJ2] == 73) else goto @002B
  [0024] doSentence(6,398,0,0)
  [002B] stopObjectCode
  [002C] if !state08(212) else goto @0045
  [0031] if !state08(157) else goto @0042
  [0036] if (V[172] == 0) else goto @0042
  [003C] V[172]=1
  [0040] startSound(20)
  [0042] goto @009A
  [0045] if (V[EGO] == 5) else goto @006F
  [004B] printEgo("It's missing a type W-88 vacuum tube.")
  [006C] goto @009A
  [006F] printEgo("I can't get it to work.\1It might be missing a part.")
  [009A] stopObjectCode
  [009B] if (V[172] == 0) else goto @00B1
  [00A1] printEgo("It wasn't on.")
  [00AE] goto @00B9
  [00B1] V[172]=0
  [00B5] stopSound(20)
  [00B7] stopSound(29)
  [00B9] stopObjectCode
  [00BA] if (V[172] == 0) else goto @00D5
  [00C0] printEgo("It's not turned on.")
  [00D2] goto @0123
  [00D5] if (V[162] == 3) else goto @00FC
  [00DB] printEgo("The meteor was already picked up.")
  [00F9] goto @0123
  [00FC] V[1]=isScriptRunning(136)
  [00FF] if (V[1] == 0) else goto @010A
  [0105] startScript(41)
  [0107] goto @0123
  [010A] printEgo("The police are on their way.")
  [0123] stopObjectCode
== OBJECT 465 'door' rect x=40 y=2 w=4 h=13 (8px cells); walk-to cell (38,14) ~ putActor(38,56)
   verbs: 1@001B, 2@0021, 13@0027
  [001B] startScript(10)
  [001D] setState08(460)
  [0020] stopObjectCode
  [0021] startScript(11)
  [0023] clearState08(460)
  [0026] stopObjectCode
  [0027] if state08(V[OBJ1]) else goto @0031
  [002B] loadRoomWithEgo(obj=460,room=38,255,255)
  [0031] stopObjectCode
```

### Room 26 (Weird Ed's room)

```
== EXIT
  [0000] V[1]=isScriptRunning(96)
  [0003] if (V[1] == 1) else goto @000E
  [0009] setBitVar(2936,V[113],1)
  [000E] stopScript(96)
  [0010] stopScript(116)
  [0012] V[1]=getActorRoom(11)
  [0015] if (V[1] == 26) else goto @001D
  [001B] stopScript(91)
  [001D] stopObjectCode
== ENTRY
  [0000] startScript(55)
  [0002] stopObjectCode
== OBJECT 39 'door' rect x=26 y=1 w=7 h=11 (8px cells); walk-to cell (26,13) ~ putActor(26,52)
   verbs: 1@001B, 2@0021, 13@0027
  [001B] startScript(10)
  [001D] setState08(462)
  [0020] stopObjectCode
  [0021] startScript(11)
  [0023] clearState08(462)
  [0026] stopObjectCode
  [0027] if state08(V[OBJ1]) else goto @0034
  [002B] loadRoomWithEgo(obj=462,room=38,255,255)
  [0031] cursorCommand(63233)
  [0034] stopObjectCode
== OBJECT 104 'card key' rect x=21 y=7 w=3 h=2 (8px cells); walk-to cell (23,13) ~ putActor(23,52)
   verbs: 11@0030, 12@0022, 14@001F
  [001F] pickupObject(V[OBJ1])
  [0021] stopObjectCode
  [0022] printEgo("This side up.")
  [002F] stopObjectCode
  [0030] doSentence(11,V[OBJ2],V[OBJ1],0)
  [0035] stopObjectCode
== OBJECT 34 'hamster' rect x=20 y=6 w=5 h=4 (8px cells); walk-to cell (21,13) ~ putActor(21,52)
   verbs: 3@002B, 11@0025, 14@001E
  [001E] V[106]=0
  [0022] startScript(116)
  [0024] stopObjectCode
  [0025] doSentence(11,V[OBJ2],V[OBJ1],0)
  [002A] stopObjectCode
  [002B] startScript(94)
  [002D] stopObjectCode
```

### Room 4 (dungeon)

```
== ENTRY
  [0000] lights(11,0,0)
  [0004] stopObjectCode
== OBJECT 159 'door' rect x=59 y=1 w=9 h=12 (8px cells); walk-to cell (61,13) ~ putActor(61,52)
   verbs: 1@0021, 2@0028, 8@002B, 11@002B, 13@003C, 16@0028
  [0021] if !state08(V[OBJ1]) else goto @0027
  [0025] startScript(69)
  [0027] stopObjectCode
  [0028] startScript(56)
  [002A] stopObjectCode
  [002B] if (V[OBJ2] == 76) else goto @0039
  [0031] startScript(10)
  [0033] setState08(155)
  [0036] goto @003B
  [0039] startScript(71)
  [003B] stopObjectCode
  [003C] if state08(V[OBJ1]) else goto @005C
  [0040] if (V[EGO] == V[214]) else goto @0050
  [0045] stopScript(137)
  [0047] startScript(56)
  [0049] V[214]=0
  [004D] goto @005C
  [0050] clearState08(159)
  [0053] clearState08(155)
  [0056] loadRoomWithEgo(obj=155,room=8,255,255)
  [005C] stopObjectCode
== OBJECT 163 'inner door' rect x=10 y=0 w=14 h=14 (8px cells); walk-to cell (16,13) ~ putActor(16,52)
   verbs: 1@002B, 2@002E, 8@002B, 9@002B, 10@002B, 11@002B, 13@003C, 16@002E
  [002B] startScript(46)
  [002D] stopObjectCode
  [002E] if state08(V[OBJ1]) else goto @003B
  [0032] clearState08(V[OBJ1])
  [0034] setState04(V[OBJ1])
  [0036] clearState08(166)
  [0039] startSound(42)
  [003B] stopObjectCode
  [003C] if state08(V[OBJ1]) else goto @0080
  [0040] putActorInRoom(14,0)
  [0043] putActor(14,0,0)
  [0047] putActorInRoom(9,30)
  [004A] putActor(9,20,20)
  [004E] animateActor(9,250)
  [0051] if (V[151] == 0) else goto @006C
  [0057] putActorInRoom(13,31)
  [005A] putActor(13,44,63)
  [005E] startScript(117)
  [0060] resource(49,op=0x51)
  [0063] resource(49,op=0x53)
  [0066] resource(63,op=0x61)
  [0069] resource(63,op=0x63)
  [006C] V[175]=1
  [0070] startScript(164)
  [0072] startScript(13)
  [0074] stopScript(136)
  [0076] stopScript(143)
  [0078] stopScript(101)
  [007A] loadRoomWithEgo(obj=166,room=31,255,255)
  [0080] stopObjectCode
== OBJECT 161 'top padlock' rect x=19 y=6 w=4 h=3 (8px cells); walk-to cell (20,13) ~ putActor(20,52)
   verbs: 2@0040, 8@0024, 11@0024, 16@0040
  [0024] if (V[OBJ2] == 141) else goto @003D
  [002A] if !state08(V[OBJ1]) else goto @0032
  [002E] setState08(V[OBJ1])
  [0030] startSound(12)
  [0032] if state08(162) else goto @003A
  [0037] clearState04(160)
  [003A] goto @003F
  [003D] startScript(71)
  [003F] stopObjectCode
  [0040] if state08(V[OBJ1]) else goto @0048
  [0044] clearState08(V[OBJ1])
  [0046] startSound(12)
  [0048] setState04(160)
  [004B] stopObjectCode
== OBJECT 162 'bottom padlock' rect x=19 y=10 w=4 h=3 (8px cells); walk-to cell (20,13) ~ putActor(20,52)
   verbs: 2@0043, 8@0027, 11@0027, 16@0043
  [0027] if (V[OBJ2] == 141) else goto @0040
  [002D] if !state08(V[OBJ1]) else goto @0035
  [0031] setState08(V[OBJ1])
  [0033] startSound(12)
  [0035] if state08(161) else goto @003D
  [003A] clearState04(160)
  [003D] goto @0042
  [0040] startScript(71)
  [0042] stopObjectCode
  [0043] if state08(V[OBJ1]) else goto @004B
  [0047] clearState08(V[OBJ1])
  [0049] startSound(12)
  [004B] setState04(160)
  [004E] stopObjectCode
== OBJECT 160 'outer door' rect x=10 y=0 w=15 h=14 (8px cells); walk-to cell (17,13) ~ putActor(17,52)
   verbs: 1@001F, 2@002B
  [001F] if !state04(V[OBJ1]) else goto @0028
  [0023] startScript(10)
  [0025] goto @002A
  [0028] startScript(69)
  [002A] stopObjectCode
  [002B] if state08(V[OBJ1]) else goto @0033
  [002F] clearState08(V[OBJ1])
  [0031] startSound(42)
  [0033] stopObjectCode
== OBJECT 214 'badge' rect x=34 y=15 w=3 h=1 (8px cells); walk-to cell (35,15) ~ putActor(35,60)
   verbs: 3@003E, 12@001F, 14@001C
  [001C] pickupObject(V[OBJ1])
  [001E] stopObjectCode
  [001F] printEgo("Meteor Police, badge number 714.")
  [003D] stopObjectCode
  [003E] if (V[OBJ2] == 13) else goto @0046
  [0044] startScript(157)
  [0046] stopObjectCode
== OBJECT 453 'loose brick' rect x=34 y=6 w=1 h=1 (8px cells); walk-to cell (33,13) ~ putActor(33,52)
   verbs: 9@001E
  [001E] V[214]=V[EGO]
  [0021] startScript(137)
  [0023] stopObjectCode
```

### Room 31 (lab entry)

```
== EXIT
  [0000] resource(49,op=0x52)
  [0003] resource(63,op=0x62)
  [0006] stopScript(117)
  [0008] stopScript(115)
  [000A] stopScript(99)
  [000C] stopObjectCode
== ENTRY
  [0000] lights(11,0,0)
  [0004] stopObjectCode
== OBJECT 166 'door' rect x=5 y=1 w=11 h=12 (8px cells); walk-to cell (7,13) ~ putActor(7,52)
   verbs: 1@001B, 2@0021, 13@0027
  [001B] startScript(10)
  [001D] setState08(163)
  [0020] stopObjectCode
  [0021] startScript(11)
  [0023] clearState08(163)
  [0026] stopObjectCode
  [0027] if state08(V[OBJ1]) else goto @0037
  [002B] V[175]=0
  [002F] startScript(164)
  [0031] loadRoomWithEgo(obj=163,room=4,255,255)
  [0037] stopObjectCode
== OBJECT 168 'door' rect x=46 y=1 w=4 h=14 (8px cells); walk-to cell (45,14) ~ putActor(45,56)
   verbs: 1@001B, 2@0039, 13@003F
  [001B] V[1]=isScriptRunning(49)
  [001E] if (V[1] == 0) else goto @002C
  [0024] startScript(10)
  [0026] setState08(169)
  [0029] goto @0038
  [002C] printEgo("It's stuck!")
  [0038] stopObjectCode
  [0039] startScript(11)
  [003B] clearState08(169)
  [003E] stopObjectCode
  [003F] if state08(V[OBJ1]) else goto @0045
  [0043] startScript(147)
  [0045] stopObjectCode
```

### Room 30 (Zom-B-Matic lab)

```
== EXIT
  [0000] stopScript(127)
  [0002] stopScript(129)
  [0004] stopSound(59)
  [0006] stopObjectCode
== ENTRY
  [0000] lights(11,0,0)
  [0004] setBoxFlags(5,0)
  [0007] putActorInRoom(23,30)
  [000A] putActor(23,36,68)
  [000E] setActorElevation(23,4)
  [0011] setBoxFlags(5,128)
  [0014] animateActor(23,250)
  [0017] animateActor(23,12)
  [001A] putActorInRoom(9,30)
  [001D] putActor(9,38,66)
  [0021] if !state08(176) else goto @0028
  [0026] startSound(59)
  [0028] if (V[108] == 1) else goto @0030
  [002E] startScript(127)
  [0030] if (V[108] == 2) else goto @0038
  [0036] startScript(127)
  [0038] V[1]=isScriptRunning(43)
  [003B] if (V[1] == 0) else goto @0052
  [0041] startScript(129)
  [0043] if (V[108] == 0) else goto @0052
  [0049] V[108]=1
  [004D] resource(123,op=0x51)
  [0050] startScript(125)
  [0052] resource(54,op=0x61)
  [0055] stopObjectCode
== OBJECT 255 'door' rect x=72 y=1 w=6 h=15 (8px cells); walk-to cell (73,15) ~ putActor(73,60)
   verbs: 1@0021, 2@003B, 8@004E, 11@004E, 13@0043, 16@004E
  [0021] if !state04(V[OBJ1]) else goto @002D
  [0025] startScript(121)
  [0027] setState08(267)
  [002A] goto @003A
  [002D] printEgo("It's locked.")
  [003A] stopObjectCode
  [003B] startScript(122)
  [003D] clearState08(267)
  [0040] setState04(V[OBJ1])
  [0042] stopObjectCode
  [0043] if state08(V[OBJ1]) else goto @004D
  [0047] loadRoomWithEgo(obj=267,room=51,255,255)
  [004D] stopObjectCode
  [004E] doSentence(11,415,V[OBJ2],0)
  [0054] stopObjectCode
== OBJECT 415 'card slot' rect x=78 y=7 w=2 h=3 (8px cells); walk-to cell (76,16) ~ putActor(76,64)
   verbs: 8@003F, 11@003F, 12@0022, 16@003F
  [0022] printEgo("Insert card key to unlock door.")
  [003E] stopObjectCode
  [003F] if (V[OBJ2] == 104) else goto @0054
  [0045] clearState04(255)
  [0048] startSound(54)
  [004A] doSentence(1,255,0,0)
  [0051] goto @0063
  [0054] printEgo("It doesn't fit.")
  [0063] stopObjectCode
```

### Room 51 (meteor room)

```
== EXIT
  [0000] stopSound(59)
  [0002] putActorInRoom(20,0)
  [0005] putActor(20,0,0)
  [0009] stopScript(128)
  [000B] stopObjectCode
== ENTRY
  [0000] lights(11,0,0)
  [0004] resource(126,op=0x51)
  [0007] if (V[162] == 0) else goto @0028
  [000D] putActorInRoom(16,51)
  [0010] putActor(16,40,50)
  [0014] animateActor(16,16)
  [0017] V[1]=isScriptRunning(43)
  [001A] if (V[1] == 0) else goto @0028
  [0020] resource(20,op=0x21)
  [0023] resource(20,op=0x23)
  [0026] startScript(128)
  [0028] if !state08(176) else goto @0032
  [002D] startSound(59)
  [002F] resource(126,op=0x51)
  [0032] resource(128,op=0x51)
  [0035] stopObjectCode
== OBJECT 45 'meteor' rect x=40 y=8 w=4 h=3 (8px cells); walk-to cell (40,14) ~ putActor(40,56)
   verbs: 11@004E, 14@001B
  [001B] if (V[108] == 2) else goto @003A
  [0021] pickupObject(V[OBJ1])
  [0023] clearState08(V[OBJ1])
  [0025] setState02(V[OBJ1])
  [0027] V[162]=1
  [002B] actorOps(8,24,sub=4)
  [002F] putActorInRoom(16,0)
  [0032] stopScript(128)
  [0034] putActorInRoom(20,0)
  [0037] goto @004D
  [003A] printEgo("I can't get it loose!")
  [004D] stopObjectCode
  [004E] doSentence(11,V[OBJ2],V[OBJ1],0)
  [0053] stopObjectCode
== OBJECT 176 'switch' rect x=16 y=8 w=3 h=5 (8px cells); walk-to cell (16,14) ~ putActor(16,56)
   verbs: 5@001F, 9@001F, 10@001F, 11@001F
  [001F] if !state08(V[OBJ1]) else goto @002D
  [0023] setState08(V[OBJ1])
  [0025] stopScript(125)
  [0027] stopSound(59)
  [0029] startSound(61)
  [002B] startScript(126)
  [002D] stopObjectCode
== OBJECT 177 'door' rect x=52 y=1 w=4 h=15 (8px cells); walk-to cell (53,15) ~ putActor(53,60)
   verbs: 1@001B, 2@0021, 13@0024
  [001B] startScript(121)
  [001D] setState08(59)
  [0020] stopObjectCode
  [0021] startScript(122)
  [0023] stopObjectCode
  [0024] if state08(V[OBJ1]) else goto @0041
  [0028] if (V[152] == 1) else goto @0037
  [002E] loadRoomWithEgo(obj=108,room=52,255,255)
  [0034] goto @0041
  [0037] setOwnerOf(153,15)
  [003B] loadRoomWithEgo(obj=153,room=16,255,255)
  [0041] stopObjectCode
== OBJECT 267 'door' rect x=2 y=1 w=6 h=15 (8px cells); walk-to cell (6,15) ~ putActor(6,60)
   verbs: 1@001B, 2@0021, 13@0027
  [001B] startScript(121)
  [001D] setState08(255)
  [0020] stopObjectCode
  [0021] startScript(122)
  [0023] clearState08(255)
  [0026] stopObjectCode
  [0027] if state08(V[OBJ1]) else goto @0031
  [002B] loadRoomWithEgo(obj=255,room=30,255,255)
  [0031] stopObjectCode
```
