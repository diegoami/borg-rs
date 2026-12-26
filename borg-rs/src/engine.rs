//! Safe access to the C game engine: the permanent FFI boundary.
//!
//! The Borg runs inside the engine's single thread, called from
//! `inkey_hack` (or the `^Z` command). The engine globals read here are
//! stable for the duration of such a call.

use crate::headers;
use core::marker::PhantomData;

// ---------------------------------------------------------------------------
// The Borg state and the engine's entries into the Borg
//
// All Borg state is one `BorgState` (the C globals of borg/*.c). It is
// allocated on the first entry and never freed (the C globals lived for
// the whole process too), and it is reached only here: the engine calls
// into the Borg through four callbacks (the `inkey_hack` hook in borg.rs,
// the `EVENT_BELL` handler in borg_io.rs, the `EVENT_LEAVE_GAME` handler in
// borg_init.rs, and `do_cmd_borg` below), each of which goes through
// `enter`. `enter` hands the callback a `&mut BorgState`, and Borg code
// passes it down explicitly; no Borg code holds the state any other way.
//
// Nested entry (docs/SELF-REVIEW.md U1). A Borg call into the engine that
// waits for a key (a long `msg()` with `auto_more` off goes through
// `msg_flush` -> `anykey` -> `inkey_ex` -> the hook), rings the bell, or
// shows a message can run the Borg again while the outer Borg call is
// still running and holds its `&mut BorgState`. C has the same nesting (no
// guard in `inkey_ex`), so it is kept. To make it sound, every engine
// wrapper that can get there takes the caller's `&mut BorgState` and
// *lends* it for the duration of the engine call (`lend`): the nested
// entry then works on a reborrow of the caller's reference, which the
// caller cannot use until the engine call returns. A nested entry is
// reported on stderr (the harness keeps `stderr.log` per run). A nested
// entry from an engine call that does not lend the state would alias the
// outer reference; it cannot be made sound, so it panics (abort) after the
// report. The lending wrappers are: `msg`, `event_signal`,
// `event_signal_message_null`, `get_string`, `get_com`, `get_com_ex`,
// `get_quantity`, `target_set_interactive`, `screen_save`, `screen_load`,
// `Menu::select`, `project_from_player`, `do_cmd_wiz_cure_all` and
// `do_cmd_redraw`.

// Single thread (docs/SELF-REVIEW.md, review finding 3). The engine is
// single-threaded and calls the Borg only from its own thread. `enter` is
// `pub(crate)` and only the four callbacks call it; three of them are
// private `extern "C"` functions the Borg registers with the engine and
// `do_cmd_borg` is a private `#[no_mangle]` symbol, so no Rust code outside
// the crate can enter. `enter` also checks, on every entry, that the
// engine is set up (`z_info` and `player` allocated: every callback comes
// after `init_angband` and character creation) and that it runs on the
// thread of the first entry (a `ThreadId` compare). The safe wrappers
// below read engine globals; they are meant for Borg code, which only
// runs inside an entry, on the engine thread.

use crate::state::BorgState;

/// The root of the Borg state and the entry bookkeeping.
struct Root {
    /// The one `BorgState` (NULL until the first entry).
    state: *mut BorgState,
    /// How many engine callbacks into the Borg are running.
    depth: u32,
    /// The state lent to the engine call running now (NULL if none).
    lent: *mut BorgState,
    /// The engine thread (the thread of the first entry).
    thread: Option<std::thread::ThreadId>,
}

/// Engine thread only (the Borg never runs on another thread; `enter`
/// checks it).
static mut ROOT: Root =
    Root { state: core::ptr::null_mut(), depth: 0, lent: core::ptr::null_mut(), thread: None };

/// The root, as a raw pointer (no reference to the static is kept).
fn root() -> *mut Root {
    &raw mut ROOT
}

/// Run an engine callback into the Borg with the state (see above). Only
/// the engine's callbacks call it.
pub(crate) fn enter<R>(f: impl FnOnce(&mut BorgState) -> R) -> R {
    // The engine is set up before it calls the Borg (plain pointer reads).
    // SAFETY: plain reads of two pointer globals.
    let ready = unsafe { !headers::init_h::z_info.is_null() && !headers::player_h::player.is_null() };
    assert!(ready, "borg-rs: Borg entered before the engine was set up");
    crate::knowledge::load(read_knowledge);
    let me = std::thread::current().id();
    // SAFETY: ROOT is only touched in this function, `lend` and
    // `check_access`, never through a kept reference. The thread check
    // below runs before anything else in ROOT is touched; the first entry
    // records the thread (the engine calls the Borg from one thread only,
    // so the first entry is on the engine thread).
    let (depth, p, saved_lent) = unsafe {
        let root = &mut *root();
        match root.thread {
            None => root.thread = Some(me),
            Some(t) => assert!(t == me, "borg-rs: Borg entered from a second thread"),
        }
        if root.state.is_null() {
            root.state = Box::into_raw(Box::default());
        }
        root.depth += 1;
        let p = if root.depth == 1 { root.state } else { root.lent };
        (root.depth, p, core::mem::replace(&mut root.lent, core::ptr::null_mut()))
    };
    if depth > 1 {
        eprintln!("borg-rs: nested Borg entry (depth {depth})");
        assert!(!p.is_null(), "borg-rs: nested Borg entry from an engine call that does not lend the state");
    }
    // SAFETY: at depth 1 no Borg code is running, so no other reference
    // into the state exists. At depth > 1 `p` is the reference the running
    // Borg code lent to the engine call that led here (`lend`); that code
    // cannot use it until the call returns, which is after `f` returns.
    let st = unsafe { &mut *p };
    // The live game values as the game left them (Track O, O7).
    st.game = crate::game_view::LiveGame::reading(read_game_view);
    // The notes made in this entry are shown before the engine runs again
    // (Track O, O6; see `borg_io::NoteLog`); a nested entry shows its own
    // before those of the entry it interrupted.
    let saved_notes = st.log.suspend();
    let r = f(st);
    crate::borg_execute::apply_commands(st);
    crate::borg_io::flush_notes(st);
    st.log.resume(saved_notes);
    // SAFETY: as above.
    unsafe {
        let root = &mut *root();
        root.depth -= 1;
        root.lent = saved_lent;
    }
    r
}

/// Run an engine call that may enter the Borg again (see above) with the
/// caller's state lent to that entry.
fn lend<R>(st: &mut BorgState, f: impl FnOnce() -> R) -> R {
    // The commands decided so far are queued and the notes made so far are
    // shown before the engine call (Track O, O6; see `borg_io::NoteLog`).
    crate::borg_execute::apply_commands(st);
    crate::borg_io::flush_notes(st);
    let p: *mut BorgState = st;
    // SAFETY: engine thread only; see `enter`.
    let saved = unsafe {
        // Only the root state can be lent (a `BorgState` made elsewhere
        // would hand a nested entry an unrelated state, and its `access`
        // token would not bind the caller's object handles).
        assert!(core::ptr::eq(p, (*root()).state), "borg-rs: lending a state that is not the Borg's");
        core::mem::replace(&mut (*root()).lent, p)
    };
    let r = f();
    // SAFETY: as above.
    unsafe { (*root()).lent = saved };
    // The engine call may have run the game (Track O, O7).
    st.game = crate::game_view::LiveGame::reading(read_game_view);
    r
}

/// `player->class->magic.total_spells` (0 without a class).
fn spell_flags_total() -> i32 {
    // SAFETY: `player->class` is NULL or an entry of the class list.
    unsafe { player_ref().class.as_ref().map_or(0, |c| c.magic.total_spells) }
}

/// The live game values the Borg reads (Track O, O7; see `game_view`).
pub(crate) fn read_game_view() -> crate::game_view::GameView {
    read_checked("view", read_game_view_now)
}

/// The view, read now (see `read_game_view`).
fn read_game_view_now() -> crate::game_view::GameView {
    let p = player_ref();
    // SAFETY: `cave` is NULL or the current level, valid while the game
    // runs; `player->timed` is allocated with TMD_MAX entries with the
    // player (or NULL before).
    let (cave_size, timed) = unsafe {
        let c = headers::cave_h::cave;
        let size = (!c.is_null()).then(|| ((*c).width, (*c).height));
        let n = crate::headers::player_timed_h::TMD_MAX as usize;
        let timed = if p.timed.is_null() { Vec::new() } else { std::slice::from_raw_parts(p.timed, n).to_vec() };
        (size, timed)
    };
    // SAFETY: `player->race` and `player->class` are NULL or entries of
    // the lists loaded at startup; `spell_flags` is NULL or allocated with
    // the class's total_spells entries at birth.
    let (race, class, spell_flags) = unsafe {
        let race = (!p.race.is_null()).then(|| (*p.race).ridx);
        let class = (!p.class.is_null()).then(|| (*p.class).cidx);
        let n = if p.class.is_null() { 0 } else { (*p.class).magic.total_spells.max(0) as usize };
        let flags = if p.spell_flags.is_null() { Vec::new() } else { std::slice::from_raw_parts(p.spell_flags, n).to_vec() };
        (race, class, flags)
    };
    let player_flags = if race.is_some() && class.is_some() { player_flags() } else { [0; OF_SIZE] };
    let know = crate::knowledge::know();
    // SAFETY: `upkeep` is NULL or allocated with the player.
    let arena_level = unsafe { p.upkeep.as_ref().is_some_and(|u| u.arena_level) };
    let notice = (!p.upkeep.is_null() && !p.obj_k.is_null()).then(player_notice);
    crate::game_view::GameView {
        kind_aware: (0..know.kinds.len()).map(|k| kind(k).aware).collect(),
        temporary_brands: crate::game_view::Lazy::reading(read_temporary_brands),
        temporary_slays: crate::game_view::Lazy::reading(read_temporary_slays),
        arena_level,
        shapechanged: crate::game_view::Lazy::reading(read_shapechanged),
        delay_factor: p.opts.delay_factor,
        died_from: p.died_from.iter().take_while(|&&c| c != 0).map(|&c| c as u8).collect(),
        full_name: c_array_bytes(&p.full_name),
        notice,
        no_light: crate::game_view::Lazy::reading(read_no_light),
        // SAFETY: plain reads of the Term pointer and the hook.
        term: (!unsafe { crate::headers::ui_term_h::Term }.is_null()).then(term_geometry),
        panel_hook: unsafe { headers::game_input_h::panel_contains_hook }.is_some(),
        player_grid: p.grid,
        objects: crate::game_view::Objects::new(Some(read_object)),
        squares: crate::game_view::Squares::new(cave_size.is_some().then_some(read_square as fn(i32, i32) -> crate::game_view::Square)),
        opts: p.opts.opt.to_vec(),
        timed,
        pflags: p.state.pflags,
        turn: game_turn(),
        cave_size,
        race,
        class,
        spell_flags,
        spell_chances: crate::game_view::Lazy::reading(read_spell_chances),
        player_flags,
        kind_dice: crate::game_view::Lazy::reading(read_kind_dice),
        spell_dice: crate::game_view::Lazy::reading(read_spell_dice),
    }
}

// The values of the view read on their first use (`game_view::Lazy`).

/// `spell_chance(i)` for each spell of the player's class, while there is
/// a level and a class (spell_chance reads the player's grid on the level,
/// PF_UNLIGHT).
fn read_spell_chances() -> Option<Vec<i16>> {
    read_checked("spell chances", || {
        // SAFETY: `cave` and `player->class` are plain pointer reads.
        let ready = unsafe { !headers::cave_h::cave.is_null() && !player_ref().class.is_null() };
        ready.then(|| {
            (0..spell_flags_total()).map(|i| {
                // SAFETY: plain call; the engine checks the index itself.
                unsafe { crate::headers::player_spell_h::spell_chance(i) }
            }).collect()
        })
    })
}

/// The dice with expressions of the kinds that have them, by kidx.
fn read_kind_dice() -> Vec<(usize, Vec<crate::knowledge::RandomValue>)> {
    read_checked("kind dice", || {
        crate::knowledge::know()
            .kinds
            .iter()
            .filter(|k| k.effect_list.iter().any(|e| e.dice == crate::knowledge::Dice::Expression))
            .map(|k| (k.kidx.ix(), live_dice(kind(k.kidx.ix()).effect)))
            .collect()
    })
}

/// The dice of each spell of the player's class, by spell index.
fn read_spell_dice() -> Vec<Vec<crate::knowledge::RandomValue>> {
    read_checked("spell dice", || (0..spell_flags_total()).map(|i| live_dice(spell_by_index_ref(i).effect)).collect())
}

/// `player_has_temporary_brand(player, i)` for `i < brand_max`.
fn read_temporary_brands() -> Vec<bool> {
    read_checked("temporary brands", || {
        let pp: *const crate::headers::player_h::player = player_ref();
        // SAFETY: the callee only reads the player's timed effects and the
        // static timed-effect table.
        (0..i32::from(crate::knowledge::know().z.brand_max)).map(|i| unsafe { crate::headers::obj_slays_h::player_has_temporary_brand(pp, i) }).collect()
    })
}

/// `player_has_temporary_slay(player, i)` for `i < slay_max`.
fn read_temporary_slays() -> Vec<bool> {
    read_checked("temporary slays", || {
        let pp: *const crate::headers::player_h::player = player_ref();
        // SAFETY: as `read_temporary_brands`.
        (0..i32::from(crate::knowledge::know().z.slay_max)).map(|i| unsafe { crate::headers::obj_slays_h::player_has_temporary_slay(pp, i) }).collect()
    })
}

/// `player_is_shapechanged(player)`.
fn read_shapechanged() -> bool {
    // SAFETY: the callee only reads the player's shape.
    read_checked("shapechanged", || unsafe { crate::headers::player_util_h::player_is_shapechanged(player_ref()) })
}

/// `no_light(player)`, while there is a level (it reads the player's grid).
fn read_no_light() -> Option<bool> {
    read_checked("no light", || {
        // SAFETY: `cave` is a plain pointer read; no_light is called only
        // while there is a level.
        unsafe { (!headers::cave_h::cave.is_null()).then(|| crate::headers::cave_h::no_light(crate::headers::player_h::player)) }
    })
}

/// The engine's call into the Borg commands (`do_cmd_borg`, called by
/// `do_cmd_try_borg` in cmd-misc.c for `^Z`). Private: only the engine
/// calls it (the `#[no_mangle]` symbol is exported all the same).
#[no_mangle]
extern "C" fn do_cmd_borg() {
    enter(crate::borg_commands::do_cmd_borg)
}

// ---------------------------------------------------------------------------
// Engine object handles (docs/SELF-REVIEW.md L4)
//
// A handle (`CarriedObject`, `StoreObject`, `GameObject`, `FloorObject`)
// is a raw pointer to an engine object plus a lifetime `'a`: the borrow of
// the state's `access` token it was made from (`inven_object(&st.access,
// i)`). Engine objects are freed or replaced only while the game runs,
// i.e. after the Borg returns a key, or inside an engine call that can run
// the game or the Borg again: exactly the calls that lend the state
// (`lend`, they take `&mut BorgState`). So:
//
// * a handle cannot be kept across a lending call: that call needs
//   `&mut st`, which conflicts with the shared borrow of `st.access` the
//   handle holds (a compile error, not a convention);
// * a handle cannot outlive the entry it was made in, nor be stored in
//   `BorgState` (which has no lifetime parameter): `st` itself is only
//   borrowed for the callback (`enter`);
// * the token must be the root state's own field: the constructors check
//   its address at run time (`check_access`), so a token of another
//   `BorgState` (or one moved out with `mem::swap`) panics instead of
//   making a handle that is not tied to the lent state.
//
// Handles stay `Copy` (copies share the lifetime). Mutating other fields
// of the state while a handle is alive is allowed (split borrows, e.g.
// `let BorgState { access, items, .. } = st;`).

/// The token that object handles borrow (`BorgState::access`).
#[derive(Default)]
pub struct Access {
    /// Not zero-sized, so its address identifies the root state's field.
    _addr: u8,
}

/// Panics unless `a` is the `access` field of the root state, inside an
/// entry.
fn check_access(a: &Access) {
    // SAFETY: engine thread only (see `enter`); plain reads of the root,
    // and the field address is computed without making a reference.
    let ok = unsafe {
        let root = &*root();
        root.depth > 0 && !root.state.is_null() && core::ptr::eq(a, core::ptr::addr_of!((*root.state).access))
    };
    assert!(ok, "borg-rs: object handle requested without the Borg state's access token");
}

/// The game's constants (`z_info`), for the engine boundary's own checks
/// (the Borg reads them from the knowledge table, `knowledge::z_info`).
fn z_info() -> &'static headers::init_h::angband_constants {
    // SAFETY: z_info is allocated by init_angband() before any Borg code
    // runs (`enter` checks it) and is never freed while the game runs. It
    // is only written while the game data is parsed, so a `'static` shared
    // reference never overlaps a write.
    unsafe { &*headers::init_h::z_info }
}

use crate::headers::z_type_h::loc;
use crate::knowledge::{check_flag_has, flag_has};



/// Read the current terminal's geometry.
fn term_geometry() -> crate::game_view::TermGeometry {
    use crate::headers::ui_term_h as t;
    // SAFETY: Term and the map/tile globals are set up by the frontend
    // before the Borg runs; we only read plain values.
    unsafe {
        let term = &*t::Term;
        let mode = term.sidebar_mode as usize;
        crate::game_view::TermGeometry {
            is_main: t::Term == t::angband_term[0],
            wid: term.wid,
            hgt: term.hgt,
            offset_x: term.offset_x,
            offset_y: term.offset_y,
            row_top_map: t::row_top_map[mode],
            row_bottom_map: t::row_bottom_map[mode],
            col_map: t::col_map[mode],
            tile_width: i32::from(t::tile_width),
            tile_height: i32::from(t::tile_height),
        }
    }
}

// ---------------------------------------------------------------------------
// Terminal

use crate::headers::game_event_h::{game_event_handler, game_event_type};
use crate::headers::__stddef_wchar_t_h::wchar_t;
use core::ffi::c_char;
use std::ffi::CString;

/// An opaque handle to an engine terminal (to restore the active one).
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct TermHandle(*mut crate::headers::ui_term_h::term);

/// The active terminal (`Term`).
pub fn term_current() -> TermHandle {
    // SAFETY: reads a pointer-sized global.
    unsafe { TermHandle(crate::headers::ui_term_h::Term) }
}

/// `angband_term[j]`, if that window exists.
pub fn angband_term(j: usize) -> Option<TermHandle> {
    // SAFETY: reads a pointer from a fixed-size global array.
    let t = unsafe { crate::headers::ui_term_h::angband_term[j] };
    (!t.is_null()).then_some(TermHandle(t))
}

