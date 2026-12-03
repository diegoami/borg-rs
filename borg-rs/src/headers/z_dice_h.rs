//! `/home/user/borg-rs/angband/src/z-dice.h`
#[allow(unused_imports)]
use super::*;
pub type dice_t = dice_s;
/// `struct dice_s` (z-dice.c, private to that file; the layout of the
/// pinned engine).
#[repr(C)]
pub struct dice_s {
    pub b: ::core::ffi::c_int,
    pub x: ::core::ffi::c_int,
    pub y: ::core::ffi::c_int,
    pub m: ::core::ffi::c_int,
    pub ex_b: bool,
    pub ex_x: bool,
    pub ex_y: bool,
    pub ex_m: bool,
    pub expressions: *mut ::core::ffi::c_void,
}

extern "C" {
    pub fn dice_random_value(dice: *const dice_t, v: *mut super::z_rand_h::random_value);
}

extern "C" {
    pub fn dice_evaluate(dice: *const dice_t, level: i32, aspect: super::z_rand_h::aspect,
                         value: *mut super::z_rand_h::random_value) -> i32;
}
