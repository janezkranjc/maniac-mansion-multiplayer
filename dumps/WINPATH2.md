# Maniac Mansion V2 — Edsel ending and publishing-contract ending (teleport-minimal)

Same method and notation as `WINPATH.md`: nothing was run; object handlers were decoded from `mansiond/NN.LFL` (not from the shifted `room-NN.txt`); `oNNN@off` is an object-relative offset in that object's code, `sNNN [off]` is `script-NNN.txt`. `st08/st04/st02` are object state bits, `owner(o)` 15 = in a room, 14 = inside something, 0 = gone. Sentences are `verb objA [objB]`; the handler that runs is objA's.

**Correction carried over from your run:** the "wrong 4th digit is accepted" claim in `WINPATH.md` §5.2 is false in the engine. Nothing below uses it. Every keypad here needs the real values.

Only state-changing sentences are listed. Rows marked *(UI)* change nothing the ending needs; they only make the next object clickable for a human.

---

## 1. Edsel ending — script 130 with Var[162]==2

### 1.1 What the scripts require

- `11 340 215` (Use yellow key in Edsel) starts script 130 unconditionally once the trunk is closed (room 16 o340@001E–005F). Script 130 only chains to script 63 if `Var[162]==2` (s130 [0096]–[009C]).
- `Var[162]=2` is set only by putting the meteor in the trunk (room 16 o151@0069–007D).
- The meteor (object 45) can only be picked up when `Var[108]==2` (room 51 o45@001B), and Var[108] becomes 2 only through script 126, i.e. after the switch 176 is thrown (s126 [0012], [018F]).
- Room 51 runs script 128 while `Var[162]==0`: a spark walks to the ego and ends the game unless `st08(269)` (suit taken) (s128 [0039]–[0052]). So the suit is needed in practice.
- The suit handler turns the acting kid into **actor 8** and moves that kid's inventory to actor 8, using `Var[116]` as "the kid" (room 30 o269@0035–004D). `Var[116]` is set only by script 147, which runs from walking through door 168 (s147 [0000]). So `13 168` is required, not just convenient.

**Kid ids required:** any one kid K in 1..7. No specialist. After step E3 the only controllable actor is 8.

### 1.2 Steps