/// `window_flag[j]`.
pub fn window_flag(j: usize) -> u32 {
    // SAFETY: reads a fixed-size global array.
    unsafe { crate::headers::ui_term_h::window_flag[j] }
}

/// `Term_activate(t)`.
pub fn term_activate(t: TermHandle) {
    // SAFETY: t came from term_current()/angband_term(), a live term.
    unsafe {
        crate::headers::ui_term_h::Term_activate(t.0);
    }
}

/// `Term_get_size(&w, &h)`.
pub fn term_get_size() -> (i32, i32) {
    let (mut w, mut h) = (0, 0);
    // SAFETY: out-pointers to locals.
    unsafe {
        crate::headers::ui_term_h::Term_get_size(&mut w, &mut h);
    }
    (w, h)
}

/// `Term_locate(&x, &y)`: the cursor position.
pub fn term_locate() -> (i32, i32) {
    let (mut x, mut y) = (0, 0);
    // SAFETY: out-pointers to locals.
    unsafe {
        crate::headers::ui_term_h::Term_locate(&mut x, &mut y);
    }
    (x, y)
}

/// `Term_erase(x, y, n)`.
pub fn term_erase(x: i32, y: i32, n: i32) {
    // SAFETY: plain call on the active term; the engine checks the
    // position (`Term_gotoxy`) and clips `n` to the row.
    unsafe {
        crate::headers::ui_term_h::Term_erase(x, y, n);
    }
}

/// `Term_addstr(n, a, s)` with a byte string (no interior NUL).
pub fn term_addstr(n: i32, a: i32, s: &[u8]) {
    let c = CString::new(s).expect("no NUL in term text");
    // SAFETY: c is a valid NUL-terminated string for the call.
    unsafe {
        crate::headers::ui_term_h::Term_addstr(n, a, c.as_ptr());
    }
}

/// `Term_fresh()`.
pub fn term_fresh() {
    // SAFETY: plain call on the active term.
    unsafe {
        crate::headers::ui_term_h::Term_fresh();
    }
}

/// The attribute and character on screen at (x, y) of the active term
/// (`Term->scr->a[y][x]`, `Term->scr->c[y][x]`).
/// Panics if (x, y) is off the term (C would read outside the screen).
pub fn screen_at(x: i32, y: i32) -> (i32, wchar_t) {
    // SAFETY: `Term` is the active term while the game runs; (x, y) is
    // inside it (checked below), and `scr` rows are allocated for its size.
    unsafe {
        let t = &*crate::headers::ui_term_h::Term;
        assert!((0..t.wid).contains(&x) && (0..t.hgt).contains(&y), "screen position off the term");
        let scr = &*t.scr;
        let a = *(*scr.a.offset(y as isize)).offset(x as isize);
        let c = *(*scr.c.offset(y as isize)).offset(x as isize);
        (a, c)
    }
}

// ---------------------------------------------------------------------------
// Text conversion (locale dependent, like the C code)

/// `wcstombs(dst, src, dst.len())`: convert the NUL-terminated wide
/// string `src` into `dst`. Returns the number of bytes written (not
/// counting the NUL), or `usize::MAX` on a conversion error.
pub fn wcstombs(dst: &mut [u8], src: &[wchar_t]) -> usize {
    assert!(src.contains(&0), "wide string must be NUL-terminated");
    // SAFETY: src is NUL-terminated; wcstombs writes at most dst.len().
    unsafe {
        crate::headers::stdlib_h::wcstombs(dst.as_mut_ptr() as *mut c_char, src.as_ptr(), dst.len())
    }
}

/// `text_mbstowcs(dst, src, n)`: the game's multibyte-to-wide conversion.
/// `src` must be NUL-terminated.
pub fn text_mbstowcs(dst: &mut [wchar_t], src: &[u8], n: i32) -> usize {
    assert!(src.contains(&0), "string must be NUL-terminated");
    assert!(n >= 0 && n as usize <= dst.len());
    // SAFETY: src is NUL-terminated; at most n wide chars are written.
    unsafe {
        crate::headers::z_util_h::text_mbstowcs(dst.as_mut_ptr(), src.as_ptr() as *const c_char, n)
    }
}

// ---------------------------------------------------------------------------
// Messages and events

/// `msg("%s", text)`. May wait for a key (lends the state).
pub fn msg(st: &mut BorgState, text: &[u8]) {
    let c = CString::new(text).expect("no NUL in message");
    // SAFETY: format string and argument are valid C strings.
    lend(st, || unsafe { crate::headers::message_h::msg(c"%s".as_ptr(), c.as_ptr()) })
}

/// `message_add(text, type)`.
pub fn message_add(text: &[u8], kind: u16) {
    let c = CString::new(text).expect("no NUL in message");
    // SAFETY: c is valid for the call; message_add copies it.
    unsafe { crate::headers::message_h::message_add(c.as_ptr(), kind) }
}

/// `N_GAME_EVENTS` (game-event.h): the size of the engine's handler table,
/// which every event function indexes by the event type without a check.
const N_GAME_EVENTS: game_event_type = crate::headers::game_event_h::EVENT_END + 1;

/// Panics unless `kind` indexes the engine's handler table.
fn check_event(kind: game_event_type) {
    assert!(kind < N_GAME_EVENTS, "game event type {kind} out of range");
}

/// A game event handler (`game_event_handler`), as a safe function: the
/// engine calls it with an event type, the event data (or NULL) and the
/// NULL user pointer registered here.
pub type EventHandler =
    extern "C" fn(game_event_type, *mut crate::headers::game_event_h::game_event_data, *mut core::ffi::c_void);

/// `event_signal_message(type, t, NULL)` (runs event handlers: lends the
/// state).
pub fn event_signal_message_null(st: &mut BorgState, kind: game_event_type, t: i32) {
    check_event(kind);
    // SAFETY: NULL message text is allowed by the engine; the type indexes
    // the handler table (checked).
    lend(st, || unsafe { crate::headers::game_event_h::event_signal_message(kind, t, core::ptr::null()) })
}

/// `event_add_handler(type, fn, NULL)`.
pub fn event_add_handler(kind: game_event_type, f: EventHandler) {
    check_event(kind);
    let f: game_event_handler = f;
    // SAFETY: registers a safe function pointer (no precondition for the
    // engine to meet) with a NULL user pointer; the type indexes the
    // handler table (checked).
    unsafe { crate::headers::game_event_h::event_add_handler(kind, Some(f), core::ptr::null_mut()) }
}

/// `event_remove_handler(type, fn, NULL)`.
pub fn event_remove_handler(kind: game_event_type, f: EventHandler) {
    check_event(kind);
    let f: game_event_handler = f;
    // SAFETY: unregisters a function pointer (a no-op if it is not
    // registered); the type indexes the handler table (checked).
    unsafe {
        crate::headers::game_event_h::event_remove_handler(kind, Some(f), core::ptr::null_mut())
    }
}

// ---------------------------------------------------------------------------
// Player, input, RNG

use crate::headers::ui_event_h::{keypress, ui_event_type};

/// `*player`. Private: the engine writes the player all the time, so the
/// reference is only used for the field reads at hand inside one wrapper,
/// never across an engine call (the compiler does not check this; it is
/// confined to this file).
fn player_ref() -> &'static crate::headers::player_h::player {
    // SAFETY: `player` is allocated at startup and lives for the game
    // (`enter` checks it is set up before any Borg code runs).
    unsafe { &*crate::headers::player_h::player }
}

/// `player->is_dead`
pub fn player_is_dead() -> bool {
    player_ref().is_dead
}

/// `player->died_from` (bytes up to the NUL).
pub fn player_died_from() -> Vec<u8> {
    let d = &player_ref().died_from;
    d.iter().take_while(|&&c| c != 0).map(|&c| c as u8).collect()
}

/// A copy of the game's `savefile` buffer (ui-game.c, `char savefile[1024]`).
pub fn savefile() -> [u8; 1024] {
    // SAFETY: plain copy of a char array global; engine thread.
    let s = unsafe { *core::ptr::addr_of!(crate::headers::ui_game_h::savefile) };
    s.map(|c| c as u8)
}

/// `memcpy(savefile, v, sizeof(savefile))`.
pub fn set_savefile(v: &[u8; 1024]) {
    // SAFETY: plain write of a char array global; engine thread.
    unsafe { *core::ptr::addr_of_mut!(crate::headers::ui_game_h::savefile) = v.map(|c| c as c_char) };
}

/// `path_build(savefile, sizeof(savefile), ANGBAND_DIR_ARCHIVE, leaf)`:
/// builds the path in place (bytes after its NUL are left as they were).
pub fn savefile_path_build_archive(leaf: &[u8]) {
    let leaf = CString::new(leaf).expect("no NUL in file name");
    // SAFETY: savefile has 1024 bytes and path_build writes at most that
    // many; ANGBAND_DIR_ARCHIVE is a C string set up at startup (or NULL,
    // which path_build accepts); leaf is a C string.
    unsafe {
        crate::headers::z_file_h::path_build(
            core::ptr::addr_of_mut!(crate::headers::ui_game_h::savefile) as *mut c_char,
            1024,
            crate::headers::init_h::ANGBAND_DIR_ARCHIVE,
            leaf.as_ptr(),
        );
    }
}

/// `player->upkeep->resting`
pub fn player_resting() -> i32 {
    // SAFETY: upkeep is allocated with the player.
    unsafe { (*player_ref().upkeep).resting }
}

/// `cmd_get_nrepeats()`
pub fn cmd_get_nrepeats() -> i32 {
    // SAFETY: plain call.
    unsafe { crate::headers::cmd_core_h::cmd_get_nrepeats() }
}

/// `Term_inkey(&ev, wait, take)`: returns the event type and its key.
pub fn term_inkey(wait: bool, take: bool) -> (ui_event_type, keypress) {
    // SAFETY: ui_event is a C union of plain-data structs that all start
    // with the type; Term_inkey zeroes it first, so reading the key
    // variant is always defined.
    unsafe {
        let mut ev: crate::headers::ui_event_h::ui_event = core::mem::zeroed();
        crate::headers::ui_term_h::Term_inkey(&mut ev, wait, take);
        (ev.type_0, ev.key)
    }
}

/// `flush(0, 0, 0)` (ui-input.c): discard pending input.
pub fn flush_input() {
    // SAFETY: the engine's flush ignores its arguments.
    unsafe { crate::headers::ui_input_h::flush(0, core::ptr::null_mut(), core::ptr::null_mut()) }
}

/// The game RNG's simple-mode state (`Rand_quick`, `Rand_value`).
pub fn rand_state() -> (bool, u32) {
    // SAFETY: plain globals.
    unsafe { (crate::headers::z_rand_h::Rand_quick, crate::headers::z_rand_h::Rand_value) }
}

/// Set `Rand_quick` and `Rand_value`.
pub fn set_rand_state(quick: bool, value: u32) {
    // SAFETY: plain globals, engine thread.
    unsafe {
        crate::headers::z_rand_h::Rand_quick = quick;
        crate::headers::z_rand_h::Rand_value = value;
    }
}

/// The `inkey_hack` callback type (a safe function: the engine has no
/// precondition to meet when it calls it).
pub type InkeyHack = extern "C" fn(core::ffi::c_int) -> keypress;

/// Set or clear `inkey_hack` (ui-input.c).
pub fn set_inkey_hack(f: Option<InkeyHack>) {
    let f: Option<unsafe extern "C" fn(core::ffi::c_int) -> keypress> = f.map(|f| f as _);
    // SAFETY: plain global, engine thread.
    unsafe { crate::headers::ui_input_h::inkey_hack = f }
}

// ---------------------------------------------------------------------------
// Game data lookups

/// Walk the activation list from `activations[1]` and return the index of
/// the first entry whose name equals `name` ignoring case (`my_stricmp`).
pub fn find_activation(name: &str) -> Option<i32> {
    let cname = CString::new(name).expect("no NUL in name");
    // SAFETY: `activations` is loaded at startup; the list is linked
    // through `next` and terminated by NULL; names are C strings.
    unsafe {
        let mut act = crate::headers::object_h::activations.add(1);
        while !act.is_null() {
            if crate::headers::z_util_h::my_stricmp((*act).name, cname.as_ptr()) == 0 {
                return Some((*act).index);
            }
            act = (*act).next;
        }
    }
    None
}

/// An object kind (`struct object_kind`).
pub type ObjectKind = crate::headers::object_h::object_kind;

// Engine tables (docs/SELF-REVIEW.md L5). `k_info`, `r_info`, `a_info`
// and `e_info` are written while the game runs (`aware`, `tried`,
// `everseen` and `ignore` of a kind, `everseen` of an ego -- `object_desc`
// itself sets them --, `cur_num` and `max_num` of a race, randarts at
// birth), so no reference into them is handed out: the accessors return
// a copy of one entry, read at the moment of the call (C reads through a
// pointer at the moment of each field access; the Borg makes no engine
// call that writes an entry between taking a copy and reading it, the
// same argument as for the old reference). `&'static` stays for data
// that nothing writes after the game data is loaded: `z_info`, `kb_info`
// (object bases), the race/class lists and the name strings.

/// `z_info->k_max`: the number of object kinds.
pub fn k_max() -> usize {
    usize::from(z_info().k_max)
}

/// `&k_info[kind]` (panics for `kind >= k_max`). No reference is made.
fn kind_ptr(kind: usize) -> *const ObjectKind {
    assert!(kind < k_max(), "object kind {kind} out of range");
    // SAFETY: plain read of the k_info pointer global (set when the game
    // data is loaded). k_info has k_max entries (index checked), so the
    // offset stays inside the allocation.
    unsafe { crate::headers::object_h::k_info.add(kind) }
}

/// A copy of `k_info[kind]` (panics for `kind >= k_max`).
#[inline]
pub fn kind(kind: usize) -> ObjectKind {
    let p = kind_ptr(kind);
    // SAFETY: p points at a live entry of k_info (see kind_ptr); copied at
    // once, no reference is kept.
    unsafe { *p }
}

/// `k_info[kidx].ignore` (changes while the game runs).
pub fn kind_ignore(kidx: usize) -> u8 {
    kind(kidx).ignore
}

/// An object base (`struct object_base`).
pub type ObjectBase = crate::headers::object_h::object_base;

/// `kb_info[0 .. TV_MAX]`, the object bases (indexed by tval).
pub fn kb_info() -> &'static [ObjectBase] {
    let n = crate::headers::obj_properties_h::TV_MAX as usize;
    // SAFETY: kb_info is allocated with TV_MAX entries (obj-init.c) when
    // the game data is loaded, before any Borg code runs, and lives for the
    // game. Nothing writes it after loading (no engine code assigns to an
    // object base outside the parser), so a shared `'static` slice never
    // overlaps a write.
    unsafe { std::slice::from_raw_parts(crate::headers::object_h::kb_info, n) }
}

/// `tval_find_idx(name)`: the tval with this name, or -1.
pub fn tval_find_idx(name: &str) -> i32 {
    let c = CString::new(name).expect("no NUL in name");
    // SAFETY: c is a valid C string for the call.
    unsafe { crate::headers::obj_tval_h::tval_find_idx(c.as_ptr()) }
}

/// `tval_find_name(tval)`: the tval's name ("unknown" if there is none).
pub fn tval_find_name(tval: i32) -> &'static [u8] {
    // SAFETY: the result points into the static tval name table (or is a
    // string literal), never NULL.
    unsafe {
        std::ffi::CStr::from_ptr(crate::headers::obj_tval_h::tval_find_name(tval)).to_bytes()
    }
}

/// `lookup_sval(tval, name)`: the sval of the kind with this name, or -1.
pub fn lookup_sval(tval: i32, name: &str) -> i32 {
    lookup_sval_bytes(tval, name.as_bytes())
}

/// `lookup_sval(tval, name)` for a name that may not be UTF-8 (borg.txt
/// bytes).
pub fn lookup_sval_bytes(tval: i32, name: &[u8]) -> i32 {
    let c = CString::new(name).expect("no NUL in name");
    // SAFETY: c is a valid C string; lookup_sval only reads it and k_info.
    unsafe { crate::headers::obj_util_h::lookup_sval(tval, c.as_ptr()) }
}

/// A monster race (`struct monster_race`).
pub type MonsterRace = crate::headers::monster_h::monster_race;

/// `z_info->r_max`: the number of monster races.
pub fn r_max() -> usize {
    usize::from(z_info().r_max)
}

/// A copy of `r_info[r_idx]` (panics for `r_idx >= r_max`; see "Engine
/// tables": `cur_num`/`max_num` change while the game runs).
#[inline]
pub fn race(r_idx: usize) -> MonsterRace {
    assert!(r_idx < r_max(), "monster race {r_idx} out of range");
    // SAFETY: r_info is allocated with z_info->r_max entries when the game
    // data is loaded, before any Borg code runs, and lives for the game
    // (index checked); copied at once, no reference is kept.
    unsafe { *crate::headers::monster_h::r_info.add(r_idx) }
}

/// `r_info[r_idx].max_num`: how many of the race may still be born (0 for
/// a dead unique). It changes while the game runs (the knowledge table does
/// not hold it).
pub fn race_max_num(r_idx: usize) -> u8 {
    race(r_idx).max_num
}


/// Copy the fields of a monster.
///
/// SAFETY (caller): `m` points at a `struct monster` of the current level.
unsafe fn monster_view(m: *const crate::headers::monster_h::monster) -> crate::game_view::MonsterView {
    let m = &*m;
    use crate::headers::list_mon_timed_h::MON_TMD_SLOW;
    // Empty cave slots contribute no slow adjustment.
    let slow_level = if !cfg!(feature = "vanilla-angband") && !m.race.is_null()
        && m.m_timed[MON_TMD_SLOW as usize] != 0
    {
        crate::headers::mon_timed_h::monster_effect_level(m, MON_TMD_SLOW as i32)
    } else {
        0
    };
    crate::game_view::MonsterView {
        midx: crate::borg_types::MonIdx(m.midx),
        grid: m.grid,
        hp: m.hp,
        maxhp: m.maxhp,
        m_timed: m.m_timed,
        mspeed: m.mspeed,
        slow_level,
        ridx: (!m.race.is_null()).then(|| crate::borg_types::RaceIdx((*m.race).ridx as u16)),
        attr: m.attr,
        mimics: !m.mimicked_obj.is_null(),
    }
}

