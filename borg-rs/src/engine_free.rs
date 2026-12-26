//! The engine's symbols for the engine-free tests (Track O, O7), written
//! by `harness/track-o/engine_free.py`: the unit tests link no engine. A
//! test that runs a decision proves it makes no engine call on its path:
//! every engine function here aborts the test, naming itself. Every engine
//! global is zero bytes: a global that holds a pointer is null, so a read
//! through it fails at once; a global that holds a value (the game turn,
//! the map's place on the terminal, the tile size, a hook) reads as zero or
//! none and does not fail, so the stubs do not show that a path leaves those
//! alone. The stubs are untyped (no arguments, a block of bytes): they only
//! need to link and to abort when called.
#![allow(non_upper_case_globals, dead_code)]

fn engine_called(name: &str) -> ! {
    eprintln!("engine-free test: the engine was called: {name}");
    std::process::abort()
}

#[no_mangle]
static mut Rand_quick: [u64; 8] = [0; 8];
#[no_mangle]
static mut Rand_value: [u64; 8] = [0; 8];
#[no_mangle]
static mut Term: [u64; 8] = [0; 8];
#[no_mangle]
extern "C" fn Term_activate() -> ! {
    engine_called("Term_activate")
}
#[no_mangle]
extern "C" fn Term_addstr() -> ! {
    engine_called("Term_addstr")
}
#[no_mangle]
extern "C" fn Term_erase() -> ! {
    engine_called("Term_erase")
}
#[no_mangle]
extern "C" fn Term_fresh() -> ! {
    engine_called("Term_fresh")
}
#[no_mangle]
extern "C" fn Term_get_size() -> ! {
    engine_called("Term_get_size")
}
#[no_mangle]
extern "C" fn Term_locate() -> ! {
    engine_called("Term_locate")
}
#[no_mangle]
extern "C" fn Term_xtra() -> ! {
    engine_called("Term_xtra")
}
#[no_mangle]
static mut all_letters_nohjkl: [u64; 8] = [0; 8];
#[no_mangle]
static mut angband_term: [u64; 8] = [0; 8];
#[no_mangle]
static mut cave: [u64; 8] = [0; 8];
#[no_mangle]
static mut col_map: [u64; 8] = [0; 8];
#[no_mangle]
extern "C" fn dice_random_value() -> ! {
    engine_called("dice_random_value")
}
#[no_mangle]
static mut e_info: [u64; 8] = [0; 8];
#[no_mangle]
extern "C" fn event_signal_message() -> ! {
    engine_called("event_signal_message")
}
#[no_mangle]
extern "C" fn inven_carry_num() -> ! {
    engine_called("inven_carry_num")
}
#[no_mangle]
extern "C" fn inven_merge_num() -> ! {
    engine_called("inven_merge_num")
}
#[no_mangle]
extern "C" fn inven_quiver_stack_room() -> ! {
    engine_called("inven_quiver_stack_room")
}
#[no_mangle]
static mut k_info: [u64; 8] = [0; 8];
#[no_mangle]
extern "C" fn message_add() -> ! {
    engine_called("message_add")
}
#[no_mangle]
extern "C" fn message_str() -> ! {
    engine_called("message_str")
}
#[no_mangle]
extern "C" fn messages_num() -> ! {
    engine_called("messages_num")
}
#[no_mangle]
extern "C" fn msg() -> ! {
    engine_called("msg")
}
#[no_mangle]
extern "C" fn no_light() -> ! {
    engine_called("no_light")
}
#[no_mangle]
extern "C" fn object_runes_known() -> ! {
    engine_called("object_runes_known")
}
#[no_mangle]
extern "C" fn object_value() -> ! {
    engine_called("object_value")
}
#[no_mangle]
static mut panel_contains_hook: [u64; 8] = [0; 8];
#[no_mangle]
static mut player: [u64; 8] = [0; 8];
#[no_mangle]
extern "C" fn player_flags() -> ! {
    engine_called("player_flags")
}
#[no_mangle]
extern "C" fn player_has_temporary_brand() -> ! {
    engine_called("player_has_temporary_brand")
}
#[no_mangle]
extern "C" fn player_has_temporary_slay() -> ! {
    engine_called("player_has_temporary_slay")
}
#[no_mangle]
extern "C" fn player_is_shapechanged() -> ! {
    engine_called("player_is_shapechanged")
}
#[no_mangle]
extern "C" fn price_item() -> ! {
    engine_called("price_item")
}
#[no_mangle]
static mut row_bottom_map: [u64; 8] = [0; 8];
#[no_mangle]
static mut row_top_map: [u64; 8] = [0; 8];
#[no_mangle]
static mut savefile: [u8; crate::borg_think::SAVEFILE_LEN] = [0; crate::borg_think::SAVEFILE_LEN];
#[no_mangle]
extern "C" fn spell_by_index() -> ! {
    engine_called("spell_by_index")
}
#[no_mangle]
extern "C" fn spell_chance() -> ! {
    engine_called("spell_chance")
}
#[no_mangle]
extern "C" fn square() -> ! {
    engine_called("square")
}
#[no_mangle]
extern "C" fn square_in_bounds() -> ! {
    engine_called("square_in_bounds")
}
#[no_mangle]
extern "C" fn square_isglow() -> ! {
    engine_called("square_isglow")
}
#[no_mangle]
extern "C" fn square_islit() -> ! {
    engine_called("square_islit")
}
#[no_mangle]
extern "C" fn square_isno_teleport() -> ! {
    engine_called("square_isno_teleport")
}
#[no_mangle]
extern "C" fn square_isvault() -> ! {
    engine_called("square_isvault")
}
#[no_mangle]
extern "C" fn square_iswarded() -> ! {
    engine_called("square_iswarded")
}
#[no_mangle]
extern "C" fn square_object() -> ! {
    engine_called("square_object")
}
#[no_mangle]
extern "C" fn square_shopnum() -> ! {
    engine_called("square_shopnum")
}
#[no_mangle]
extern "C" fn store_sale_quote() -> ! {
    engine_called("store_sale_quote")
}
#[no_mangle]
extern "C" fn store_stock_list() -> ! {
    engine_called("store_stock_list")
}
#[no_mangle]
static mut stores: [u64; 8] = [0; 8];
#[no_mangle]
static mut tile_height: [u64; 8] = [0; 8];
#[no_mangle]
static mut tile_width: [u64; 8] = [0; 8];
#[no_mangle]
static mut turn: [u64; 8] = [0; 8];
#[no_mangle]
extern "C" fn tval_find_name() -> ! {
    engine_called("tval_find_name")
}
#[no_mangle]
extern "C" fn tval_has_variable_power() -> ! {
    engine_called("tval_has_variable_power")
}
#[no_mangle]
static mut window_flag: [u64; 8] = [0; 8];
#[no_mangle]
static mut z_info: [u64; 8] = [0; 8];