| # | Actor | Room | Sentence | Meaning | Preconditions | Assert afterwards | Proof |
|---|---|---|---|---|---|---|---|
| E1 | K | 20 | `14 215` | Pick up yellow key | — | owner(215)=K | room 20 o215@001F |
| E2a | K | 31 | `1 168` | Open lab door | !running(49) | st08(168)=1, st08(169)=1 | room 31 o168@001B–0026 |
| E2b | K | 31 | `13 168` | Walk through | st08(168)=1 | script 147: Var[116]=K, st04(143)=1; K in room 30. Room 30 ENTRY: Var[108] 0→1, script 125 running | o168@003F, s147, room 30 ENTRY @0043–0050 |
| — | K | 30 | `1 170` *(UI)* | Open locker | — | st08(170)=1 (suit is the locker's child) | room 30 o170@001B |
| E3 | K | 30 | `14 269` | Pick up radiation suit | Var[116]==K, K holds 215 | VAR_EGO (Var[0])=8; actor 8 in room 30 at (65,56); owner(215)=8; st08(269)=1, st02(269)=1; room(k)=0 for every k in 1..7; Var[47]=Var[48]=Var[49]=0 | room 30 o269@0023–008C |
| E4 | 8 | 51 | `5 176` | Turn off switch | st08(176)=0 | st08(176)=1; script 125 stopped; script 126 runs (cutscene, "I can't disable it!"), then Var[108]==2 and script 127 running | room 51 o176@001F–002B, s126 [00CD]–[016E], [018F] |
| — | | | *wait* | | | `!running(126) && Var[108]==2` | |
| E5 | 8 | 51 | `14 45` | Pick up meteor | Var[108]==2 | owner(45)=8, st02(45)=1, Var[162]=1, room(16)=0, script 128 stopped | room 51 o45@001B–0034 |
| E6 | 8 | 16 | `8 151 215` | Unlock trunk with yellow key | st08(151)=0, owner(215)=8 | st08(151)=1 | room 16 o151@003F–004B |
| E7 | 8 | 16 | `11 151 45` | Put meteor in trunk | owner(45)=8 | owner(45)=0, st08(268)=1, st02(268)=0, **Var[162]=2** | o151@0069–0081 |
| E8 | 8 | 16 | `2 151` | Close trunk | st08(151)=1 | st08(151)=0 | o151@0038 |
| E9 | 8 | 16 | `11 340 215` | Use yellow key in Edsel | st08(151)=0, st08(268)=1, Var[162]==2 | script 123 stopped; script 130: Var[152]=1, st08(134)=st08(186)=1, st08(554)=1, "Wheeeee!", then running(63) | o340@001E–005F, s130 |

Notes:

- E3 is one-way and destructive: all seven kids are sent to room 0 and every object owned by any of them (other than K's, which go to actor 8) gets owner 0 (o269@0062–0082). Do E1 first, with the same kid. Only objects 1..255 are transferred (o269@004D); 215, 104 and 60 qualify.
- E7 alternative: `11 45 151` (o45@004E forwards).
- E9 with the trunk still open only prints "I'd better close the trunk first." and queues the close and a retry (o340@0024–004E).
- E9 without the meteor in the trunk still launches the car (script 130 runs, Var[152]=1) but does not win. Check Var[162]==2 first.

### 1.3 Waits and deadlines

| What | Control | Predicate |
|---|---|---|
| Self-destruct | Room 30 ENTRY (from E2b) starts script 125. It waits for VAR_EGO x ≥ 20, then x ≥ 37, then starts script 123 = 10800 unfrozen ticks to script 62 (s125 [004D]–[013C], s123). E4 stops script 125, so if E4 lands before Fred finishes arming, script 123 never starts. Script 126's non-police branch does **not** stop script 123; only E9 does (o340@005D) | If `running(123)`, E9 must happen before it ends |
| Switch cutscene | script 126 | `!running(126)` before E5 |
| Launch | script 130 (about 15 s of delays) | `running(63)` |

### 1.4 Hazards

- Any un-suited kid in room 51 while Var[162]==0: script 128 → "YOWL!" → script 62 (s128 [0041]–[0052]). The room 51 ENTRY script starts it (unless script 43 is running).
- Calling the Meteor Police kills this route: script 43 sets Var[162]=3 and makes object 45 untouchable (s043 [020C]–[020F]).
- Unlocking the trunk again after E7 starts script 128 (o151@004D–0053). Harmless in the suit, but don't.
- Script 123 countdown (above).

### 1.5 Purple Tentacle and the lab code

- The route touches room 31 only for E2a/E2b. Script 117 (which starts the chase, script 49) is started only by the inner-door walk-to handler `13 163` (room 4 o163@005E). If nobody ever executes `13 163`, standing in room 31 is safe even if scripts 47, 48 or 155 have parked the tentacle there; E2a only needs `!running(49)`.
- The lab code is needed only for a legitimate `1 163` / `13 163`. Not needed here.
- If you do walk through 163: the badge is unusable on this route (it comes from the police). The remaining ways past him are the contract (`3 60 13`, section 2), Weird Ed's raid (Var[93]==1 → script 99, s049 [00D0]) or Green Tentacle's protection (bit 2960+kid → script 115, s049 [00BE]). I did not trace the last two.

### 1.6 Unverified (Edsel)

- **Garage door.** No handler on the trunk or the Edsel checks the garage door (objects 144–150, st08 set = closed). Room 16 ENTRY locks walk boxes 2–4 while `st08(149)`; I decoded the boxes and the trunk's walk point (35,60) lies in box 1, which is never locked, so teleporting actor 8 to about (35,62) should let E6–E9 run with the door closed. Not observed. A legitimate arrival through door 177 lands in box 2 and is stuck until a strong kid has opened the door (`1 144`, bit 2944, script 14) — and strength does not transfer to actor 8.
- **E3 with Var[116] unset.** I believe it would act on "actor 0" and lose the inventory; I did not test and recommend never doing it.
- Whether your teleport runs ENTRY scripts. E2b relies on `loadRoomWithEgo`, which does. Nothing else in 1.2 needs an ENTRY script.
- The suit-less variant (stay within 3 of the meteor so script 128 never fires, s128 [000D]) looks possible on paper for E5 but not for E4; not recommended.

---

## 2. Publishing-contract ending — script 118

### 2.1 What the scripts require

- `3 60 16` (Give contract to Meteor) → script 110 [01AA] → script 118. Script 118 wins only if `Var[101]==1`; otherwise the meteor says "I don't want that!" (s118 [0007], [00DD]).
- `Var[101]=1` is set only by the publisher cutscene, script 106, when the mailed envelope held the manuscript (`Var[82]==1`) **and** `Var[160]==2` (s106 [0010]–[00A7]).
- `Var[160]=2` is set only when **Wendy** retypes the manuscript: script 16 checks `VAR_EGO == 6`; any other kid sets it to 1 (s016 [000C]–[002F]).
- Syd/Razor's piano tape gives Var[101]=2 and Green Tentacle's demo tape gives 3 (s106 [01E2]–[01F9]). Those are recording contracts; they do **not** win at the meteor. Michael is not involved.

**Kid ids required:** Wendy (6) for step C3. Everything else can be done by any kid, but the envelope, manuscript and contract must end up in the right hands, so the list below has Wendy do it all.

### 2.2 Steps

| # | Kid | Room | Sentence | Meaning | Preconditions | Assert afterwards | Proof |
|---|---|---|---|---|---|---|---|
| C1 | 6 | 17 | `4 190` | Turn on TV | st08(157)=0 (power on) | script 112 cutscene, then bit 2974 set: `Var[185] & 0x4000` | room 17 o190@0019–0024, s112 [00CE] |
| — | 6 | 22 | `1 209` *(UI)* | Open desk | — | st08(209)=1 | room 22 o209@001D |
| C2 | 6 | 22 | `14 210` | Pick up manuscript | — | owner(210)=6 | o210@0045 |
| C3 | 6 | 27 | `6 210 416` | Fix manuscript with typewriter | **VAR_EGO==6**, owner(210)=6 | script 16 (5 s): Var[160]=2, "Ah! That's much better." | o210@0023, s016 |
| C4 | 6 | 9 | `14 222` | Pick up sealed envelope | — | owner(222)=6, st08(222)=1, owner(221)=14 | room 9 o222@0033–0038 |
| C5 | 6 | 36 | `14 132` | Pick up glass jar | — | owner(132)=6 | room 36 o132@0027 |
| C6a | 6 | 7 | `4 88` | Turn on faucet | st08(88)=1 initially (off) | st08(88)=0 | room 7 o88@001D |
| C6b | 6 | 7 | `11 88 132` | Fill jar at faucet | st08(88)=0 | Var[166]=1 | o88@0027, s078 [000C]–[0012] |
| C7a | 6 | 7 | `1 85` | Open microwave | — | st08(85)=1 | room 7 o85@0029–0033 |
| C7b | 6 | 7 | `11 85 222` | Put envelope in | st08(85)=1, Var[81]==0, Var[85]≠1 | owner(222)=14, st08(31)=1, Var[85]=2 | o85@0093, s059 [0039]–[005C] |
| C7c | 6 | 7 | `11 85 132` | Put jar of water in | Var[166]≠0 | owner(132)=14, st08(83)=1, Var[85]=6 | s059 [0094]–[00D1] |
| C7d | 6 | 7 | `4 85` | Turn on microwave | Var[85]==6, power on | script 74 closes the door, script 58: after 240 ticks **Var[81]=1** | o85@0096, s074 [008E], s058 [0010]–[0016] |
| C7e | 6 | 7 | `1 85` | Open microwave | !running(58) | st08(85)=1, st02(31)=0 | o85@0029–0080 |
| C7f | 6 | 7 | `14 31` | Take envelope out | — | owner(222)=6, st08(31)=0, Var[85]=4 | room 7 o31@0036–003E |
| C8 | 6 | any | `1 222` | Open envelope | Var[81]==1 | Var[84]=1, owner(221)=6 (quarter), Var[81] still 1 | room 9 o222@0040–0056, s085 [006A]–[007E] |
| C9 | 6 | any | `11 222 210` | Put manuscript in envelope | Var[84]==1, Var[81]==1, Var[82]==0 | Var[82]=1, owner(210)=0 | o222@003D, s086 [000F]–[0046] |
| C10 | 6 | 27 | `11 416 222` | Type address on envelope | bit from C1, Var[104]==0 | Var[104]=1 | room 27 o416@0046–0082 |
| C11a | 6 | 1 | `14 165` | Pick up stamps | — | owner(165)=6, Var[100]=1 | room 1 o165@001D–0037 |
| C11b | 6 | any | `11 165 222` | Stamps on envelope | Var[81]==1 | Var[83]=1, owner(165)=0 | o165@003C–0063 |
| C12a | 6 | 1 | `1 276` | Open mailbox | — | st08(50)=1 | room 1 o276@0020 |
| C12b | 6 | 1 | `11 276 222` | Envelope in mailbox | st08(50)=1, Var[104]==1, Var[83]==1, Var[82]≠0 | owner(222)=14, st08(58)=1, st02(58)=0 | o276@0028–0096 |
| C12c | 6 | 1 | `2 276` | Close mailbox | — | st08(50)=0 | o276@0024 |
| C12d | 6 | 1 | `10 51` | Pull flag up | — | st08(51)=1 | room 1 o51@002B |
| C13 | 6 | 1 | `13 257` (or `13 61`) | Leave room 1 | st08(58)=1, Var[83]==1, Var[104]==1, st08(50)=0, st08(51)=1 | room 1 EXIT starts script 105: `running(105)` | room 1 EXIT @0004–0028 |
| — | | | *wait (2.3)* | Publisher replies | current room ≠ 1 | Var[101]==1, st08(60)=1, st02(60)=0, !running(105) | s105, s106 |
| — | 6 | 1 | `1 276` *(UI)* | Open mailbox | — | st08(50)=1 (contract is the mailbox's child) | o276@0020 |
| C14 | 6 | 1 | `14 60` | Pick up contract | st08(60)=1 | owner(60)=6 | room 1 o60@001F |
| C15 | 6 or 8 | 51 | `3 60 16` | Give contract to Meteor | Var[101]==1, actor 16 in room 51, giver within 4 of it | script 118: owner(60)=0, Var[101]=4, Var[108]=2, scripts 123/126/128 stopped, then running(63) (script 63 plays script 124, the talk show, first) | o60@0027, s110 [01AA], s118 |

Order constraints: C1 before C10; C3 before C9; C7 (steam) before C8 (open); C8 before C9; C7 before C11b. C10 and C11 can come any time after C7f.

Alternatives: `11 222 85` and `11 132 85` reach the microwave too (swap handlers); `11 210 222` reaches script 86 via o210@005B; `11 51` toggles the flag.

### 2.3 Waits

Script 105 (s105), all in unfrozen ticks:

1. delay(3600), then delay(1800) repeatedly until `VAR_ROOM != 1`.
2. If st08(58) is no longer set it quits. Otherwise: st08(58)=0, st02(58)=1, st08(51)=0 (flag drops), owner(222)=0.
3. delay(10800), then cutscene script 106 (publisher reads the manuscript): Var[101]=1.
4. delay(18000). If Var[101]>0: delay(1800) repeatedly until `VAR_ROOM != 1`, then st08(60)=1, st02(60)=0, doorbell sound.

Minimum about 34200 ticks (9.5 min) plus the cutscene. Keep the current room away from room 1 at steps 1 and 4 or it stalls. Done when `!running(105) && st08(60)`. If script 105 ended and Var[101]==0, the manuscript was not Wendy's version (or the envelope held a tape).

Other short waits: script 112 after C1 (`!running(112)`), script 16 after C3, script 58 after C7d.

### 2.4 Delivering it: the meteor room and Purple Tentacle

- **Actor 16 must be in room 51.** Only the room 51 ENTRY script puts it there, at (40,50), and only while Var[162]==0 (room 51 ENTRY @0007–0014). That ENTRY also starts script 128 (the spark).
- **Suit variant (safe):** before C15 do Edsel steps E2a, E2b and E3 with Wendy holding the contract. Contract 60 moves to actor 8, and actor 8 does `3 60 16`. With st08(269) set, script 128 only loops.
- **No-suit variant:** script 128 waits 180 ticks, then fires only when the ego is more than 3 from the meteor (s128 [0008]–[000D]); script 118 freezes and stops it (s118 [000D], [0045]). Teleporting Wendy to within 3 of (40,50) and giving at once should work. Not observed; the suit variant is the one I trust.
- **Purple Tentacle:** only active if someone has executed `13 163` (see 1.5). If he is, `3 60 13` (Give contract to Purple Tentacle) with Var[101]==1 runs script 119: scripts 117 and 49 stopped, Var[151]=1, he steps aside, and the contract is **kept** (s110 [01A2], s119 [0001]–[0080]). It also works after he has caught the kid, until script 49 reaches its cutscene.
- **Lab code:** only for a legitimate `1 163`. Not needed for the teleport-minimal list.

### 2.5 Hazards

- **Opening the envelope before steaming it** (`1 222` while Var[81]==0): script 85 sets Var[81]=2, "ripped envelope". After that the microwave refuses it ("It's too late for that!"), stamps won't stick and script 86 calls it unusable. There is only one envelope, so the route is dead (s085 [006A]–[0070], s059 [0060], s086 [0015]).
- **Wrong water in the jar:** pool water sets Var[166]=2 (room 6 o139@006E–0074). Opening the microwave after heating it kills the kid: Var[95]=1 → script 61 (room 7 o85@0066–0079). Use the kitchen faucet only.
- **A non-Wendy kid using the typewriter on the manuscript** sets Var[160]=1 ("made it worse"). Wendy can redo it; the last pass before mailing counts.
- **Giving the contract to Green Tentacle** (`3 60 14`) with Var[101]==1: he kills the kid (s110 [015C]–[019E], Var[95]=4).
- **Mailbox left open or flag down at C13:** script 105 does not start. Re-enter room 1, fix, leave again.
- **Power off:** TV (C1) and microwave (C7d) refuse to work (o190@0029, s074 [0006]).
- Room 51 without the suit (see 2.4), and the script 123 countdown if you went through room 30 (see 1.3). Script 118 stops script 123.
- If Dave (3) is dead, Var[115]==1 and script 63/124 use Var[116] for the on-screen kid; it is only set by script 147. With Dave alive script 63 forces Var[116]=3 (s063 [0056]).

### 2.6 Unverified (contract)

- **Direct pickup of child objects.** `14 222` (in the wall safe), `14 210` (in the desk), `14 165` (stamps, child of the not-yet-delivered package 57) and `14 60` are given without opening their parents. `pickupObject` in ScummVM does not check the parent, so I expect them to work as injected sentences. Legitimately the stamps need the package to have arrived (script 111) and `1 57`, and the envelope needs the safe combination Var[55..58].
- **C13 needs a real room change.** The trigger is room 1's EXIT script. If your teleport does not run EXIT scripts, use `13 257` or `13 61`.
- **C15 needs room 51's ENTRY script** to have placed actor 16 (2.4).
- The quarter (221) handed out at C8 is a side effect, not needed.
- That script 63 behaves when entered with Var[101]==4 and Var[116] forced to 3 while actor 3 is in room 0 (suit variant). Script 124 only does `putActorInRoom(Var[116],42)`, so I expect it to be fine.
- Timings assume 60 ticks/s and that cutscenes freeze other scripts.