/// `square_monster(cave, loc(x, y))`, `None` for no monster (or a grid
/// out of bounds: `square_monster` checks it itself, with or without
/// NDEBUG).
pub fn square_monster(x: i32, y: i32) -> Option<crate::game_view::MonsterView> {
    // SAFETY: `cave` is the current level; square_monster returns NULL for
    // a grid out of bounds (its own check), else NULL or a live monster of
    // the level, whose race (if any) points into r_info.
    unsafe {
        let m = crate::headers::cave_h::square_monster(crate::headers::cave_h::cave, loc { x, y });
        (!m.is_null()).then(|| monster_view(m))
    }
}

/// `cave->monsters[m_idx]` (any slot, live or not).
pub fn cave_monster(midx: crate::borg_types::MonIdx) -> crate::game_view::MonsterView {
    let m_idx = midx.0;
    let max = i32::from(z_info().level_monster_max);
    assert!((0..max).contains(&m_idx), "monster index {m_idx} out of range");
    // SAFETY: `cave->monsters` has z_info->level_monster_max entries
    // (cave_new zeroes them); the index is checked; a slot's race is NULL
    // or a pointer into r_info.
    unsafe {
        let c = &*crate::headers::cave_h::cave;
        monster_view(c.monsters.add(m_idx as usize))
    }
}

// ---------------------------------------------------------------------------
// Player class magic (books and spells)

use core::ffi::CStr;

fn spell_by_index_ref(index: i32) -> &'static crate::headers::player_h::class_spell {
    // SAFETY: spell_by_index only reads the player's class data and
    // returns NULL or a pointer into it.
    let p = unsafe {
        crate::headers::player_spell_h::spell_by_index(crate::headers::player_h::player, index)
    };
    assert!(!p.is_null(), "spell_by_index: no such spell");
    // SAFETY: non-NULL pointer into the class data, which lives for the game.
    unsafe { &*p }
}

/// `all_letters_nohjkl[i]` (ui-menu.c): the menu letters without h/j/k/l
/// (49 bytes with the NUL; panics past it, where C would read out of bounds).
pub fn all_letters_nohjkl(i: i32) -> u8 {
    // SAFETY: a constant array defined in ui-menu.c, declared with its C
    // length (`[c_char; 49]`); nothing writes it.
    unsafe { crate::headers::ui_menu_h::all_letters_nohjkl[i as usize] as u8 }
}

/// `all_letters[i]` (ui-menu.c): the menu letters a-z, A-Z (53 bytes with
/// the NUL; panics past it, where C would read out of bounds).
/// C mirror; the respawn birth menu now uses `all_letters_nohjkl` (0123).
#[allow(dead_code)]
pub fn all_letters(i: usize) -> u8 {
    // SAFETY: a constant array defined in ui-menu.c, declared with its C
    // length (`[c_char; 53]`); nothing writes it.
    unsafe { crate::headers::ui_menu_h::all_letters[i] as u8 }
}

/// The game's generator as the Borg's `Draw` (Track O, O8). It holds no
/// state: each draw is the engine's `randint0`, from the generator as it
/// is at that moment (while the Borg thinks, its simple mode on the
/// Borg's seed; before that, and in a ^Z command, the game's own), so
/// every draw is the one the donor made, in the same order.
pub struct GameRng {
    _private: (),
}

impl GameRng {
    /// Made where a Borg entry starts (`borg.rs`) and by the ^Z commands.
    pub(crate) fn new() -> Self {
        GameRng { _private: () }
    }
}

impl crate::rng::Draw for GameRng {
    fn randint0(&mut self, m: u32) -> i32 {
        randint0(m)
    }
}

/// `randint0(m)` (z-rand.h): `(int32_t) Rand_div(m)` from the game RNG
/// (the Borg's own RNG while it thinks, see `borg::generate_keypress`).
/// Panics for `m > 0x10000000`, where `Rand_div` divides by zero (its
/// `assert` is compiled out).
pub fn randint0(m: u32) -> i32 {
    assert!(m <= 0x1000_0000, "randint0({m}): Rand_div would divide by zero");
    // SAFETY: plain call (m in Rand_div's domain, checked); the RNG state
    // is engine-thread global.
    unsafe { crate::headers::z_rand_h::Rand_div(m) as i32 }
}

/// `player->noscore`
pub fn player_noscore() -> u16 {
    player_ref().noscore
}

/// `player->noscore = v`
pub fn set_player_noscore(v: u16) {
    // SAFETY: `player` is allocated at startup; plain field store on the
    // engine thread, no reference to it is held across the call.
    unsafe { (*crate::headers::player_h::player).noscore = v }
}

/// `do_cmd_wiz_cure_all(NULL)` (cmd-wizard.c): heal the player fully
/// (shows messages: lends the state).
pub fn do_cmd_wiz_cure_all(st: &mut BorgState) {
    // SAFETY: the command argument is unused by this wizard command (the
    // C Borg passes NULL); it only changes the player on the engine thread.
    lend(st, || unsafe { crate::headers::cmds_h::do_cmd_wiz_cure_all(core::ptr::null_mut()) })
}

/// `option_set(name, val)` (option.c): returns whether the option exists.
pub fn option_set(game: &mut crate::game_view::LiveGame, name: &CStr, val: bool) -> bool {
    // SAFETY: option_set only reads the NUL-terminated name.
    let r = unsafe { crate::headers::option_h::option_set(name.as_ptr(), i32::from(val)) };
    // The option is one of the live game values (Track O, O7).
    *game = crate::game_view::LiveGame::reading(read_game_view);
    r
}

// ---------------------------------------------------------------------------
// Player class

// ---------------------------------------------------------------------------
// Files

/// An engine file (`ang_file *`) opened by someone else. It has no public
/// constructor: the only one is made by `ReadFile::getl` for one call,
/// from an open `ReadFile`.
#[derive(Clone, Copy)]
pub struct AngFile(*mut crate::headers::z_file_h::ang_file);

impl AngFile {
}

/// `file_getl(f, buf, len)`: read a line into `buf` (at most `len - 1`
/// bytes and a NUL; `\r`, `\n` and `\r\n` end a line, tabs become
/// spaces). Returns false at the end of the file.
pub fn file_getl(f: AngFile, buf: &mut [u8], len: usize) -> bool {
    assert!(len >= 1 && len <= buf.len());
    // SAFETY: f is open (an AngFile only comes from an open ReadFile, see
    // the type); file_getl writes at most `len` bytes into buf (len checked).
    unsafe { crate::headers::z_file_h::file_getl(f.0, buf.as_mut_ptr() as *mut c_char, len) }
}

// ---------------------------------------------------------------------------
// Flags, player flags and race resistances



/// `OF_SIZE`: bytes in an object flag set.
pub const OF_SIZE: usize = 5;

/// `player_flags(player, f)`: the player's race and class object flags.
pub fn player_flags() -> [u8; OF_SIZE] {
    let mut f = [0u8; OF_SIZE];
    // SAFETY: `player` lives for the game; player_flags writes exactly
    // OF_SIZE bytes into f (a copy of the race's flags, then unions).
    unsafe {
        crate::headers::player_h::player_flags(crate::headers::player_h::player, f.as_mut_ptr())
    };
    f
}

// ---------------------------------------------------------------------------
// Writable files, paths and the clock (borg-log.c)

/// How `file_open()` opens a file for writing.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum WriteMode {
    /// `MODE_WRITE`: create or truncate.
    Write,
    /// `MODE_APPEND`: create or append.
    Append,
}

/// An engine file opened for writing by `file_open()` (`ang_file *`). Not
/// `Copy`: `close()` consumes it. Dropping it without closing leaks it.
pub struct OpenFile(*mut crate::headers::z_file_h::ang_file);

/// `file_open(path, mode, FTYPE_TEXT)`; `None` where C gets NULL.
pub fn file_open(path: &[u8], mode: WriteMode) -> Option<OpenFile> {
    use crate::headers::z_file_h as z;
    let c = CString::new(path).expect("no NUL in path");
    let m = match mode {
        WriteMode::Write => z::MODE_WRITE,
        WriteMode::Append => z::MODE_APPEND,
    };
    // SAFETY: c is a valid C string for the call; the result is NULL or a
    // file the engine allocated.
    let f = unsafe { z::file_open(c.as_ptr(), m, z::FTYPE_TEXT) };
    (!f.is_null()).then_some(OpenFile(f))
}

impl OpenFile {
    /// `file_put(f, s)` (no NUL in `s`).
    pub fn put(&mut self, s: &[u8]) -> bool {
        let c = CString::new(s).expect("no NUL in file text");
        // SAFETY: self.0 is open (only close() ends it, by value); c is a
        // valid C string.
        unsafe { crate::headers::z_file_h::file_put(self.0, c.as_ptr()) }
    }

    /// `file_close(f)`.
    pub fn close(self) -> bool {
        // SAFETY: self.0 is open and is not used again (self is consumed).
        unsafe { crate::headers::z_file_h::file_close(self.0) }
    }
}

/// `path_build(buf, len, ANGBAND_DIR_ARCHIVE, leaf)`: the path (bytes up
/// to the NUL) as built in a buffer of `len` bytes.
pub fn path_build_archive(len: usize, leaf: &[u8]) -> Vec<u8> {
    // SAFETY: plain read of a pointer global set up at startup.
    path_build_in(unsafe { crate::headers::init_h::ANGBAND_DIR_ARCHIVE }, len, leaf)
}

/// `path_build(buf, len, ANGBAND_DIR_USER, leaf)`: the path (bytes up to
/// the NUL) as built in a buffer of `len` bytes.
pub fn path_build_user(len: usize, leaf: &[u8]) -> Vec<u8> {
    // SAFETY: plain read of a pointer global set up at startup.
    path_build_in(unsafe { crate::headers::init_h::ANGBAND_DIR_USER }, len, leaf)
}

/// `path_build(buf, len, dir, leaf)` for one of the `ANGBAND_DIR_*` globals.
fn path_build_in(dir: *mut c_char, len: usize, leaf: &[u8]) -> Vec<u8> {
    assert!(len >= 1);
    let leaf = CString::new(leaf).expect("no NUL in file name");
    let mut buf = vec![0u8; len];
    // SAFETY: buf has len bytes; dir is an `ANGBAND_DIR_*` C string set up
    // at startup (or NULL, which path_build accepts); leaf is a C string.
    unsafe {
        crate::headers::z_file_h::path_build(buf.as_mut_ptr() as *mut c_char, len, dir, leaf.as_ptr());
    }
    let n = buf.iter().position(|&b| b == 0).unwrap_or(len);
    buf.truncate(n);
    buf
}

/// An engine file opened for reading by `file_open(path, MODE_READ, -1)`
/// (`ang_file *`). Not `Copy`: `close()` consumes it. Dropping it without
/// closing leaks it.
pub struct ReadFile(*mut crate::headers::z_file_h::ang_file);

/// `file_open(path, MODE_READ, -1)`; `None` where C gets NULL.
pub fn file_open_read(path: &[u8]) -> Option<ReadFile> {
    use crate::headers::z_file_h as z;
    let c = CString::new(path).expect("no NUL in path");
    // SAFETY: c is a valid C string for the call; the file type is not
    // used for reading (C passes -1); the result is NULL or a file the
    // engine allocated.
    let f = unsafe { z::file_open(c.as_ptr(), z::MODE_READ, u32::MAX) };
    (!f.is_null()).then_some(ReadFile(f))
}

impl ReadFile {
    /// `file_getl(f, buf, len)`, as [`file_getl`].
    pub fn getl(&mut self, buf: &mut [u8], len: usize) -> bool {
        // AngFile contract: self.0 is open (only close() ends it, by value)
        // and the handle does not outlive this call.
        file_getl(AngFile(self.0), buf, len)
    }

    /// `file_close(f)`.
    pub fn close(self) -> bool {
        // SAFETY: self.0 is open and is not used again (self is consumed).
        unsafe { crate::headers::z_file_h::file_close(self.0) }
    }
}

/// `time(NULL)`.
pub fn time_now() -> i64 {
    // SAFETY: time() accepts a NULL out-pointer.
    unsafe { crate::headers::time_h::time(core::ptr::null_mut()) }
}

/// `strftime(buf, max, fmt, localtime(&t))`: the bytes written (empty
/// where strftime returns 0).
pub fn strftime_local(t: i64, max: usize, fmt: &CStr) -> Vec<u8> {
    let mut buf = vec![0u8; max];
    // SAFETY: localtime reads t and returns its static struct (or NULL,
    // checked); strftime writes at most max bytes into buf.
    let n = unsafe {
        let tm = crate::headers::time_h::localtime(&t);
        assert!(!tm.is_null(), "localtime failed");
        crate::headers::time_h::strftime(buf.as_mut_ptr() as *mut c_char, max, fmt.as_ptr(), tm)
    };
    buf.truncate(n);
    buf
}

/// `quit_fmt("%s", text)`: end the game with a message. Never returns.
pub fn quit(text: &[u8]) -> ! {
    let c = CString::new(text).expect("no NUL in message");
    // SAFETY: format string and argument are valid C strings.
    unsafe { crate::headers::z_form_h::quit_fmt(c"%s".as_ptr(), c.as_ptr()) }
    unreachable!("quit() returned")
}

/// `get_string(prompt, buf, len)`: let the player edit the NUL-terminated
/// text in `buf` (at most `len` bytes, NUL included). False on escape.
/// Waits for keys (lends the state).
pub fn get_string(st: &mut BorgState, prompt: &CStr, buf: &mut [u8], len: usize) -> bool {
    assert!(len >= 1 && len <= buf.len() && buf.contains(&0));
    // SAFETY: buf is NUL-terminated and has at least len bytes; get_string
    // writes at most len bytes.
    lend(st, || unsafe {
        crate::headers::game_input_h::get_string(
            prompt.as_ptr(),
            buf.as_mut_ptr() as *mut c_char,
            len,
        )
    })
}

// ---------------------------------------------------------------------------
// Player summary, timed effects, objects (borg-log.c)

/// The bytes of a C string from the game data ("" for NULL, as `strnfmt`
/// prints it).
fn c_bytes(p: *const c_char) -> &'static [u8] {
    if p.is_null() {
        return b"";
    }
    // SAFETY: non-NULL C strings passed here are game data (names) that
    // live for the game.
    unsafe { CStr::from_ptr(p).to_bytes() }
}

/// The bytes of a C char array up to its NUL.
fn c_array_bytes(a: &[c_char]) -> Vec<u8> {
    a.iter().take_while(|&&c| c != 0).map(|&c| c as u8).collect()
}

/// The player fields that the death log and map dump print.
#[derive(Clone, Debug)]
pub struct PlayerSummary {
    /// `player->full_name`
    pub full_name: Vec<u8>,
    /// `player->race->name` (NULL reads as "", as in `strnfmt`)
    pub race_name: &'static [u8],
    /// `player->class->name`
    pub class_name: &'static [u8],
    pub lev: i16,
    pub max_lev: i16,
    pub max_exp: i32,
    pub max_depth: i16,
    pub au: i32,
    pub depth: i16,
    /// `player->died_from`
    pub died_from: Vec<u8>,
    pub word_recall: i16,
}

/// Read the player's summary fields.
pub fn player_summary() -> PlayerSummary {
    let p = player_ref();
    // SAFETY: race and class point into the static race/class lists (set
    // at birth, live for the game).
    let (race, class) = unsafe { ((*p.race).name, (*p.class).name) };
    PlayerSummary {
        full_name: c_array_bytes(&p.full_name),
        race_name: c_bytes(race),
        class_name: c_bytes(class),
        lev: p.lev,
        max_lev: p.max_lev,
        max_exp: p.max_exp,
        max_depth: p.max_depth,
        au: p.au,
        depth: p.depth,
        died_from: c_array_bytes(&p.died_from),
        word_recall: p.word_recall,
    }
}

/// `player_of_has(player, flag)`: an object flag on the player.
pub fn player_of_has(flag: u32) -> bool {
    // C: `of_has(p->state.flags, flag)`, i.e. `flag_has` on OF_SIZE bytes.
    check_flag_has(player_ref().state.flags.len(), flag as i32);
    // SAFETY: reads the player's state only; the flag is FLAG_END or inside
    // the OF_SIZE-byte array (checked above).
    unsafe {
        crate::headers::player_util_h::player_of_has(crate::headers::player_h::player, flag as i32)
    }
}

/// The game turn (`turn`).
pub fn game_turn() -> i32 {
    // SAFETY: plain global, engine thread.
    unsafe { crate::headers::game_world_h::turn }
}

/// `object_desc(buf, 80, obj, mode, player)` (bytes up to the NUL).
fn object_desc80(obj: *const crate::headers::object_h::object, mode: u32) -> Vec<u8> {
    let mut buf = [0u8; 80];
    // SAFETY: obj is NULL or a live object of the player or a store
    // (callers); object_desc writes at most 80 bytes, NUL included.
    unsafe {
        crate::headers::obj_desc_h::object_desc(
            buf.as_mut_ptr() as *mut c_char,
            buf.len(),
            obj,
            mode,
            crate::headers::player_h::player,
        );
    }
    let n = buf.iter().position(|&b| b == 0).unwrap_or(buf.len());
    buf[..n].to_vec()
}

/// `player->body.count`: the number of equipment slots.
pub fn body_count() -> u16 {
    player_ref().body.count
}

/// `object_desc()` of `player->body.slots[i].obj` (NULL: "(nothing)").
pub fn equip_desc(i: usize, mode: u32) -> Vec<u8> {
    let body = &player_ref().body;
    assert!(i < usize::from(body.count), "equipment slot out of range");
    // SAFETY: slots has body.count entries (checked).
    let obj = unsafe { (*body.slots.add(i)).obj };
    object_desc80(obj, mode)
}

/// `object_desc()` of `player->upkeep->quiver[i]` (i < quiver_size).
pub fn quiver_desc(i: usize, mode: u32) -> Vec<u8> {
    assert!(i < usize::from(z_info().quiver_size), "quiver slot out of range");
    // SAFETY: the quiver is allocated with z_info->quiver_size entries
    // with the player's upkeep.
    let obj = unsafe { *(*player_ref().upkeep).quiver.add(i) };
    object_desc80(obj, mode)
}

