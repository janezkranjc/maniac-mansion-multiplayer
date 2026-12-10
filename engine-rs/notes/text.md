# text.rs

Port of `charset.cpp` (`CharsetRendererV2`), `string.cpp`, `verbs.cpp`,
`input.cpp` and the state part of `cursor.cpp` for Maniac Mansion v2 DOS.

## Names a caller has to know

- `VerbSlot::type` is `r#type`. `StringTab::_default` is `default`. `StringTab`
  has the `StringSlot` fields directly (the C++ base class is flattened).
- `Cursor` is the anonymous struct behind `_cursor`.
- `charset_set_color(color, shadow_mode_special_flag)` always takes both
  arguments (the C++ default is `false`).
- `charset_draw_bits1` is a free function taking `&CharsetRenderer` and the
  destination as `pixels, pitch, h`, so it can borrow a virtual screen next to
  `self.charset`. `charset_draw_char` takes the surface the same way.
- `charset_get_string_width` takes `&self` (setting the charset is a no-op).
- `process_keyboard` is `ScummEngine_v2::processKeyboard`; the base class
  `ScummEngine::processKeyboard` is `process_keyboard_scumm`.
- `handle_mouse_over` and `check_exec_verbs` are the `ScummEngine_v2`
  versions; `handle_mouse_over` includes the base class part.
- `draw_verb(verb, mode)` has no text-to-speech argument.
- `handle_next_charset_code(a: Option<usize>, code: &mut i32)`: `a` is the actor index.
- `convert_message_to_string(msg, dst: &mut [u8], dst_size)` and the four
  `convert_*_message` helpers write into `dst` from its start. A caller that
  wants the result in `self.charset_buffer` converts into a local
  `[u8; 512]` and copies it.
- `sentence_buf` is `Vec<u8>` without terminator; `draw_preposition` (script
  module) appends to it.
- `charset.text_screen_id` is `i32`.

## Not in this module, though one might look for it here

- `runInputScript` is in `script.cpp` (with the talk-verb hook), `drawPreposition`
  and `o2_verbOps` (the "Talk" verb name) in `script_v2.cpp`. Our diff to
  `verbs.cpp` is an include and a blank line: there is no `mp_` call in this module.
- `restoreCharsetBg` and `clearTextSurface` are in `gfx.cpp`.
- `runObject` does not exist in this ScummVM version.
- `CHARSET_1` is called `displayDialog` in this ScummVM version.

## Left out

- `drawVerbBitmap`: image verbs are only made by `setVerbObject`, which no v2
  opcode calls. `draw_verb` panics if it meets one.
- `addLinebreaks`, `fakeBidiString`, `translateText`, `wrapSegaCDText`, the
  v7 text code, text-to-speech, `parseEvents` and everything behind
  `isUsingOriginalGUI()`.
- `clear_clicked_status` does not reset `_mouseWheelFlag` (original save/load dialog only).
- Cursor images: `set_builtin_cursor`, `set_snail_cursor` keep width, height
  and hotspot only; `reset_cursors`, `update_cursor` are empty.

## Not faithful

- Keys that open a ScummVM dialog in the C++ (F5 menu, F8 restart, space
  pause, `[` `]` volume, ctrl-r message): the key is swallowed as in the C++
  but no dialog runs; `[` `]` do not change the music volume. `+`/`-` change
  `default_text_speed` and call `set_talk_speed`; the value dialog is taken to
  return the value unchanged.
- `show_message_dialog` (`printString` slot 3) converts the message and sets
  the colour but does not set `VAR_KEYPRESS` from a dialog. `printString` is
  not reached by v2 scripts (`decodeParseString` calls `actorTalk` directly).
- Glyphs 128..255: the font table has 128 glyphs and the C++ reads past its
  end; here they are blank.
- `display_dialog` with `_string[0].overhead` set and a talking actor panics:
  the C++ reads `VAR(VAR_V5_TALK_STRING_Y)`, which is unset in v2 and fails
  there too. Nothing in v2 sets `overhead`.
- Variables that do not exist in v2 (`VAR_DEFAULT_TALK_DELAY`, `VAR_CHARINC`,
  `VAR_RESTART_KEY`, `VAR_PAUSE_KEY`, `VAR_TALKSTOP_KEY`, `VAR_MAINMENU_KEY`,
  `VAR_CAMERA_FAST_X`, `VAR_PRE_SAVELOAD_SCRIPT`) are treated as the constant
  `0xFF` instead of being read from `var_*` fields.
- Writes outside a surface are dropped, reads past a buffer give 0.