/// `store_stock_list(&stores[store], list, z_info->store_inven_max)`, then
/// `object_desc()` of each list entry, in order.
pub fn store_stock_descs(store: usize, mode: u32) -> Vec<Vec<u8>> {
    let n = usize::from(z_info().store_inven_max);
    assert!(store < usize::from(z_info().store_max), "store index out of range");
    let mut list: Vec<*mut crate::headers::object_h::object> = vec![core::ptr::null_mut(); n];
    // SAFETY: stores has store_max entries (checked); list has room for
    // the n entries store_stock_list fills.
    unsafe {
        crate::headers::store_h::store_stock_list(
            crate::headers::store_h::stores.add(store),
            list.as_mut_ptr(),
            n as i32,
        );
    }
    list.iter().map(|&o| object_desc80(o, mode)).collect()
}

// ---------------------------------------------------------------------------
// Store stock (borg-store.c)

/// An object in a store's stock (an entry of `store_stock_list`). Bound
/// to the borrow of the state's `access` token (see "Engine object
/// handles"): the stock only changes while the game runs.
#[derive(Clone, Copy)]
pub struct StoreObject<'a>(*const crate::headers::object_h::object, PhantomData<&'a Access>);

/// `store_stock_list(&stores[store], list, z_info->store_inven_max)`: the
/// entries before the first NULL, in order.
pub fn store_stock(access: &Access, store: usize) -> Vec<StoreObject<'_>> {
    check_access(access);
    let n = usize::from(z_info().store_inven_max);
    assert!(store < usize::from(z_info().store_max), "store index out of range");
    let mut list: Vec<*mut crate::headers::object_h::object> = vec![core::ptr::null_mut(); n];
    // SAFETY: stores has store_max entries (checked); list has room for
    // the n entries store_stock_list fills.
    unsafe {
        crate::headers::store_h::store_stock_list(
            crate::headers::store_h::stores.add(store),
            list.as_mut_ptr(),
            n as i32,
        );
    }
    list.iter().take_while(|o| !o.is_null()).map(|&o| StoreObject(o, PhantomData)).collect()
}

fn native_sale_quote(obj: *const crate::headers::object_h::object, shop: usize, quantity: i32) -> i32 {
    assert!(shop < usize::from(z_info().store_max));
    assert!(quantity >= 1);
    // SAFETY: callers hold a live object handle and validated quantity; the
    // public store offer includes native owner caps and Black Market rules.
    unsafe { crate::headers::store_h::store_sale_quote(crate::headers::store_h::stores.add(shop), obj, quantity) }
}

impl StoreObject<'_> {

    /// The native shop quote for one copy, as displayed to the player.
    /// This is not the historical Borg's optimistic price approximation.
    pub fn purchase_quote(self, store: usize) -> i32 {
        self.check_value_qty(1);
        assert!(store < usize::from(z_info().store_max), "store index out of range");
        // SAFETY: the handle borrows a live stock object; stores has the
        // checked number of entries. price_item reads the object/player
        // and returns the same public quote the store UI uses; no callbacks.
        unsafe { crate::headers::store_h::price_item(crate::headers::store_h::stores.add(store), self.0, false, 1) }
    }

    /// Native capacity for this offered stack; no inventory mutation.
    pub fn carry_capacity(self) -> i32 {
        // SAFETY: both player and borrowed object are live; query is read-only.
        unsafe { crate::headers::obj_gear_h::inven_carry_num(crate::headers::player_h::player, self.0) }
    }

    pub fn quiver_stack_room(self) -> i32 {
        // SAFETY: live object/player; counts native compatible quiver room only.
        unsafe { crate::headers::obj_gear_h::inven_quiver_stack_room(crate::headers::player_h::player, self.0) }
    }

    pub fn merge_capacity(self) -> i32 {
        // SAFETY: live object/player; native helper only counts existing room.
        unsafe { crate::headers::obj_gear_h::inven_merge_num(crate::headers::player_h::player, self.0) }
    }

    pub fn sale_quote(self, shop: usize, quantity: i32) -> i32 {
        // SAFETY: this handle borrows a live store stock object.
        assert!(quantity > 0 && quantity <= unsafe { i32::from((*self.0).number) });
        native_sale_quote(self.0, shop, quantity)
    }

    /// `object_desc(buf, 120, obj, mode, player)` (bytes up to the NUL).
    pub fn desc120(self, mode: u32) -> Vec<u8> {
        let mut buf = [0u8; 120];
        // SAFETY: self is a live store object (see the type); object_desc
        // writes at most 120 bytes, NUL included.
        unsafe {
            crate::headers::obj_desc_h::object_desc(
                buf.as_mut_ptr() as *mut c_char,
                buf.len(),
                self.0,
                mode,
                crate::headers::player_h::player,
            );
        }
        let n = buf.iter().position(|&b| b == 0).unwrap_or(buf.len());
        buf[..n].to_vec()
    }

    /// `tval_can_have_charges(obj)`
    pub fn can_have_charges(self) -> bool {
        // SAFETY: self is a live store object; the call only reads it.
        unsafe { crate::headers::obj_tval_h::tval_can_have_charges(self.0) }
    }

    /// C computes `value * qty`, `pval * qty` and divides by
    /// `obj->number` in plain `int` (obj-power.c): panics outside the domain
    /// where that is defined for any item value. The Borg only prices one
    /// item (`qty` 1) of a ware, which always has `number >= 1`.
    fn check_value_qty(self, qty: i32) {
        assert!((0..=1).contains(&qty), "object value of {qty} items: C's value * qty may overflow");
        // SAFETY: self is a live store object (lifetime-bound handle); a
        // plain field read.
        let number = unsafe { (*self.0).number };
        assert!(number > 0, "object value of an empty stack: C divides by obj->number");
    }

    /// `object_value_real(obj, qty)`; `qty` 0 or 1 (see `check_value_qty`).
    pub fn value_real(self, qty: i32) -> i32 {
        self.check_value_qty(qty);
        // SAFETY: self is a live store object; the call only reads it; qty
        // and number are in the domain checked above.
        unsafe { crate::headers::obj_power_h::object_value_real(self.0, qty) }
    }

    /// `object_value(obj, qty)`; `qty` 0 or 1 (see `check_value_qty`).
    pub fn value(self, qty: i32) -> i32 {
        self.check_value_qty(qty);
        // SAFETY: self is a live store object; the call only reads it; qty
        // and number are in the domain checked above.
        unsafe { crate::headers::obj_power_h::object_value(self.0, qty) }
    }
}

/// `stores[store].owner->max_cost`
pub fn store_owner_max_cost(store: usize) -> i32 {
    assert!(store < usize::from(z_info().store_max), "store index out of range");
    // SAFETY: stores has store_max entries (checked), each with an owner
    // set when the stores are created.
    unsafe {
        let owner = (*crate::headers::store_h::stores.add(store)).owner;
        assert!(!owner.is_null(), "store without owner");
        (*owner).max_cost
    }
}

/// `z_info->store_max`: the number of stores.
pub fn store_max() -> u16 {
    z_info().store_max
}

/// `f_info[stores[store].feat].name` (bytes up to the NUL).
fn read_store_feat_name(store: usize) -> Vec<u8> {
    assert!(store < usize::from(z_info().store_max), "store index out of range");
    // SAFETY: stores has store_max entries (checked); each store's feature
    // is a valid f_info index whose name is a NUL-terminated string set
    // when the game data is loaded.
    unsafe {
        let feat = (*crate::headers::store_h::stores.add(store)).feat;
        assert!(
            (0..crate::headers::cave_h::FEAT_MAX as i32).contains(&feat),
            "feature out of range"
        );
        let name = (*crate::headers::cave_h::f_info.add(feat as usize)).name;
        assert!(!name.is_null(), "feature without a name");
        std::ffi::CStr::from_ptr(name).to_bytes().to_vec()
    }
}

// ---------------------------------------------------------------------------
// Map and messages (borg-log.c)

/// `square_monster(cave, loc(x, y))->midx`, or `None` for no monster.
pub fn square_monster_midx(x: i32, y: i32) -> Option<crate::borg_types::MonIdx> {
    // SAFETY: `cave` is the current level; square_monster checks the
    // bounds itself (NULL outside); the result is NULL or a live monster.
    unsafe {
        let m = crate::headers::cave_h::square_monster(crate::headers::cave_h::cave, loc { x, y });
        (!m.is_null()).then(|| crate::borg_types::MonIdx((*m).midx))
    }
}

/// `f_info[feat].d_char`.
pub fn feat_d_char(feat: usize) -> wchar_t {
    assert!(feat < crate::headers::cave_h::FEAT_MAX as usize, "feature index out of range");
    // SAFETY: f_info is allocated with FEAT_MAX entries when the game data
    // is loaded and lives for the game (index checked).
    unsafe { (*crate::headers::cave_h::f_info.add(feat)).d_char }
}

/// `messages_num()`
pub fn messages_num() -> u16 {
    // SAFETY: plain call.
    unsafe { crate::headers::message_h::messages_num() }
}

/// `message_str(age)` (bytes up to the NUL; "" for no such message).
pub fn message_str(age: u16) -> Vec<u8> {
    // SAFETY: message_str returns a string owned by the message list (or
    // a literal); it is copied out at once.
    unsafe { c_bytes(crate::headers::message_h::message_str(age)).to_vec() }
}

// ---------------------------------------------------------------------------
// More terminal output (borg-log.c)

/// `Term_putstr(x, y, n, a, s)` (no NUL in `s`).
pub fn term_putstr(x: i32, y: i32, n: i32, a: i32, s: &[u8]) {
    let c = CString::new(s).expect("no NUL in term text");
    // SAFETY: c is a valid C string for the call.
    unsafe {
        crate::headers::ui_term_h::Term_putstr(x, y, n, a, c.as_ptr());
    }
}

/// `Term_putch(x, y, a, c)`.
pub fn term_putch(x: i32, y: i32, a: i32, c: wchar_t) {
    // SAFETY: plain call on the active term; the engine checks the
    // position (`Term_gotoxy`).
    unsafe {
        crate::headers::ui_term_h::Term_putch(x, y, a, c);
    }
}

/// `Term_clear()`.
pub fn term_clear() {
    // SAFETY: plain call on the active term.
    unsafe {
        crate::headers::ui_term_h::Term_clear();
    }
}

/// `prt(s, row, col)` (no NUL in `s`).
pub fn prt(s: &[u8], row: i32, col: i32) {
    let c = CString::new(s).expect("no NUL in term text");
    // SAFETY: c is a valid C string for the call.
    unsafe { crate::headers::ui_output_h::prt(c.as_ptr(), row, col) }
}

// ---------------------------------------------------------------------------
// Carried objects (borg-inventory.c)

/// A game object the player carries (pack, equipment or quiver) that has
/// a kind. Opaque: the pointer stays on the FFI side (`engine`). Bound to
/// the borrow of the state's `access` token (see "Engine object handles").
#[derive(Clone, Copy)]
pub struct CarriedObject<'a>(*const crate::headers::object_h::object, PhantomData<&'a Access>);

impl CarriedObject<'_> {
    fn shops_refuse_as_worthless(self) -> bool {
        extern "C" {
            fn tval_has_variable_power(obj: *const object) -> bool;
        }
        // SAFETY: the handle supplies a live, nonempty object.
        let value = unsafe { crate::headers::obj_power_h::object_value(self.0, 1) };
        if value > 0 {
            return false;
        }
        use crate::headers::list_options_h::OPT_birth_no_selling;
        // SAFETY: the engine function only reads the carried object.
        let unknown_variable_power = player_ref().opts.opt[OPT_birth_no_selling as usize]
            && unsafe { tval_has_variable_power(self.0) }
            && !GameObject::from(self).runes_known();
        !unknown_variable_power
    }

    pub fn sale_quote(self, shop: usize, quantity: i32) -> i32 {
        // SAFETY: handle is a live carried object; reading number cannot re-enter.
        assert!(quantity > 0 && quantity <= unsafe { i32::from((*self.0).number) });
        native_sale_quote(self.0, shop, quantity)
    }


    /// `obj && obj->kind`
    /// (`access` is checked by the caller, before it reads the slot.)
    fn with_kind<'a>(_access: &'a Access, obj: *const crate::headers::object_h::object) -> Option<CarriedObject<'a>> {
        if obj.is_null() {
            return None;
        }
        // SAFETY: a non-NULL slot of the player's pack, body or quiver
        // points at a live object.
        let kind = unsafe { (*obj).kind };
        (!kind.is_null()).then_some(CarriedObject(obj, PhantomData))
    }
}

/// `player->upkeep->inven[i]` (i < pack_size), if it is an object with a
/// kind.
pub fn inven_object(access: &Access, i: usize) -> Option<CarriedObject<'_>> {
    check_access(access);
    assert!(i < usize::from(z_info().pack_size), "pack slot out of range");
    // SAFETY: inven is allocated with pack_size + 1 entries with the
    // player's upkeep (index checked).
    CarriedObject::with_kind(access, unsafe { *(*player_ref().upkeep).inven.add(i) })
}

/// `player->body.slots[i].obj` (i < body.count), if it is an object with a
/// kind.
pub fn equip_object(access: &Access, i: usize) -> Option<CarriedObject<'_>> {
    check_access(access);
    let body = &player_ref().body;
    assert!(i < usize::from(body.count), "equipment slot out of range");
    // SAFETY: slots has body.count entries (checked).
    CarriedObject::with_kind(access, unsafe { (*body.slots.add(i)).obj })
}

/// `player->upkeep->quiver[i]` (i < quiver_size), if it is an object with
/// a kind.
pub fn quiver_object(access: &Access, i: usize) -> Option<CarriedObject<'_>> {
    check_access(access);
    assert!(i < usize::from(z_info().quiver_size), "quiver slot out of range");
    // SAFETY: the quiver is allocated with z_info->quiver_size entries
    // with the player's upkeep (index checked).
    CarriedObject::with_kind(access, unsafe { *(*player_ref().upkeep).quiver.add(i) })
}

/// `object_desc(buf, 256, obj, ODESC_FULL, player)` (bytes up to the NUL).
pub fn object_desc_full(obj: CarriedObject<'_>) -> Vec<u8> {
    let mut buf = [0u8; 256];
    // SAFETY: obj is a live carried object (its lifetime keeps it from
    // crossing a call that runs the game); object_desc writes at most
    // 256 bytes, NUL included.
    unsafe {
        crate::headers::obj_desc_h::object_desc(
            buf.as_mut_ptr() as *mut c_char,
            buf.len(),
            obj.0,
            crate::headers::obj_desc_h::ODESC_FULL,
            crate::headers::player_h::player,
        );
    }
    let n = buf.iter().position(|&b| b == 0).unwrap_or(buf.len());
    buf[..n].to_vec()
}

/// Process-local opaque learning task, stable while the native object lives.
/// A freed address can be reused and alias a still-unresolved task. It is not a
/// generation identity and must not be persisted across save/load.
/// No STORE/SPOIL flag and no hidden sval or generation level is exposed.
pub fn object_learning_key(obj: CarriedObject<'_>) -> Vec<u8> {
    // Ownership identity is opaque: it conveys no hidden kind or rune.
    // Unlike combat descriptions it is stable while this object learns runes.
    (obj.0 as usize).to_ne_bytes().to_vec()
}
/// Fixture-only bridge to the production learning key. Never linked into
/// a normal Borg. The caller supplies a live native object.
#[cfg(feature = "test-town-review")]
#[no_mangle]
pub unsafe extern "C" fn borg_rs_test_learning_identity(obj: *const crate::headers::object_h::object) -> u64 {
    assert!(!obj.is_null());
    object_learning_key(CarriedObject(obj, PhantomData)).into_iter()
        .fold(1469598103934665603u64, |hash, b| (hash ^ u64::from(b)).wrapping_mul(1099511628211))
}

// Danger (borg-danger.c): cave squares, game tables and monster blows

/// `square_in_bounds(cave, loc(x, y))` on the current level.
pub fn square_in_bounds(x: i32, y: i32) -> bool {
    // SAFETY: `cave` is the current level, valid while the game runs; the
    // function only compares the grid with the level's size.
    unsafe { headers::cave_h::square_in_bounds(headers::cave_h::cave, loc { x, y }) }
}

/// `square_isvault(cave, loc(x, y))` on the current level. Panics if the
/// grid is out of bounds (the engine's own `assert` is compiled out in the
/// release build, so C would read outside the level).
pub fn square_isvault(x: i32, y: i32) -> bool {
    assert!(square_in_bounds(x, y), "grid out of bounds");
    // SAFETY: `cave` is the current level, valid while the game runs; the
    // grid is in bounds (checked above).
    unsafe { headers::cave_h::square_isvault(headers::cave_h::cave, loc { x, y }) }
}

/// `square_isglow(cave, loc(x, y))` on the current level. Panics if the
/// grid is out of bounds (as `square_isvault`).
pub fn square_isglow(x: i32, y: i32) -> bool {
    assert!(square_in_bounds(x, y), "grid out of bounds");
    // SAFETY: `cave` is the current level, valid while the game runs; the
    // grid is in bounds (checked above).
    unsafe { headers::cave_h::square_isglow(headers::cave_h::cave, loc { x, y }) }
}

/// `square_islit(cave, loc(x, y))` on the current level. Panics if the
/// grid is out of bounds (as `square_isglow`).
pub fn square_islit(x: i32, y: i32) -> bool {
    assert!(square_in_bounds(x, y), "grid out of bounds");
    // SAFETY: `cave` is the current level, valid while the game runs; the
    // grid is in bounds (checked above).
    unsafe { headers::cave_h::square_islit(headers::cave_h::cave, loc { x, y }) }
}

/// `feat_is_trap_holding(feat)` (cave.c): can the terrain feature hold a
/// trap?
/// C mirror; the visible-trap exploration case was removed from the
/// dark-flow scan (0127).
#[allow(dead_code)]
pub fn feat_is_trap_holding(feat: i32) -> bool {
    assert!((0..crate::headers::cave_h::FEAT_MAX as i32).contains(&feat), "feature out of range");
    // SAFETY: plain call; reads `f_info[feat]` (index checked above).
    unsafe { headers::cave_h::feat_is_trap_holding(feat) }
}

/// The game's static facts (Track O, O7), copied once from the engine's
/// tables for the knowledge table (`knowledge::load`).
fn read_knowledge() -> crate::knowledge::Knowledge {
    // SAFETY: z_info is allocated by init_angband() before any Borg code
    // runs (`enter` checks it) and is never freed while the game runs; the
    // direction and other tables are constant tables of the engine; the
    // curse list has curse_max entries, loaded at startup and kept for the
    // game, and a non-NULL curse name is a C string kept for the game.
    // Copied at once.
    unsafe {
        crate::knowledge::Knowledge {
            z: *headers::init_h::z_info,
            ddx: headers::cave_h::ddx,
            ddy: headers::cave_h::ddy,
            ddd: headers::cave_h::ddd,
            ddx_ddd: headers::cave_h::ddx_ddd,
            ddy_ddd: headers::cave_h::ddy_ddd,
            races: (0..r_max()).map(read_race).collect(),
            kinds: (0..k_max()).map(read_kind).collect(),
            base_max_stack: kb_info().iter().map(|b| b.max_stack).collect(),
            adj_dex_safe: headers::player_calcs_h::adj_dex_safe,
            adj_str_hold: headers::player_calcs_h::adj_str_hold,
            adj_str_blow: headers::player_calcs_h::adj_str_blow,
            extract_energy: headers::game_world_h::extract_energy,
            // generate.c declares it without `const`; nothing writes it.
            angle_to_grid: *(&raw const headers::generate_h::get_angle_to_grid),
            food_levels: py_food_levels(),
            slays: (0..usize::from(z_info().slay_max)).map(slay_race_flag_multiplier).collect(),
            brands: (0..usize::from(z_info().brand_max)).map(brand_resist_vuln_multiplier).collect(),
            curse_names: (0..usize::from(z_info().curse_max))
                .map(|i| {
                    let name = (*crate::headers::obj_curse_h::curses.add(i)).name;
                    (!name.is_null()).then(|| CStr::from_ptr(name).to_bytes().to_vec())
                })
                .collect(),
            feat_shop: (0..crate::headers::cave_h::FEAT_MAX as i32).map(|f| headers::cave_h::feat_is_shop(f)).collect(),
            feat_shopnum: (0..crate::headers::cave_h::FEAT_MAX as usize).map(|f| (*crate::headers::cave_h::f_info.add(f)).shopnum).collect(),
            store_feat_names: (0..usize::from(z_info().store_max)).map(read_store_feat_name).collect(),
            player_races: read_player_races(),
            classes: read_classes(),
        }
    }
}

/// Collects a NULL-terminated engine list (`next` links) whose entries
/// carry their own index, into a vector indexed by it.
fn by_index<T, U>(mut p: *const T, next: impl Fn(&T) -> *const T, read: impl Fn(&T) -> (u32, U)) -> Vec<U> {
    let mut out: Vec<(u32, U)> = Vec::new();
    while !p.is_null() {
        // SAFETY: the callers pass lists loaded at startup that live for
        // the game, linked through `next` and terminated by NULL.
        let e = unsafe { &*p };
        out.push(read(e));
        p = next(e);
    }
    out.sort_by_key(|(i, _)| *i);
    assert!(out.iter().enumerate().all(|(n, (i, _))| *i as usize == n), "list indices are not 0..n");
    out.into_iter().map(|(_, u)| u).collect()
}

/// The player races (`races`, see `knowledge::PlayerRace`).
fn read_player_races() -> Vec<crate::knowledge::PlayerRace> {
    // SAFETY: plain read of the list head, loaded at startup.
    let head = unsafe { crate::headers::player_h::races };
    by_index(head, |r| r.next, |r| {
        (r.ridx, crate::knowledge::PlayerRace {
            ridx: crate::borg_types::PlayerRaceIdx(r.ridx),
            r_adj: r.r_adj,
            r_skills: r.r_skills,
            infra: r.infra,
            res_level: r.el_info.iter().map(|e| e.res_level).collect(),
        })
    })
}

/// The player classes (`classes`, see `knowledge::PlayerClass`).
fn read_classes() -> Vec<crate::knowledge::PlayerClass> {
    // SAFETY: plain read of the list head, loaded at startup.
    let head = unsafe { crate::headers::player_h::classes };
    by_index(head, |c| c.next, |c| {
        let m = &c.magic;
        // SAFETY: `books` has `num_books` entries and each book's `spells`
        // has `num_spells` entries, loaded from class.txt for the game;
        // names are C strings, realms point into the realm list and
        // effects form NULL-terminated lists, all kept for the game.
        let books = (0..m.num_books.max(0) as usize)
            .map(|b| unsafe {
                let b = &*m.books.add(b);
                crate::knowledge::ClassBook {
                    tval: b.tval,
                    sval: b.sval,
                    dungeon: b.dungeon,
                    num_spells: b.num_spells,
                    spells: (0..b.num_spells.max(0) as usize)
                        .map(|s| {
                            let s = &*b.spells.add(s);
                            let mut effects = Vec::new();
                            let mut e = s.effect;
                            while !e.is_null() {
                                effects.push((*e).index);
                                e = (*e).next;
                            }
                            crate::knowledge::ClassSpell {
                                name: CStr::from_ptr(s.name).to_bytes().to_vec(),
                                sidx: crate::borg_types::SpellIdx(s.sidx),
                                bidx: crate::borg_types::BookIdx(s.bidx),
                                slevel: s.slevel,
                                smana: s.smana,
                                sfail: s.sfail,
                                realm_stat: (!s.realm.is_null()).then(|| (*s.realm).stat),
                                effects,
                                effect_list: read_effect_list(s.effect),
                            }
                        })
                        .collect(),
                }
            })
            .collect();
        (c.cidx, crate::knowledge::PlayerClass {
            cidx: crate::borg_types::ClassIdx(c.cidx),
            name: c_bytes(c.name).to_vec(),
            c_adj: c.c_adj,
            c_skills: c.c_skills,
            x_skills: c.x_skills,
            max_attacks: c.max_attacks,
            min_weight: c.min_weight,
            att_multiply: c.att_multiply,
            spell_first: m.spell_first,
            spell_weight: m.spell_weight,
            total_spells: m.total_spells,
            books,
        })
    })
}

/// What the game data fixes of `k_info[kidx]` (see `knowledge::Kind`).
fn read_kind(kidx: usize) -> crate::knowledge::Kind {
    let k = kind(kidx);
    // SAFETY: a non-NULL kind base points into kb_info, which (with its
    // names) lives for the game; a non-NULL name is a C string kept for
    // the game.
    let base = (!k.base.is_null()).then(|| unsafe { &*k.base });
    crate::knowledge::Kind {
        kidx: crate::borg_types::KindIdx(k.kidx as u16),
        tval: k.tval,
        sval: k.sval,
        dd: k.dd,
        ds: k.ds,
        cost: k.cost,
        d_attr: k.d_attr,
        d_char: k.d_char,
        flags: k.flags,
        kind_flags: k.kind_flags,
        name: (!k.name.is_null()).then(|| unsafe { CStr::from_ptr(k.name) }.to_owned()),
        base_name: base.map(|b| c_bytes(b.name).to_vec()),
        base_max_stack: base.map(|b| b.max_stack),
        has_flavor: !k.flavor.is_null(),
        is_book: tval_is_book_k(kidx),
        effects: kind_effects(kidx),
        effect_list: read_effect_list(k.effect),
        pval_average: kind_value_average(k.pval),
        charge_average: kind_value_average(k.charge),
        recharge_average: kind_recharge_average(kidx),
    }
}

/// Apply the same fallback pluralization as the engine's monster messages.
fn plural_monster_name(name: &CStr) -> Vec<u8> {
    extern "C" {
        fn plural_aux(name: *mut c_char, max: usize);
    }
    let mut buffer = [0u8; 80];
    let name = name.to_bytes();
    let len = name.len().min(buffer.len() - 1);
    buffer[..len].copy_from_slice(&name[..len]);
    // SAFETY: the buffer is mutable, NUL-terminated, and sized as declared.
    unsafe { plural_aux(buffer.as_mut_ptr().cast(), buffer.len()) };
    CStr::from_bytes_until_nul(&buffer).expect("engine plural is terminated").to_bytes().to_vec()
}

/// What the game data fixes of `r_info[r_idx]` (see `knowledge::Race`).
fn read_race(r_idx: usize) -> crate::knowledge::Race {
    let r = race(r_idx);
    let text = |p: *mut core::ffi::c_char| {
        // SAFETY: a non-NULL string of a race is a C string allocated when
        // the game data is loaded and kept for the game.
        (!p.is_null()).then(|| unsafe { CStr::from_ptr(p) })
    };
    // SAFETY: a non-NULL base points into rb_info, loaded with the game
    // data and kept for the game.
    let base_name = (!r.base.is_null()).then(|| unsafe { (*r.base).name }).and_then(text);
    let blows = (!r.blow.is_null()).then(|| {
        (0..usize::from(z_info().mon_blows_max))
            .map(|k| {
                // SAFETY: a race's blow array has z_info->mon_blows_max
                // entries, allocated when the game data is loaded and kept
                // for the game; a non-NULL effect points into the blow
                // effect list, kept for the game.
                let b = unsafe { &*r.blow.add(k) };
                let effect_name = (!b.effect.is_null()).then(|| unsafe { (*b.effect).name }).and_then(text);
                crate::knowledge::RaceBlow {
                    has_method: !b.method.is_null(),
                    has_effect: !b.effect.is_null(),
                    effect_name: effect_name.map(CStr::to_owned),
                    dice: b.dice.dice,
                    sides: b.dice.sides,
                }
            })
            .collect()
    });
    crate::knowledge::Race {
        ridx: crate::borg_types::RaceIdx(r.ridx as u16),
        name: text(r.name).map(CStr::to_owned),
        plural: text(r.plural).map(|p| p.to_bytes().to_vec()),
        generated_plural: if !cfg!(feature = "vanilla-angband") && r.plural.is_null() {
            text(r.name).map(plural_monster_name)
        } else {
            None
        },
        base_name: base_name.map(|n| n.to_bytes().to_vec()),
        ac: r.ac,
        sleep: r.sleep,
        speed: r.speed,
        light: r.light,
        freq_innate: r.freq_innate,
        freq_spell: r.freq_spell,
        spell_power: r.spell_power,
        flags: r.flags,
        spell_flags: r.spell_flags,
        level: r.level,
        rarity: r.rarity,
        d_attr: r.d_attr,
        d_char: r.d_char,
        has_friends: !r.friends.is_null() || !r.friends_base.is_null(),
        blows,
    }
}

/// The game's constants as `lib/gamedata/constants.txt` sets them, for
/// engine-free tests (`knowledge::for_tests`): only the values the Borg
/// reads; the rest are zero.
#[cfg(test)]
pub(crate) fn constants_for_tests() -> headers::init_h::angband_constants {
    // SAFETY: a plain C struct of integers and one pointer; all-zero bytes
    // are a valid value of each (the pointer is NULL and never read here).
    let mut z: headers::init_h::angband_constants = unsafe { core::mem::zeroed() };
    z.pack_size = 23;
    z.quiver_size = 10;
    z.quiver_slot_size = 40;
    z.thrown_quiver_mult = 5;
    z.store_inven_max = 24;
    z.max_sight = 20;
    z.max_range = 20;
    z.fuel_torch = 5000;
    z.fuel_lamp = 15000;
    // constants.txt's world section
    z.max_depth = 128;
    z.day_length = 10000;
    z.dungeon_hgt = 66;
    z.dungeon_wid = 198;
    z.town_hgt = 22;
    z.town_wid = 66;
    z.feeling_total = 100;
    z.feeling_need = 10;
    z.stair_skip = 1;
    z.move_energy = 100;
    z
}

// ---------------------------------------------------------------------------
// Game objects and object tables (borg-item-analyze.c)

use crate::headers::object_h::{element_info, object, object_kind};

/// A live game object (`const struct object *`): a carried object, a
/// store ware, or the player's knowledge of one (`obj->known`). Opaque:
/// the pointer stays on the FFI side. Made only from a `CarriedObject` or
/// a `StoreObject` (or as their `known`), with the same lifetime (see
/// "Engine object handles").
#[derive(Clone, Copy)]
pub struct GameObject<'a>(*const object, PhantomData<&'a Access>);

impl<'a> From<StoreObject<'a>> for GameObject<'a> {
    fn from(o: StoreObject<'a>) -> Self {
        GameObject(o.0, PhantomData)
    }
}

impl<'a> From<CarriedObject<'a>> for GameObject<'a> {
    fn from(o: CarriedObject<'a>) -> Self {
        GameObject(o.0, PhantomData)
    }
}

impl<'a> GameObject<'a> {

    fn obj(&self) -> &object {
        // SAFETY: the handle was made from a live object (a CarriedObject
        // or StoreObject, or its `known`), and its lifetime keeps it from
        // crossing an engine call that runs the game (the only place
        // objects are freed). The reference is only used for the field
        // read at hand, never across an engine call.
        unsafe { &*self.0 }
    }

    /// The object's kind (panics where C would dereference NULL). Private:
    /// the reference into k_info (which the engine writes, L5) is only used
    /// for one field read, never across an engine call.
    fn kind(&self) -> &object_kind {
        let k = self.obj().kind;
        assert!(!k.is_null(), "object without a kind");
        // SAFETY: non-NULL kinds point into k_info, which lives for the game.
        unsafe { &*k }
    }

    /// `obj->kind != NULL`
    pub fn has_kind(self) -> bool {
        !self.obj().kind.is_null()
    }
    /// `obj->number`
    pub fn number(self) -> u8 {
        self.obj().number
    }
    /// `obj->tval`
    pub fn tval(self) -> u8 {
        self.obj().tval
    }
    /// `obj->sval`
    pub fn sval(self) -> u8 {
        self.obj().sval
    }
    /// `obj->pval`
    pub fn pval(self) -> i16 {
        self.obj().pval
    }
    /// `obj->timeout`
    pub fn timeout(self) -> i16 {
        self.obj().timeout
    }
    /// `obj->ac`
    pub fn ac(self) -> i16 {
        self.obj().ac
    }
    /// `obj->dd`
    pub fn dd(self) -> u8 {
        self.obj().dd
    }
    /// `obj->ds`
    pub fn ds(self) -> u8 {
        self.obj().ds
    }
    /// `obj->to_h`
    pub fn to_h(self) -> i16 {
        self.obj().to_h
    }
    /// `obj->to_d`
    pub fn to_d(self) -> i16 {
        self.obj().to_d
    }
    /// `obj->to_a`
    pub fn to_a(self) -> i16 {
        self.obj().to_a
    }
    /// `obj->modifiers`
    pub fn modifiers(self) -> [i16; 16] {
        self.obj().modifiers
    }
    /// `obj->el_info`
    pub fn el_info(self) -> [element_info; 25] {
        self.obj().el_info
    }

    /// `obj->known`, if not NULL.
    pub fn known(self) -> Option<GameObject<'a>> {
        let k = self.obj().known;
        (!k.is_null()).then_some(GameObject(k, PhantomData))
    }

    /// `object_fully_known(obj)`
    pub fn fully_known(self) -> bool {
        // SAFETY: reads the live object (and its known version) only.
        unsafe { crate::headers::obj_knowledge_h::object_fully_known(self.0) }
    }
    /// `object_runes_known(obj)`
    pub fn runes_known(self) -> bool {
        // SAFETY: reads the live object (and its known version) only.
        unsafe { crate::headers::obj_knowledge_h::object_runes_known(self.0) }
    }
    /// `object_flavor_is_aware(obj)` (the object must have a kind).
    pub fn flavor_is_aware(self) -> bool {
        // SAFETY: reads the object's kind only.
        unsafe { crate::headers::obj_knowledge_h::object_flavor_is_aware(self.0) }
    }
    /// `object_flags_known(obj, flags)`
    pub fn flags_known(self) -> [u8; OF_SIZE] {
        let mut f = [0u8; OF_SIZE];
        // SAFETY: reads the live object (C dereferences `obj->known`, as
        // here); writes exactly OF_SIZE bytes into f.
        unsafe { crate::headers::obj_util_h::object_flags_known(self.0, f.as_mut_ptr()) };
        f
    }
    /// `object_weight_one(obj)`
    pub fn weight_one(self) -> i16 {
        // SAFETY: reads the live object and the curse table only.
        unsafe { crate::headers::obj_util_h::object_weight_one(self.0) }
    }

    /// `obj->kind->kidx`
    pub fn kind_kidx(self) -> u32 {
        self.kind().kidx
    }
    /// `obj->kind->level`
    pub fn kind_level(self) -> i32 {
        self.kind().level
    }
    /// `obj->kind->cost`
    pub fn kind_cost(self) -> i32 {
        self.kind().cost
    }
    /// `randcalc(obj->kind->time, 0, MINIMISE)` (draws no random numbers).
    pub fn kind_time_min(self) -> i32 {
        let t = self.kind().time;
        // SAFETY: pure arithmetic on a copied value; MINIMISE uses no RNG.
        unsafe { crate::headers::z_rand_h::randcalc(t, 0, crate::headers::z_rand_h::MINIMISE) }
    }

    /// `obj->curses[0 .. curse_max].power`, or `None` for NULL `curses`.
    pub fn curse_powers(self) -> Option<Vec<i32>> {
        let p = self.obj().curses;
        if p.is_null() {
            return None;
        }
        let n = usize::from(z_info().curse_max);
        // SAFETY: a non-NULL curses array has z_info->curse_max entries.
        let c = unsafe { std::slice::from_raw_parts(p, n) };
        Some(c.iter().map(|c| c.power).collect())
    }
    /// `obj->slays[0 .. slay_max]`, or `None` for NULL `slays`.
    pub fn slays(self) -> Option<Vec<bool>> {
        let p = self.obj().slays;
        if p.is_null() {
            return None;
        }
        let n = usize::from(z_info().slay_max);
        // SAFETY: a non-NULL slays array has z_info->slay_max entries.
        Some(unsafe { std::slice::from_raw_parts(p, n) }.to_vec())
    }
    /// `obj->brands[0 .. brand_max]`, or `None` for NULL `brands`.
    pub fn brands(self) -> Option<Vec<bool>> {
        let p = self.obj().brands;
        if p.is_null() {
            return None;
        }
        let n = usize::from(z_info().brand_max);
        // SAFETY: a non-NULL brands array has z_info->brand_max entries.
        Some(unsafe { std::slice::from_raw_parts(p, n) }.to_vec())
    }
    /// `obj->activation->index`, or `None` for no activation.
    pub fn activation_index(self) -> Option<i32> {
        let a = self.obj().activation;
        // SAFETY: a non-NULL activation points into the activation list,
        // which lives for the game.
        (!a.is_null()).then(|| unsafe { (*a).index })
    }
    /// `obj->artifact->aidx`, or `None` for no artifact.
    pub fn artifact_aidx(self) -> Option<u32> {
        let a = self.obj().artifact;
        // SAFETY: a non-NULL artifact points into a_info (lives for the game).
        (!a.is_null()).then(|| unsafe { (*a).aidx })
    }
    /// `obj->ego->eidx`, or `None` for no ego.
    pub fn ego_eidx(self) -> Option<u32> {
        let e = self.obj().ego;
        // SAFETY: a non-NULL ego points into e_info (lives for the game).
        (!e.is_null()).then(|| unsafe { (*e).eidx })
    }
}

/// An artifact (`struct artifact`).
pub type Artifact = crate::headers::object_h::artifact;

/// A copy of `a_info[aidx]` (panics for `aidx >= a_max`; see "Engine
/// tables": randart generation rewrites the table).
pub fn artifact(aidx: usize) -> Artifact {
    assert!(aidx < usize::from(z_info().a_max), "artifact {aidx} out of range");
    // SAFETY: a_info is allocated with z_info->a_max entries when the game
    // data is loaded, before any Borg code runs, and lives for the game
    // (index checked); copied at once, no reference is kept.
    unsafe { *crate::headers::object_h::a_info.add(aidx) }
}

/// An ego item type (`struct ego_item`).
pub type EgoItem = crate::headers::object_h::ego_item;

/// A copy of `e_info[eidx]` (panics for `eidx >= e_max`; see "Engine
/// tables": `everseen` changes while the game runs).
pub fn ego(eidx: usize) -> EgoItem {
    assert!(eidx < usize::from(z_info().e_max), "ego item {eidx} out of range");
    // SAFETY: e_info is allocated with z_info->e_max entries when the game
    // data is loaded, before any Borg code runs, and lives for the game
    // (index checked); copied at once, no reference is kept.
    unsafe { *crate::headers::object_h::e_info.add(eidx) }
}

/// `(slays[i].race_flag, slays[i].multiplier)` (i < slay_max).
pub fn slay_race_flag_multiplier(i: usize) -> (i32, i32) {
    assert!(i < usize::from(z_info().slay_max), "slay index out of range");
    // SAFETY: slays has z_info->slay_max entries (index checked), loaded at
    // startup and kept for the game.
    let s = unsafe { &*crate::headers::obj_slays_h::slays.add(i) };
    (s.race_flag, s.multiplier)
}

/// `(brands[i].resist_flag, brands[i].vuln_flag, brands[i].multiplier)`
/// (i < brand_max).
pub fn brand_resist_vuln_multiplier(i: usize) -> (i32, i32, i32) {
    assert!(i < usize::from(z_info().brand_max), "brand index out of range");
    // SAFETY: brands has z_info->brand_max entries (index checked), loaded
    // at startup and kept for the game.
    let b = unsafe { &*crate::headers::obj_slays_h::brands.add(i) };
    (b.resist_flag, b.vuln_flag, b.multiplier)
}

/// `lookup_obj_property(OBJ_PROPERTY_FLAG, flag)->power`, or `None` where
/// the lookup gives NULL.
pub fn obj_flag_power(flag: i32) -> Option<i32> {
    // SAFETY: the property list is loaded at startup; the result is NULL
    // or an entry of it.
    unsafe {
        let p = crate::headers::obj_properties_h::lookup_obj_property(
            crate::headers::obj_properties_h::OBJ_PROPERTY_FLAG as i32,
            flag,
        );
        (!p.is_null()).then(|| (*p).power)
    }
}


/// The effects of `k_info[kind]` as `(index, subtype)`, in list order
/// (following `next` until NULL).
pub fn kind_effects(kind: usize) -> Vec<(u16, i32)> {
    let mut out = Vec::new();
    let mut e = self::kind(kind).effect;
    while !e.is_null() {
        // SAFETY: effects form a NULL-terminated list loaded at startup.
        unsafe {
            out.push(((*e).index, (*e).subtype));
            e = (*e).next;
        }
    }
    out
}

/// Mean loaded kind values for an explicitly hypothetical catalogue item.
pub fn kind_value_average(value: crate::headers::z_rand_h::random_value) -> i32 {
    // SAFETY: pure arithmetic; AVERAGE does not roll RNG.
    unsafe { crate::headers::z_rand_h::randcalc(value, 0, crate::headers::z_rand_h::AVERAGE) }
}

/// Loaded rod cooldown, evaluated without drawing random numbers.
pub fn kind_recharge_average(kind: usize) -> i32 {
    // SAFETY: kind data lives for the game; AVERAGE draws no RNG values.
    unsafe { crate::headers::z_rand_h::randcalc(self::kind(kind).time, 0, crate::headers::z_rand_h::AVERAGE) }
}

/// An effect list with what the game data fixes of its dice (see
/// `knowledge::EffectEntry`).
fn read_effect_list(mut e: *const crate::headers::object_h::effect) -> Vec<crate::knowledge::EffectEntry> {
    use crate::knowledge::{Dice, RandomValue};
    let mut out = Vec::new();
    while !e.is_null() {
        // SAFETY: effects form a NULL-terminated list loaded at startup and
        // kept for the game; a non-NULL `dice` is a `dice_t` (layout in
        // z_dice_h) owned by the effect.
        unsafe {
            let d = (*e).dice;
            let dice = if d.is_null() {
                Dice::None
            } else if (*d).ex_b || (*d).ex_x || (*d).ex_y || (*d).ex_m {
                Dice::Expression
            } else {
                // dice_random_value copies b, x, y and m when no part is
                // an expression (z-dice.c).
                Dice::Fixed(RandomValue { base: (*d).b, dice: (*d).x, sides: (*d).y, m_bonus: (*d).m })
            };
            out.push(crate::knowledge::EffectEntry { index: crate::borg_types::EffectIdx((*e).index), subtype: (*e).subtype, other: (*e).other, dice });
            e = (*e).next;
        }
    }
    out
}

/// `dice_random_value(dice, &v)` for each effect of a list whose dice have
/// an expression, in list order.
fn live_dice(mut e: *const crate::headers::object_h::effect) -> Vec<crate::knowledge::RandomValue> {
    let mut out = Vec::new();
    while !e.is_null() {
        // SAFETY: as in read_effect_list; dice_random_value evaluates the
        // bound expressions, which read the player and draw no random
        // numbers, and writes `v`.
        unsafe {
            let d = (*e).dice;
            if !d.is_null() && ((*d).ex_b || (*d).ex_x || (*d).ex_y || (*d).ex_m) {
                let mut v = crate::headers::z_rand_h::random_value { base: 0, dice: 0, sides: 0, m_bonus: 0 };
                crate::headers::z_dice_h::dice_random_value(d, &mut v);
                out.push(crate::knowledge::RandomValue { base: v.base, dice: v.dice, sides: v.sides, m_bonus: v.m_bonus });
            }
            e = (*e).next;
        }
    }
    out
}

// ---------------------------------------------------------------------------
// Floor objects and object kinds (borg-flow-take.c)

/// `tval_is_book_k(&k_info[kidx])`.
pub fn tval_is_book_k(kidx: usize) -> bool {
    let k = kind_ptr(kidx);
    // SAFETY: k points into k_info (index checked by kind_ptr); the callee only
    // reads the kind's tval.
    unsafe { crate::headers::obj_tval_h::tval_is_book_k(k) }
}

/// An object lying on the floor of the current level (an entry of a
/// grid's object pile). Opaque: the pointer stays on the FFI side
/// (`engine`). The pile only changes while the game runs; the handle is
/// bound to the borrow of the state's `access` token (see "Engine object
/// handles").
#[derive(Clone, Copy)]
pub struct FloorObject<'a>(*mut crate::headers::object_h::object, PhantomData<&'a Access>);

impl FloorObject<'_> {
    /// A copy of `*obj->kind` (a floor object always has a kind; it points
    /// into `k_info`, which the engine writes at run time: L5).
    pub fn kind(self) -> ObjectKind {
        // SAFETY: a live floor object; its kind points into k_info, which
        // lives for the game (checked non-NULL); copied at once.
        unsafe {
            let k = (*self.0).kind;
            assert!(!k.is_null(), "floor object without a kind");
            *k
        }
    }

    /// `object_fully_known(obj)`.
    pub fn fully_known(self) -> bool {
        // SAFETY: a live floor object; the callee only reads it.
        unsafe { crate::headers::obj_knowledge_h::object_fully_known(self.0) }
    }

    /// `(obj->to_a, obj->to_h, obj->to_d)`.
    pub fn to_ahd(self) -> (i16, i16, i16) {
        // SAFETY: a live floor object (plain field reads).
        unsafe { ((*self.0).to_a, (*self.0).to_h, (*self.0).to_d) }
    }

    /// `quark_str(obj->note)` when the object has a note (`obj->note`
    /// non-zero), as bytes.
    pub fn note(self) -> Option<&'static [u8]> {
        // SAFETY: a live floor object; a non-zero quark is a valid index
        // into the quark table. Quark strings are never written or freed
        // while the game runs (the table only grows; a string keeps its
        // address), so a `'static` slice is sound.
        unsafe {
            let q = (*self.0).note;
            (q != 0).then(|| c_bytes(crate::headers::z_quark_h::quark_str(q)))
        }
    }

}

/// `borg_get_top_object(cave, loc(x, y))` (borg-flow-take.c): the first
/// object of the grid's pile that is neither ignored by the player
/// (`known->notice & OBJ_NOTICE_IGNORE`) nor of an ignored kind, or `None`.
/// An out-of-bounds grid has no pile (`square_object` checks it).
pub fn top_floor_object(access: &Access, x: i32, y: i32) -> Option<FloorObject<'_>> {
    check_access(access);
    let o = top_floor_object_ptr(x, y);
    (!o.is_null()).then_some(FloorObject(o, PhantomData))
}

/// The object `top_floor_object` finds, or NULL.
fn top_floor_object_ptr(x: i32, y: i32) -> *mut object {
    use crate::headers::object_h::OBJ_NOTICE_IGNORE;
    // SAFETY: `cave` is the current level, valid while the game runs;
    // square_object returns NULL for a grid out of bounds (its own check,
    // kept with NDEBUG), else the head of the grid's pile (or NULL). Each
    // object of a pile is live and has a kind, and its `next` and `known`
    // pointers are NULL or live objects.
    unsafe {
        let mut o = headers::cave_h::square_object(headers::cave_h::cave, loc { x, y });
        while !o.is_null() {
            let ignored_known = !(*o).known.is_null()
                && i32::from((*(*o).known).notice) & OBJ_NOTICE_IGNORE as i32 != 0;
            if !(ignored_known || (*(*o).kind).ignore != 0) {
                break;
            }
            o = (*o).next;
        }
        o
    }
}

/// The engine's answer to a question about a live object (see
/// `game_view::Objects`): the reader of `GameView::objects`. Panics where
/// the engine accessors did (a slot or store out of range, a quantity
/// beyond the stack, a question the object's place has no answer to).
fn read_object(at: crate::game_view::ObjectAt, query: crate::game_view::ObjectQuery) -> Option<crate::game_view::ObjectAnswer> {
    read_checked("object", || read_object_now(at, query))
}

/// The answer, read now (see `read_object`).
fn read_object_now(at: crate::game_view::ObjectAt, query: crate::game_view::ObjectQuery) -> Option<crate::game_view::ObjectAnswer> {
    use crate::game_view::{ObjectAnswer::*, ObjectAt, ObjectQuery as Q};
    // The reader runs inside a Borg entry (a record's reader is used only
    // by the state that holds it); the handles live in this function.
    // SAFETY: engine thread only (see `enter`); the root state exists
    // while an entry runs, and only its `access` field is borrowed, which
    // nothing writes.
    let access: &Access = unsafe { &*core::ptr::addr_of!((*(*root()).state).access) };
    match at {
        ObjectAt::Ware(shop, slot) => store_stock(access, shop).get(slot).map(|o| match query {
            Q::CarryCapacity => Number(o.carry_capacity()),
            Q::QuiverStackRoom => Number(o.quiver_stack_room()),
            Q::MergeCapacity => Number(o.merge_capacity()),
            Q::SaleQuote { shop, quantity } => Number(o.sale_quote(shop.ix(), quantity)),
            Q::PurchaseQuote => Number(o.purchase_quote(shop)),
            Q::LearningKey => panic!("borg-rs: a ware has no learning key"),
            Q::WorthlessSale => panic!("borg-rs: a ware is not a carried object"),
        }),
        ObjectAt::Pack(_) | ObjectAt::Equip(_) | ObjectAt::Quiver(_) => {
            let o = match at {
                ObjectAt::Pack(i) => inven_object(access, i),
                ObjectAt::Equip(i) => equip_object(access, i),
                ObjectAt::Quiver(i) => quiver_object(access, i),
                ObjectAt::Ware(..) => unreachable!(),
            };
            o.map(|o| match query {
                Q::SaleQuote { shop, quantity } => Number(o.sale_quote(shop.ix(), quantity)),
                Q::WorthlessSale => Number(i32::from(o.shops_refuse_as_worthless())),
                Q::LearningKey => Key(object_learning_key(o)),
                q => panic!("borg-rs: {q:?} is asked of wares only"),
            })
        }
    }
}

/// What the Borg reads of the grid at `(x, y)` of the current level (see
/// `game_view::Square`): the reader of `GameView::squares`.
fn read_square(x: i32, y: i32) -> crate::game_view::Square {
    read_checked("square", || read_square_now(x, y))
}

/// The square, read now (see `read_square`).
fn read_square_now(x: i32, y: i32) -> crate::game_view::Square {
    let grid = loc { x, y };
    // SAFETY: `cave` is the current level (the reader is only supplied
    // while there is one), valid while the game runs; the accessors read
    // an in-bounds grid (checked).
    let flags = square_in_bounds(x, y).then(|| unsafe {
        let c = headers::cave_h::cave;
        crate::game_view::SquareFlags {
            vault: headers::cave_h::square_isvault(c, grid),
            no_teleport: headers::cave_h::square_isno_teleport(c, grid),
            glow: headers::cave_h::square_isglow(c, grid),
            lit: headers::cave_h::square_islit(c, grid),
            feat: (*headers::cave_h::square(c, grid)).feat,
            shopnum: headers::cave_h::square_shopnum(c, grid),
        }
    });
    let o = top_floor_object_ptr(x, y);
    // SAFETY: a live floor object (plain field reads).
    let floor = (!o.is_null()).then(|| unsafe {
        crate::game_view::FloorTop { pval: (*o).pval, has_known: !(*o).known.is_null() }
    });
    crate::game_view::Square { flags, floor }
}


/// A read of the game view (`read_game_view`, `read_square`,
/// `read_object`). Track O's rule 1 lets a read move only if it has no
/// effect; with the `track-o-read-check` feature (a diagnostic build, never
/// shipped), each read is checked: it may not draw from the generator (it
/// runs in the simple mode on a sentinel value, which any draw changes) and
/// may not change the player, its upkeep, timed effects or gear, the
/// level and the player's memory of it (squares, objects, monsters), the
/// stores and their stock, the game turn, the message log, the screen or
/// the save file (`game_fingerprint`). A read that does is reported on
/// standard error (`readcheck EFFECT`); the count of reads of each kind is
/// reported at every power of two (`readcheck ok`).
#[cfg(feature = "track-o-read-check")]
fn read_checked<T>(what: &'static str, read: impl FnOnce() -> T) -> T {
    use std::cell::RefCell;
    thread_local!(static COUNTS: RefCell<std::collections::HashMap<&'static str, u64>> = RefCell::default());
    const SENTINEL: u32 = 0x5eed_0b0e;
    let n = COUNTS.with(|c| {
        let mut c = c.borrow_mut();
        let n = c.entry(what).or_insert(0);
        *n += 1;
        *n
    });
    // The level is hashed for the first 64 reads of each kind and every
    // 64th after (a read of the whole map costs as much as thousands of
    // reads): each kind is one code path, checked many times a game.
    let level = n <= 64 || n.is_multiple_of(64);
    let before = game_fingerprint(level);
    let (quick, value) = rand_state();
    set_rand_state(true, SENTINEL);
    let r = read();
    let drew = rand_state().1 != SENTINEL;
    set_rand_state(quick, value);
    let changed = game_fingerprint(level) != before;
    if drew || changed {
        eprintln!("readcheck EFFECT {what} drew={drew} changed={changed}");
    }
    if n.is_power_of_two() {
        eprintln!("readcheck ok {what} {n}");
    }
    r
}

#[cfg(not(feature = "track-o-read-check"))]
#[inline(always)]
fn read_checked<T>(_what: &'static str, read: impl FnOnce() -> T) -> T {
    read()
}

/// A hash of the game state a read could change (see `read_checked`).
///
/// It follows the pointers a read could write behind (O16, #412): the
/// objects of the gear, the stores' stock (and the player's knowledge of
/// each), the level's objects, monsters, squares (with their flags) and
/// heat maps, for the level and the player's memory of it (`level`, which
/// `read_checked` asks for on a sample of the reads). It also hashes
/// what a read could only show: the message log (its length and newest
/// message) and the main term's screen, cursor and key queue. The game's
/// other generator, `Rand_simple`, keeps its seed in a function-local
/// static the check cannot read; its only caller is `file_get_savefile`,
/// reached only by `savefile_save`, so the check hashes the save file's
/// size and modification time instead: a read that saved would change them.
#[cfg(feature = "track-o-read-check")]
fn game_fingerprint(level: bool) -> u64 {
    use crate::headers::object_h::{curse_data, object};
    use std::collections::hash_map::DefaultHasher;
    use std::hash::Hasher;
    fn bytes<T>(h: &mut DefaultHasher, p: *const T, n: usize) {
        if !p.is_null() {
            // SAFETY: a diagnostic read of `n` live values of type T (see
            // the callers); padding is hashed as it is.
            h.write(unsafe { std::slice::from_raw_parts(p as *const u8, n * core::mem::size_of::<T>()) });
        }
    }
    // SAFETY (the helpers below): the pointers are the engine's, each NULL
    // or live while the game runs, with the sizes the engine allocates.
    unsafe fn one_object(h: &mut DefaultHasher, o: *const object, z: &crate::headers::init_h::angband_constants) {
        if o.is_null() {
            return;
        }
        bytes(h, o, 1);
        bytes(h, (*o).brands, usize::from(z.brand_max));
        bytes(h, (*o).slays, usize::from(z.slay_max));
        bytes(h, (*o).curses as *const curse_data, usize::from(z.curse_max));
    }
    unsafe fn object(h: &mut DefaultHasher, o: *const object, z: &crate::headers::init_h::angband_constants) {
        if !o.is_null() {
            one_object(h, o, z);
            one_object(h, (*o).known, z);
        }
    }
    unsafe fn list(h: &mut DefaultHasher, mut o: *const object, z: &crate::headers::init_h::angband_constants) {
        while !o.is_null() {
            object(h, o, z);
            o = (*o).next;
        }
    }
    unsafe fn chunk(h: &mut DefaultHasher, c: *const headers::cave_h::chunk, z: &crate::headers::init_h::angband_constants) {
        if c.is_null() {
            return;
        }
        bytes(h, c, 1);
        let (height, width) = (usize::try_from((*c).height).unwrap_or(0), usize::try_from((*c).width).unwrap_or(0));
        for y in 0..height {
            if !(*c).squares.is_null() {
                let row = *(*c).squares.add(y);
                bytes(h, row, width);
                for x in 0..width {
                    if !row.is_null() {
                        bytes(h, (*row.add(x)).info, SQUARE_SIZE);
                    }
                }
            }
            for map in [(*c).noise.grids, (*c).scent.grids] {
                if !map.is_null() {
                    bytes(h, *map.add(y), width);
                }
            }
        }
        if !(*c).objects.is_null() {
            for i in 0..usize::from((*c).obj_max) {
                object(h, *(*c).objects.add(i), z);
            }
        }
        bytes(h, (*c).monsters, usize::from((*c).mon_max));
    }
    let mut h = DefaultHasher::new();
    // SAFETY: the engine's globals, each NULL or live while the game runs;
    // `timed` has TMD_MAX entries, `stores` has `store_max`, the term's
    // rows have its width.
    unsafe {
        let zi = headers::init_h::z_info;
        let p = crate::headers::player_h::player;
        bytes(&mut h, p, 1);
        if !p.is_null() {
            bytes(&mut h, (*p).upkeep, 1);
            bytes(&mut h, (*p).timed, crate::headers::player_timed_h::TMD_MAX as usize);
        }
        bytes(&mut h, headers::cave_h::cave, 1);
        if !zi.is_null() {
            let z = &*zi;
            if !p.is_null() {
                list(&mut h, (*p).gear, z);
            }
            if level {
                if !p.is_null() {
                    chunk(&mut h, (*p).cave, z);
                }
                chunk(&mut h, headers::cave_h::cave, z);
            }
            let stores = crate::headers::store_h::stores;
            bytes(&mut h, stores, usize::from(z.store_max));
            if !stores.is_null() {
                for i in 0..usize::from(z.store_max) {
                    let s = stores.add(i);
                    list(&mut h, (*s).stock, z);
                    list(&mut h, (*s).stock_k, z);
                }
            }
        }
        h.write_i32(crate::headers::game_world_h::turn);
        // What a read could only show: the messages and the screen.
        let n = crate::headers::message_h::messages_num();
        h.write_u16(n);
        if n > 0 {
            let m = crate::headers::message_h::message_str(0);
            if !m.is_null() {
                h.write(std::ffi::CStr::from_ptr(m).to_bytes());
            }
        }
        let t = crate::headers::ui_term_h::Term;
        if !t.is_null() {
            bytes(&mut h, t, 1);
            let scr = (*t).scr;
            if !scr.is_null() {
                bytes(&mut h, scr, 1);
                let (wid, hgt) = (usize::try_from((*t).wid).unwrap_or(0), usize::try_from((*t).hgt).unwrap_or(0));
                for y in 0..hgt {
                    if !(*scr).a.is_null() {
                        bytes(&mut h, *(*scr).a.add(y), wid);
                    }
                    if !(*scr).c.is_null() {
                        bytes(&mut h, *(*scr).c.add(y), wid);
                    }
                }
            }
        }
        // `Rand_simple`'s only use: a save, which rewrites the save file.
        let path = std::ffi::CStr::from_ptr(std::ptr::addr_of!(crate::headers::ui_game_h::savefile).cast::<core::ffi::c_char>());
        if let Ok(meta) = std::fs::metadata(path.to_string_lossy().as_ref()) {
            h.write_u64(meta.len());
            if let Ok(t) = meta.modified() {
                h.write_u128(t.duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0));
            }
        }
    }
    h.finish()
}

// ---------------------------------------------------------------------------
// Borg start-up (borg-init.c)

/// `do_cmd_redraw()`: redraw the whole screen (signals events: lends the
/// state).
/// The game's screen as the Borg's `Screen` (Track O, O7): each request is
/// the engine call the donor made at that point.
pub struct GameScreen {
    _private: (),
}

impl GameScreen {
    /// Made where a Borg entry starts (`borg.rs`).
    pub(crate) fn new() -> Self {
        GameScreen { _private: () }
    }
}

impl crate::screen::Screen for GameScreen {
    fn delay(&mut self, msec: i32) {
        term_xtra(TERM_XTRA_DELAY, msec);
    }
    fn redraw(&mut self, st: &mut BorgState) {
        do_cmd_redraw(st);
    }
}

pub fn do_cmd_redraw(st: &mut BorgState) {
    // SAFETY: plain call on the engine thread.
    lend(st, || unsafe { crate::headers::ui_command_h::do_cmd_redraw() })
}

/// `event_signal(type)` (a message flush can wait for a key: lends the
/// state).
pub fn event_signal(st: &mut BorgState, kind: game_event_type) {
    check_event(kind);
    // SAFETY: plain call; handlers get no data, as in C; the type indexes
    // the handler table (checked).
    lend(st, || unsafe { crate::headers::game_event_h::event_signal(kind) })
}

/// `screensaver` (option.c).
pub fn screensaver() -> bool {
    // SAFETY: plain read of a bool global on the engine thread.
    unsafe { crate::headers::option_h::screensaver }
}

/// `(tile_width, tile_height)` (ui-term.c).
pub fn tile_size() -> (u8, u8) {
    // SAFETY: plain reads of two byte globals on the engine thread.
    unsafe { (crate::headers::ui_term_h::tile_width, crate::headers::ui_term_h::tile_height) }
}

/// `player->upkeep->redraw |= flags`.
pub fn player_redraw_add(flags: u32) {
    // SAFETY: `player` and its upkeep are allocated at startup and live for
    // the game; single-threaded write.
    unsafe { (*(*crate::headers::player_h::player).upkeep).redraw |= flags }
}

/// `player->opts.hitpoint_warn = v`.
pub fn set_player_hitpoint_warn(v: u8) {
    // SAFETY: `player` is allocated at startup; single-threaded write.
    unsafe { (*crate::headers::player_h::player).opts.hitpoint_warn = v }
}

/// `ITYPE_MAX` (obj-ignore.h): the number of ignore types.
pub const ITYPE_MAX: usize = crate::headers::obj_ignore_h::ITYPE_MAX as usize;

/// `k_info[kind].ignore = v`.
pub fn set_kind_ignore(kind: usize, v: u8) {
    assert!(kind < usize::from(z_info().k_max));
    // SAFETY: k_info has z_info->k_max entries (checked); single-threaded
    // write of a byte field.
    unsafe { (*crate::headers::object_h::k_info.add(kind)).ignore = v }
}

/// `ignore_level[0 .. ITYPE_MAX]` (obj-ignore.c).
pub fn ignore_level() -> [u8; ITYPE_MAX] {
    // SAFETY: ignore_level is a static array of ITYPE_MAX bytes, declared
    // with its C length in the header (so the read stays inside the
    // static); plain copy on the engine thread.
    unsafe { *core::ptr::addr_of!(crate::headers::obj_ignore_h::ignore_level) }
}

/// `ignore_level[i] = levels[i]` for all ignore types.
pub fn set_ignore_level(levels: &[u8; ITYPE_MAX]) {
    // SAFETY: as ignore_level(); single-threaded write.
    unsafe { *core::ptr::addr_of_mut!(crate::headers::obj_ignore_h::ignore_level) = *levels }
}

/// `ego_ignore_types[ego][0 .. ITYPE_MAX]` (obj-ignore.c).
pub fn ego_ignore_types(ego: usize) -> [bool; ITYPE_MAX] {
    assert!(ego < usize::from(z_info().e_max));
    // SAFETY: ego_ignore_types has z_info->e_max rows (checked) of
    // ITYPE_MAX bools each, allocated by ignore_init() at startup.
    unsafe {
        *(*crate::headers::obj_ignore_h::ego_ignore_types.add(ego) as *const [bool; ITYPE_MAX])
    }
}

/// `ego_ignore_types[ego][i] = types[i]` for all ignore types.
pub fn set_ego_ignore_types(ego: usize, types: &[bool; ITYPE_MAX]) {
    assert!(ego < usize::from(z_info().e_max));
    // SAFETY: as ego_ignore_types(); single-threaded write.
    unsafe {
        *(*crate::headers::obj_ignore_h::ego_ignore_types.add(ego) as *mut [bool; ITYPE_MAX]) =
            *types;
    }
}

/// `ignore_birth_init()` (obj-ignore.c): reset the ignore settings.
pub fn ignore_birth_init() {
    // SAFETY: plain call on the engine thread.
    unsafe { crate::headers::obj_ignore_h::ignore_birth_init() }
}

// ---------------------------------------------------------------------------
// The Borg's ^Z command interface (borg-commands.c). The calls that can
// wait for a key (`get_com`, `get_com_ex`, `get_quantity`, `menu_select`,
// `target_set_interactive`, `screen_save`/`screen_load` (message flush),
// `project` (display events)) lend the caller's state (see `enter`).

/// `player->grid`
pub fn player_grid() -> loc {
    player_ref().grid
}

/// `player->opts.lazymove_delay`
pub fn player_lazymove_delay() -> u8 {
    player_ref().opts.lazymove_delay
}

/// `player->opts.lazymove_delay = v`
pub fn set_player_lazymove_delay(v: u8) {
    // SAFETY: `player` is allocated at startup; single-threaded write.
    unsafe { (*crate::headers::player_h::player).opts.lazymove_delay = v }
}

/// `player->opts.delay_factor = v`
pub fn set_player_delay_factor(v: u8) {
    // SAFETY: `player` is allocated at startup; single-threaded write.
    unsafe { (*crate::headers::player_h::player).opts.delay_factor = v }
}

/// `Term_save()`
pub fn term_save() {
    // SAFETY: plain call on the active term.
    unsafe {
        crate::headers::ui_term_h::Term_save();
    }
}

/// `Term_load()`
pub fn term_load() {
    // SAFETY: plain call on the active term (with no saved screen it
    // loads a blank one).
    unsafe {
        crate::headers::ui_term_h::Term_load();
    }
}

/// `Term_flush()`: discard pending keypresses.
pub fn term_flush() {
    // SAFETY: plain call on the active term.
    unsafe {
        crate::headers::ui_term_h::Term_flush();
    }
}

/// `target_okay()`
pub fn target_okay() -> bool {
    // SAFETY: plain call; reads the target and the current level.
    unsafe { crate::headers::target_h::target_okay() }
}

/// `target_get(&grid)`
pub fn target_get() -> loc {
    let mut l = loc { x: 0, y: 0 };
    // SAFETY: out-pointer to a local.
    unsafe { crate::headers::target_h::target_get(&mut l) };
    l
}

/// `get_com(prompt, &cmd)`: the result and the key as the C `char`
/// (byte). Waits for a key (lends the state).
pub fn get_com(st: &mut BorgState, prompt: &CStr) -> (bool, u8) {
    let mut cmd: c_char = 0;
    // SAFETY: valid prompt and out-pointer to a local.
    let r = lend(st, || unsafe { crate::headers::game_input_h::get_com(prompt.as_ptr(), &mut cmd) });
    (r, cmd as u8)
}

/// `get_com_ex(prompt, &ke)`; the event itself is dropped. Waits for a
/// key (lends the state).
pub fn get_com_ex(st: &mut BorgState, prompt: &CStr) -> bool {
    // SAFETY: ui_event is plain data (zeroed = EVT_NONE); valid prompt and
    // out-pointer to a local.
    lend(st, || unsafe {
        let mut ke: crate::headers::ui_event_h::ui_event = core::mem::zeroed();
        crate::headers::ui_input_h::get_com_ex(prompt.as_ptr(), &mut ke)
    })
}

/// `get_quantity(prompt, max)`. Waits for keys (lends the state).
pub fn get_quantity(st: &mut BorgState, prompt: &CStr, max: i32) -> i32 {
    // SAFETY: valid prompt.
    lend(st, || unsafe { crate::headers::game_input_h::get_quantity(prompt.as_ptr(), max) })
}

/// `target_set_interactive(mode, x, y, allow_pathfinding)`. Waits for
/// keys (lends the state).
pub fn target_set_interactive(st: &mut BorgState, mode: i32, x: i32, y: i32, allow_pathfinding: bool) -> bool {
    // SAFETY: plain call on the engine thread.
    lend(st, || unsafe { crate::headers::ui_target_h::target_set_interactive(mode, x, y, allow_pathfinding) })
}

/// `print_rel(c, a, y, x)`: draw a character at a map grid (if it is on
/// the panel).
pub fn print_rel(c: u8, a: u8, y: i32, x: i32) {
    // SAFETY: plain call; the function checks the grid against the panel
    // and each map window before it draws (any x, y).
    unsafe { crate::headers::ui_map_h::print_rel(wchar_t::from(c), a, y, x) }
}

/// `prt_map()`: redraw the map.
pub fn prt_map() {
    // SAFETY: plain call on the engine thread.
    unsafe { crate::headers::ui_map_h::prt_map() }
}

/// `c_put_str(attr, s, row, col)` (no NUL in `s`).
pub fn c_put_str(attr: u8, s: &[u8], row: i32, col: i32) {
    let c = CString::new(s).expect("no NUL in term text");
    // SAFETY: c is a valid C string for the call.
    unsafe { crate::headers::ui_output_h::c_put_str(attr, c.as_ptr(), row, col) }
}

/// `screen_save()` (flushes messages, which can wait for a key: lends
/// the state).
pub fn screen_save(st: &mut BorgState) {
    // SAFETY: plain call on the engine thread.
    lend(st, || unsafe { crate::headers::ui_output_h::screen_save() })
}

/// `screen_load()` (flushes messages, which can wait for a key: lends
/// the state).
pub fn screen_load(st: &mut BorgState) {
    // SAFETY: plain call on the engine thread.
    lend(st, || unsafe { crate::headers::ui_output_h::screen_load() })
}

/// `window_make(origin_x, origin_y, end_x, end_y)`
pub fn window_make(origin_x: i32, origin_y: i32, end_x: i32, end_y: i32) {
    // SAFETY: plain call; draws on the active term.
    unsafe { crate::headers::ui_output_h::window_make(origin_x, origin_y, end_x, end_y) }
}

/// One `display_row` call of a menu.
#[derive(Clone, Copy, Debug)]
pub struct MenuRow {
    pub oid: i32,
    pub cursor: bool,
    pub row: i32,
    pub col: i32,
    pub width: i32,
}

/// The row display of the menu shown by `Menu::select` (lifetime erased;
/// only set while `select` runs).
static mut MENU_DISPLAY: Option<*mut dyn FnMut(MenuRow)> = None;

unsafe extern "C" fn menu_display_row(
    _menu: *mut crate::headers::ui_menu_h::menu,
    oid: core::ffi::c_int,
    cursor: bool,
    row: core::ffi::c_int,
    col: core::ffi::c_int,
    width: core::ffi::c_int,
) {
    let f = MENU_DISPLAY.expect("menu row drawn outside Menu::select");
    (*f)(MenuRow { oid, cursor, row, col, width });
}

/// The row functions of a Borg menu: only `display_row`, as the
/// `menu_iter`s of borg-commands.c.
static MENU_ITER: crate::headers::ui_menu_h::menu_iter = crate::headers::ui_menu_h::menu_iter {
    get_tag: None,
    valid_row: None,
    display_row: Some(menu_display_row),
    row_handler: None,
    resize: None,
};

/// A scrolling menu (`menu_new(MN_SKIN_SCROLL, iter)`). As in C it is
/// never freed.
pub struct Menu(*mut crate::headers::ui_menu_h::menu);

impl Menu {
    /// `menu_new(MN_SKIN_SCROLL, &iter)`
    pub fn new_scroll() -> Menu {
        // SAFETY: MENU_ITER is a static that outlives the menu.
        let m = unsafe {
            crate::headers::ui_menu_h::menu_new(crate::headers::ui_menu_h::MN_SKIN_SCROLL, &MENU_ITER)
        };
        assert!(!m.is_null());
        Menu(m)
    }

    /// `menu_setpriv(m, count, data)`. The private data is never read
    /// (the row display does not use it); a pointer to the row functions
    /// is stored.
    pub fn setpriv(&mut self, count: i32) {
        // SAFETY: live menu; the data pointer is only stored.
        unsafe {
            crate::headers::ui_menu_h::menu_setpriv(
                self.0,
                count,
                &MENU_ITER as *const _ as *mut core::ffi::c_void,
            )
        }
    }

    /// `menu_layout(m, &area)`
    pub fn layout(&mut self, area: crate::headers::ui_output_h::region) -> bool {
        // SAFETY: live menu; the region is read during the call.
        unsafe { crate::headers::ui_menu_h::menu_layout(self.0, &area) }
    }

    /// `menu_select(m, notify, popup)`: the type of the returned event.
    /// `display` draws a row (the `display_row` of the C iterator).
    /// Waits for keys (lends the state; `display` cannot use it).
    pub fn select(
        &mut self,
        st: &mut BorgState,
        notify: i32,
        popup: bool,
        display: &mut dyn FnMut(MenuRow),
    ) -> ui_event_type {
        let p: *mut (dyn FnMut(MenuRow) + '_) = display;
        // SAFETY: the pointer is only used by menu_display_row while this
        // call runs (restored before returning), so the erased lifetime is
        // never outlived; engine thread only.
        lend(st, || unsafe {
            let saved = MENU_DISPLAY;
            MENU_DISPLAY = Some(core::mem::transmute::<
                *mut (dyn FnMut(MenuRow) + '_),
                *mut (dyn FnMut(MenuRow) + 'static),
            >(p));
            let ev = crate::headers::ui_menu_h::menu_select(self.0, notify, popup);
            MENU_DISPLAY = saved;
            ev.type_0
        })
    }

    /// `m->cursor`
    pub fn cursor(&self) -> i32 {
        // SAFETY: live menu.
        unsafe { (*self.0).cursor }
    }
}

/// The projections the Borg's `^Z` targeting display draws (borg-commands.c).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Projection {
    /// `project(source_player(), 0, grid, 1, PROJ_MISSILE, PROJECT_BEAM, 0, 0, NULL)`
    Beam,
    /// `project(source_player(), 10, grid, 50, PROJ_MISSILE, PROJECT_ARC, 60, 4, NULL)`
    Arc,
}

/// `project(source_player(), rad, loc(x, y), dam, typ, flg, arc,
/// diameter, NULL)` with the arguments of one of the Borg's projections.
/// `project` has preconditions it does not check (`typ` indexes the
/// projection table, the blast fits its 256-grid arrays, the path stays
/// on the level), so only these two fixed shapes are offered, at a grid in
/// bounds (panics otherwise). Signals display events (lends the state).
pub fn project_from_player(st: &mut BorgState, shape: Projection, x: i32, y: i32) -> bool {
    use crate::headers::list_elements_h::PROJ_MISSILE;
    use crate::headers::project_h::{PROJECT_ARC, PROJECT_BEAM};
    let (rad, dam, flg, degrees_of_arc, diameter_of_source) = match shape {
        Projection::Beam => (0, 1, PROJECT_BEAM as i32, 0, 0),
        Projection::Arc => (10, 50, PROJECT_ARC as i32, 60, 4),
    };
    let typ = PROJ_MISSILE as i32;
    assert!(square_in_bounds(x, y), "projection target out of bounds");
    // SAFETY: a NULL object is allowed; the type is a projection, the
    // radius and arc are the Borg's (an arc of radius 10 and 60 degrees,
    // or a beam: within the 256 grids), and the path runs between two
    // grids of the level (the player's and the checked target).
    lend(st, || unsafe {
        crate::headers::project_h::project(
            crate::headers::source_h::source_player(),
            rad,
            loc { x, y },
            dam,
            typ,
            flg,
            degrees_of_arc,
            diameter_of_source,
            core::ptr::null(),
        )
    })
}

/// `SQUARE_SIZE`: bytes in a square's info flags.
pub const SQUARE_SIZE: usize = (crate::headers::cave_h::SQUARE_MAX as usize).div_ceil(8);

/// `square(cave, loc(x, y))->feat`; panics out of bounds (the engine's
/// assert is compiled out).
pub fn square_feat(x: i32, y: i32) -> u8 {
    assert!(square_in_bounds(x, y), "grid out of bounds");
    // SAFETY: `cave` is the current level; the grid is in bounds.
    unsafe { (*headers::cave_h::square(headers::cave_h::cave, loc { x, y })).feat }
}

/// `square(cave, loc(x, y))->info` (`SQUARE_SIZE` bytes); panics out of
/// bounds.
pub fn square_info(x: i32, y: i32) -> [u8; SQUARE_SIZE] {
    assert!(square_in_bounds(x, y), "grid out of bounds");
    // SAFETY: `cave` is the current level; the grid is in bounds and its
    // info points at SQUARE_SIZE bytes.
    unsafe {
        let sq = headers::cave_h::square(headers::cave_h::cave, loc { x, y });
        *((*sq).info as *const [u8; SQUARE_SIZE])
    }
}

/// `f_info[feat].name` (feat < FEAT_MAX; panics on a NULL name, where C
/// would crash in `c_put_str`).
pub fn feat_name(feat: i32) -> &'static [u8] {
    assert!((0..crate::headers::cave_h::FEAT_MAX as i32).contains(&feat), "feature out of range");
    // SAFETY: f_info has FEAT_MAX entries (index checked), loaded at
    // startup and kept for the game.
    let name = unsafe { (*crate::headers::cave_h::f_info.add(feat as usize)).name };
    assert!(!name.is_null(), "feature without a name");
    // SAFETY: a non-NULL game data string.
    unsafe { CStr::from_ptr(name).to_bytes() }
}

/// `a_info[aidx].name` as `%s` prints it (NULL prints as "").
pub fn artifact_name_or_empty(aidx: usize) -> &'static [u8] {
    c_bytes(artifact(aidx).name)
}

/// `object_flags(player->upkeep->inven[n], f)` (all zero for an empty
/// slot); `0 <= n <= pack_size` (the array has a NULL entry at
/// `pack_size`).
pub fn inven_object_flags(n: i32) -> [u8; OF_SIZE] {
    assert!((0..=i32::from(z_info().pack_size)).contains(&n), "pack slot out of range");
    let mut f = [0u8; OF_SIZE];
    // SAFETY: inven has pack_size + 1 entries (index checked); object_flags
    // accepts NULL and writes OF_SIZE bytes.
    unsafe {
        let obj = *(*player_ref().upkeep).inven.add(n as usize);
        crate::headers::obj_util_h::object_flags(obj, f.as_mut_ptr());
    }
    f
}

// ---------------------------------------------------------------------------
// Map updates (borg-update.c)

/// What `map_info()` reports about a grid (the fields the Borg reads).
#[derive(Clone, Copy, Debug)]
pub struct MapGrid {
    /// `m_idx`: the visible monster (0 = none)
    pub m_idx: u32,
    /// `f_idx`: the remembered feature (after mimics)
    pub f_idx: u32,
    /// `first_kind`: `(kidx, d_attr, d_char)` of the first visible object
    /// kind, `None` for NULL
    pub first_kind: Option<(u32, u8, wchar_t)>,
    /// `lighting` (`LIGHTING_*`). Never read: the corrected "Floors" branch
    /// of `borg_update_map` tests `square_islit()` instead.
    #[allow(dead_code)]
    pub lighting: u32,
    pub in_view: bool,
    pub is_player: bool,
    /// `g.trap && trf_has(g.trap->flags, TRF_GLYPH)`: the trap the player
    /// remembers on the grid is a glyph (better-borg-c patch 0098).
    pub glyph: bool,
}

/// `map_info(loc(x, y), &g)` (cave-map.c). It also memorizes the grid
/// when the player sees it, as in C. Panics out of bounds (the engine's
/// asserts are compiled out).
pub fn map_info(x: i32, y: i32) -> MapGrid {
    assert!(square_in_bounds(x, y), "grid out of bounds");
    let mut g = headers::cave_h::grid_data {
        m_idx: 0,
        f_idx: 0,
        first_kind: core::ptr::null_mut(),
        trap: core::ptr::null_mut(),
        multiple_objects: false,
        unseen_object: false,
        unseen_money: false,
        lighting: 0,
        in_view: false,
        is_player: false,
        hallucinate: false,
    };
    // SAFETY: the grid is in bounds (checked); map_info fills every field
    // the Borg reads; first_kind is NULL or an object kind of the game
    // data, which lives for the game. g.trap is NULL or an engine-owned
    // remembered trap, valid until the next engine mutation; copy its flag
    // before returning, without retaining any reference.
    unsafe {
        headers::cave_h::map_info(loc { x, y }, &mut g);
        MapGrid {
            m_idx: g.m_idx,
            f_idx: g.f_idx,
            first_kind: (!g.first_kind.is_null()).then(|| {
                let k = &*g.first_kind;
                (k.kidx, k.d_attr, k.d_char)
            }),
            lighting: g.lighting,
            in_view: g.in_view,
            is_player: g.is_player,
            glyph: !g.trap.is_null()
                && flag_has(&(*g.trap).flags, headers::list_trap_flags_h::TRF_GLYPH as i32),
        }
    }
}

/// `square(cave, loc(x, y))->trap` is set and the (first) trap on the grid
/// is a glyph: `trf_has(trap_info[...->t_idx].flags, TRF_GLYPH)`. False
/// without a trap, where better-borg-c patch 0098 reads through NULL (the
/// local 0098 guard). Panics out of bounds or for a bad trap index.
pub fn square_trap_is_glyph(x: i32, y: i32) -> bool {
    assert!(square_in_bounds(x, y), "grid out of bounds");
    // SAFETY: `cave` is the current level and the grid is in bounds; the
    // square's trap pointer is NULL or an engine-owned trap; trap_info has
    // z_info->trap_max entries (index checked); the kind's flag array is
    // copied.
    unsafe {
        let sq = headers::cave_h::square(headers::cave_h::cave, loc { x, y });
        trap_head_is_glyph((*sq).trap, |t_idx| {
            assert!(t_idx < usize::from(z_info().trap_max), "trap index out of range");
            let flags = (*headers::trap_h::trap_info.add(t_idx)).flags;
            flag_has(&flags, headers::list_trap_flags_h::TRF_GLYPH as i32)
        })
    }
}

/// The local 0098 guard: whether the trap list head `trap` (the cave's
/// `square(cave, loc)->trap`) is a glyph, where `kind_is_glyph(t_idx)` reads
/// the trap kind. False for a NULL head, without reading any kind.
///
/// # Safety
/// `trap` must be NULL or point to a valid trap.
unsafe fn trap_head_is_glyph(
    trap: *const headers::trap_h::trap,
    kind_is_glyph: impl FnOnce(usize) -> bool,
) -> bool {
    if trap.is_null() {
        return false;
    }
    // SAFETY: non-null, valid by the caller's contract.
    kind_is_glyph(usize::from(unsafe { (*trap).t_idx }))
}

/// `square_shopnum(cave, loc(x, y))`: the store of a shop entrance (-1
/// otherwise). Panics out of bounds.
pub fn square_shopnum(x: i32, y: i32) -> i32 {
    assert!(square_in_bounds(x, y), "grid out of bounds");
    // SAFETY: `cave` is the current level; the grid is in bounds.
    unsafe { headers::cave_h::square_shopnum(headers::cave_h::cave, loc { x, y }) }
}

/// `square_isdisarmabletrap(cave, loc(x, y))`. Panics out of bounds.
pub fn square_isdisarmabletrap(x: i32, y: i32) -> bool {
    assert!(square_in_bounds(x, y), "grid out of bounds");
    // SAFETY: `cave` is the current level; the grid is in bounds.
    unsafe { headers::cave_h::square_isdisarmabletrap(headers::cave_h::cave, loc { x, y }) }
}

/// `square_iswebbed(cave, loc(x, y))`. Panics out of bounds.
pub fn square_iswebbed(x: i32, y: i32) -> bool {
    assert!(square_in_bounds(x, y), "grid out of bounds");
    // SAFETY: `cave` is the current level; the grid is in bounds.
    unsafe { headers::cave_h::square_iswebbed(headers::cave_h::cave, loc { x, y }) }
}

// ---------------------------------------------------------------------------
// Messages (borg-messages.c)

/// A C string of game data as owned bytes, `None` for NULL.
fn opt_text(p: *const c_char) -> Option<Vec<u8>> {
    // SAFETY: non-NULL pointers passed here are game data strings that live
    // for the game.
    (!p.is_null()).then(|| unsafe { CStr::from_ptr(p).to_bytes().to_vec() })
}

/// `inkey_flag` (ui-input.c): the game is waiting for a command.
pub fn inkey_flag() -> bool {
    // SAFETY: plain read of a bool global; engine thread.
    unsafe { crate::headers::ui_input_h::inkey_flag }
}

/// `player->wizard`
pub fn player_wizard() -> bool {
    player_ref().wizard
}

/// `TERM_XTRA_NOISE` (ui-term.h): make a noise.
pub const TERM_XTRA_NOISE: i32 = 7;
/// `TERM_XTRA_DELAY` (ui-term.h): wait some milliseconds.
pub const TERM_XTRA_DELAY: i32 = 13;

/// `Term_xtra(n, v)` on the current terminal, for `TERM_XTRA_NOISE` and
/// `TERM_XTRA_DELAY` only (the ones the Borg uses; other actions, such as
/// `TERM_XTRA_EVENT`, process input; panics). The headless frontend
/// ignores the noise and does not sleep.
pub fn term_xtra(n: i32, v: i32) -> i32 {
    assert!(n == TERM_XTRA_NOISE || n == TERM_XTRA_DELAY, "Term_xtra action {n} not supported");
    // SAFETY: the active terminal is set up by the frontend; a noise or
    // delay request (checked) never waits for a key.
    unsafe { crate::headers::ui_term_h::Term_xtra(n, v) }
}

/// `square_iswarded(cave, loc(x, y))` on the current level: a glyph of
/// warding (or another protective rune) on the grid. Panics if the grid
/// is out of bounds (as `square_isvault`).
pub fn square_iswarded(x: i32, y: i32) -> bool {
    assert!(square_in_bounds(x, y), "grid out of bounds");
    // SAFETY: `cave` is the current level, valid while the game runs; the
    // grid is in bounds (checked above).
    unsafe { headers::cave_h::square_iswarded(headers::cave_h::cave, loc { x, y }) }
}

/// The texts of one level of a monster spell (`struct
/// monster_spell_level`), `None` for NULL.
pub struct SpellLevelTexts {
    pub blind_message: Option<Vec<u8>>,
    pub message: Option<Vec<u8>>,
    pub miss_message: Option<Vec<u8>>,
}

/// The monster spells (`monster_spells`, in list order): each spell's
/// `index` and the texts of its levels (in list order).
pub fn monster_spell_texts() -> Vec<(u16, Vec<SpellLevelTexts>)> {
    use crate::headers::monster_h::{monster_spell, monster_spell_level};
    let mut out = Vec::new();
    // SAFETY: `monster_spells` is parsed game data (NULL-ended lists,
    // never freed while the game runs); the nodes are only read.
    unsafe {
        let mut spell = crate::headers::monster_h::monster_spells as *const monster_spell;
        while !spell.is_null() {
            let mut levels = Vec::new();
            let mut lv = (*spell).level as *const monster_spell_level;
            while !lv.is_null() {
                levels.push(SpellLevelTexts {
                    blind_message: opt_text((*lv).blind_message),
                    message: opt_text((*lv).message),
                    miss_message: opt_text((*lv).miss_message),
                });
                lv = (*lv).next;
            }
            out.push(((*spell).index, levels));
            spell = (*spell).next;
        }
    }
    out
}

/// `pain_messages[idx].messages` (`None` for NULL); panics unless
/// `idx < z_info->mp_max`.
pub fn pain_texts(idx: usize) -> [Option<Vec<u8>>; 7] {
    assert!(idx < usize::from(z_info().mp_max), "pain index out of range");
    // SAFETY: plain read of a pointer global set up by the game's init.
    let p = unsafe { crate::headers::monster_h::pain_messages };
    assert!(!p.is_null(), "no pain messages");
    // SAFETY: `pain_messages` has `mp_max` entries (index checked) of game
    // data that live for the game.
    let pain = unsafe { &*p.add(idx) };
    core::array::from_fn(|i| opt_text(pain.messages[i]))
}

/// The blow methods (`blow_methods[0 .. z_info->blow_methods_max]`): each
/// method's `msgt` and the `act_msg` of its messages (in list order,
/// `None` for NULL).
pub fn blow_method_texts() -> Vec<(i32, Vec<Option<Vec<u8>>>)> {
    use crate::headers::mon_blows_h::blow_message;
    let n = usize::from(z_info().blow_methods_max);
    // SAFETY: plain read of a pointer global set up by the game's init.
    let base = unsafe { crate::headers::mon_blows_h::blow_methods };
    assert!(n == 0 || !base.is_null(), "no blow methods");
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        // SAFETY: `blow_methods` has `blow_methods_max` entries of parsed
        // game data (NULL-ended message lists) that live for the game.
        unsafe {
            let m = &*base.add(i);
            let mut texts = Vec::new();
            let mut msg = m.messages as *const blow_message;
            while !msg.is_null() {
                texts.push(opt_text((*msg).act_msg));
                msg = (*msg).next;
            }
            out.push((m.msgt, texts));
        }
    }
    out
}

// ---------------------------------------------------------------------------
// The player as borg-trait.c reads it


/// Read the player fields of `PlayerNotice`.
fn player_notice() -> crate::game_view::PlayerNotice {
    let p = player_ref();
    assert!(!p.upkeep.is_null() && !p.obj_k.is_null(), "player not set up");
    // SAFETY: `upkeep` and `obj_k` are allocated with the player (checked
    // non-NULL above) and live for the game.
    let (new_spells, obj_k_modifiers) = unsafe { ((*p.upkeep).new_spells, (*p.obj_k).modifiers) };
    crate::game_view::PlayerNotice {
        lev: p.lev,
        max_lev: p.max_lev,
        total_winner: p.total_winner,
        exp: p.exp,
        max_exp: p.max_exp,
        depth: p.depth,
        max_depth: p.max_depth,
        au: p.au,
        word_recall: p.word_recall,
        chp: p.chp,
        mhp: p.mhp,
        csp: p.csp,
        msp: p.msp,
        stat_cur: p.stat_cur,
        stat_max: p.stat_max,
        player_hp: p.player_hp,
        new_spells,
        obj_k_modifiers,
    }
}


/// The food levels of player-timed.c: (`PY_FOOD_WEAK`, `PY_FOOD_HUNGRY`,
/// `PY_FOOD_FULL`, `PY_FOOD_MAX`).
pub fn py_food_levels() -> (i32, i32, i32, i32) {
    use crate::headers::player_timed_h as t;
    // SAFETY: plain reads of int globals the game sets at init and never
    // changes afterwards.
    unsafe { (t::PY_FOOD_WEAK, t::PY_FOOD_HUNGRY, t::PY_FOOD_FULL, t::PY_FOOD_MAX) }
}

#[cfg(feature = "test-town-review")]
#[no_mangle]
pub extern "C" fn borg_rs_test_home_attempt(stored: bool, success: bool, kind: u32) -> u32 {
    enter(|st| crate::borg_town_live::test_home_attempt(st, stored, success, kind))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn trap_with_index(t_idx: u8) -> headers::trap_h::trap {
        headers::trap_h::trap {
            t_idx,
            kind: core::ptr::null_mut(),
            next: core::ptr::null_mut(),
            grid: loc { x: 0, y: 0 },
            power: 0,
            timeout: 0,
            flags: [0; 2],
        }
    }

    /// The local 0098 guard: a grid whose rune is gone from the cave (NULL
    /// trap head, as after a rune is broken out of view) is not a glyph, and
    /// no trap kind is read (better-borg-c patch 0098 read through NULL).
    #[test]
    fn trap_head_is_glyph_without_a_trap_is_false() {
        // SAFETY: NULL is allowed.
        let glyph = unsafe {
            trap_head_is_glyph(core::ptr::null(), |_| panic!("kind read without a trap"))
        };
        assert!(!glyph);
    }

    #[test]
    fn trap_head_is_glyph_reads_the_head_kind() {
        let rune = trap_with_index(7);
        // SAFETY: a valid trap.
        unsafe {
            assert!(trap_head_is_glyph(&rune, |t_idx| t_idx == 7));
            assert!(!trap_head_is_glyph(&rune, |t_idx| t_idx == 3));
        }
    }

    #[test]
    #[should_panic(expected = "without the Borg state's access token")]
    fn handle_outside_an_entry_panics() {
        // no entry is running in a unit test: a token of a fresh state is
        // refused (every handle constructor checks it before it reads
        // anything of the engine)
        let st = BorgState::default();
        check_access(&st.access);
    }
}
