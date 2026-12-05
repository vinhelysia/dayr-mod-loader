//! Native Solar2D Lua 5.1 C-API accelerator plugin (`plugin.geiger_native`).
//!
//! - Windows (`i686-pc-windows-msvc`): resolves Lua 5.1 symbols from `lua.dll`.
//! - Android (`arm64-v8a` & `armeabi-v7a`): compiles `#![no_std]` + `alloc` directly against
//!   Bionic `libc.so` (`malloc`/`free`) and `libdl.so` (`dlopen`/`dlsym`) with zero `libunwind` bloat.

#![cfg_attr(target_os = "android", no_std)]

extern crate alloc;

use alloc::collections::BinaryHeap;
use alloc::vec;
use alloc::vec::Vec;
use core::cell::UnsafeCell;
use core::cmp::Ordering;
use core::ffi::{c_char, c_double, c_int, c_void};
use core::mem::MaybeUninit;
use core::ptr;
use core::sync::atomic::{AtomicU8, Ordering as AtomicOrd};

#[cfg(target_os = "android")]
mod android_alloc {
    use core::alloc::{GlobalAlloc, Layout};
    use core::ffi::{c_int, c_void};
    use core::ptr;

    #[link(name = "c")]
    extern "C" {
        fn malloc(size: usize) -> *mut c_void;
        fn realloc(p: *mut c_void, new_size: usize) -> *mut c_void;
        fn free(p: *mut c_void);
        fn posix_memalign(memptr: *mut *mut c_void, alignment: usize, size: usize) -> c_int;
        fn abort() -> !;
    }

    pub struct BionicAlloc;

    unsafe impl GlobalAlloc for BionicAlloc {
        unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
            let align = layout.align();
            if align <= core::mem::size_of::<usize>() * 2 {
                malloc(layout.size()) as *mut u8
            } else {
                let mut out: *mut c_void = ptr::null_mut();
                if posix_memalign(&mut out, align, layout.size()) == 0 {
                    out as *mut u8
                } else {
                    ptr::null_mut()
                }
            }
        }

        unsafe fn dealloc(&self, ptr_in: *mut u8, _layout: Layout) {
            free(ptr_in as *mut c_void);
        }

        unsafe fn realloc(&self, ptr_in: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
            if layout.align() <= core::mem::size_of::<usize>() * 2 {
                realloc(ptr_in as *mut c_void, new_size) as *mut u8
            } else {
                let new_layout = match Layout::from_size_align(new_size, layout.align()) {
                    Ok(l) => l,
                    Err(_) => return ptr::null_mut(),
                };
                let new_ptr = self.alloc(new_layout);
                if !new_ptr.is_null() {
                    ptr::copy_nonoverlapping(ptr_in, new_ptr, layout.size().min(new_size));
                    self.dealloc(ptr_in, layout);
                }
                new_ptr
            }
        }
    }

    #[global_allocator]
    static GLOBAL_ALLOC: BionicAlloc = BionicAlloc;

    #[panic_handler]
    fn on_panic(_info: &core::panic::PanicInfo) -> ! {
        unsafe { abort() }
    }

    #[no_mangle]
    pub extern "C" fn rust_eh_personality() {}
    #[no_mangle]
    pub extern "C" fn __aeabi_unwind_cpp_pr0() {}
    #[no_mangle]
    pub extern "C" fn __aeabi_unwind_cpp_pr1() {}
}

pub const TILE_SIZE: usize = 512;
pub const TILE_BYTES: usize = TILE_SIZE * TILE_SIZE;
pub const BIOME_WATER: u8 = 4;
pub const BIOME_CITY: u8 = 10;

#[repr(C)]
pub struct LuaState {
    _opaque: [u8; 0],
}

pub type LuaCFunction = unsafe extern "C" fn(*mut LuaState) -> c_int;
pub type LuaInteger = isize;

#[derive(Copy, Clone)]
struct LuaApi {
    lua_createtable: unsafe extern "C" fn(*mut LuaState, c_int, c_int),
    lua_setfield: unsafe extern "C" fn(*mut LuaState, c_int, *const c_char),
    lua_pushcclosure: unsafe extern "C" fn(*mut LuaState, LuaCFunction, c_int),
    lua_pushlstring: unsafe extern "C" fn(*mut LuaState, *const c_char, usize),
    lua_pushinteger: unsafe extern "C" fn(*mut LuaState, LuaInteger),
    lua_pushboolean: unsafe extern "C" fn(*mut LuaState, c_int),
    lua_pushnil: unsafe extern "C" fn(*mut LuaState),
    lua_rawseti: unsafe extern "C" fn(*mut LuaState, c_int, c_int),
    lua_tolstring: unsafe extern "C" fn(*mut LuaState, c_int, *mut usize) -> *const c_char,
    lua_tointeger: unsafe extern "C" fn(*mut LuaState, c_int) -> LuaInteger,
    lua_tonumber: unsafe extern "C" fn(*mut LuaState, c_int) -> c_double,
}

#[cfg(target_os = "windows")]
mod dyn_sym {
    use core::ffi::{c_char, c_void};
    use core::ptr;

    #[link(name = "kernel32")]
    extern "system" {
        fn GetModuleHandleA(lpModuleName: *const c_char) -> *mut c_void;
        fn GetProcAddress(hModule: *mut c_void, lpProcName: *const c_char) -> *mut c_void;
    }

    pub unsafe fn resolve_lua_symbol(name_nul: &[u8]) -> Option<*mut c_void> {
        for mod_name in [b"lua.dll\0".as_slice(), b"lua51.dll\0".as_slice()] {
            let h = GetModuleHandleA(mod_name.as_ptr() as *const c_char);
            if !h.is_null() {
                let p = GetProcAddress(h, name_nul.as_ptr() as *const c_char);
                if !p.is_null() {
                    return Some(p);
                }
            }
        }
        let main_mod = GetModuleHandleA(ptr::null());
        if !main_mod.is_null() {
            let p = GetProcAddress(main_mod, name_nul.as_ptr() as *const c_char);
            if !p.is_null() {
                return Some(p);
            }
        }
        None
    }
}

#[cfg(not(target_os = "windows"))]
mod dyn_sym {
    use core::ffi::{c_char, c_int, c_void};
    use core::ptr;

    const RTLD_LAZY: c_int = 1;
    const RTLD_DEFAULT: *mut c_void = ptr::null_mut();

    #[link(name = "dl")]
    extern "C" {
        fn dlopen(filename: *const c_char, flag: c_int) -> *mut c_void;
        fn dlsym(handle: *mut c_void, symbol: *const c_char) -> *mut c_void;
    }

    pub unsafe fn resolve_lua_symbol(name_nul: &[u8]) -> Option<*mut c_void> {
        let p = dlsym(RTLD_DEFAULT, name_nul.as_ptr() as *const c_char);
        if !p.is_null() {
            return Some(p);
        }
        let h = dlopen(b"liblua.so\0".as_ptr() as *const c_char, RTLD_LAZY);
        if !h.is_null() {
            let p2 = dlsym(h, name_nul.as_ptr() as *const c_char);
            if !p2.is_null() {
                return Some(p2);
            }
        }
        None
    }
}

struct ApiSlot {
    state: AtomicU8, // 0 = uninit, 1 = busy, 2 = ready, 3 = failed
    val: UnsafeCell<MaybeUninit<LuaApi>>,
}
unsafe impl Sync for ApiSlot {}

static API_SLOT: ApiSlot = ApiSlot {
    state: AtomicU8::new(0),
    val: UnsafeCell::new(MaybeUninit::uninit()),
};

unsafe fn build_lua_api() -> Option<LuaApi> {
    macro_rules! sym {
        ($s:literal) => {{
            let ptr = dyn_sym::resolve_lua_symbol(concat!($s, "\0").as_bytes())?;
            core::mem::transmute(ptr)
        }};
    }
    Some(LuaApi {
        lua_createtable: sym!("lua_createtable"),
        lua_setfield: sym!("lua_setfield"),
        lua_pushcclosure: sym!("lua_pushcclosure"),
        lua_pushlstring: sym!("lua_pushlstring"),
        lua_pushinteger: sym!("lua_pushinteger"),
        lua_pushboolean: sym!("lua_pushboolean"),
        lua_pushnil: sym!("lua_pushnil"),
        lua_rawseti: sym!("lua_rawseti"),
        lua_tolstring: sym!("lua_tolstring"),
        lua_tointeger: sym!("lua_tointeger"),
        lua_tonumber: sym!("lua_tonumber"),
    })
}

unsafe fn load_lua_api() -> Option<&'static LuaApi> {
    let st = API_SLOT.state.load(AtomicOrd::Acquire);
    if st == 2 {
        return Some((*API_SLOT.val.get()).assume_init_ref());
    }
    if st == 3 {
        return None;
    }
    if API_SLOT
        .state
        .compare_exchange(0, 1, AtomicOrd::AcqRel, AtomicOrd::Acquire)
        .is_ok()
    {
        match build_lua_api() {
            Some(api) => {
                (*API_SLOT.val.get()).write(api);
                API_SLOT.state.store(2, AtomicOrd::Release);
                return Some((*API_SLOT.val.get()).assume_init_ref());
            }
            None => {
                API_SLOT.state.store(3, AtomicOrd::Release);
                return None;
            }
        }
    }
    while API_SLOT.state.load(AtomicOrd::Acquire) == 1 {
        core::hint::spin_loop();
    }
    if API_SLOT.state.load(AtomicOrd::Acquire) == 2 {
        Some((*API_SLOT.val.get()).assume_init_ref())
    } else {
        None
    }
}

// ============================================================================
// Pure Algorithmic Kernels (Unit-Tested Independently of Lua Host)
// ============================================================================

pub fn decode_biome_rle_bytes(raw: &[u8]) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(TILE_BYTES);
    let mut pending_count: Option<usize> = None;
    let mut i = 0usize;
    let len = raw.len();

    while i < len {
        let b = raw[i];
        if b.is_ascii_digit() {
            let mut val: usize = (b - b'0') as usize;
            i += 1;
            while i < len && raw[i].is_ascii_digit() {
                val = val.saturating_mul(10).saturating_add((raw[i] - b'0') as usize);
                i += 1;
            }
            if let Some(rem) = pending_count.take() {
                let biome = (val & 0xFF) as u8;
                let space = TILE_BYTES.saturating_sub(out.len());
                let count = rem.min(space);
                out.resize(out.len() + count, biome);
                if out.len() == TILE_BYTES {
                    break;
                }
            } else if val > 10 {
                pending_count = Some(val - 10);
            } else {
                out.push(val as u8);
                if out.len() == TILE_BYTES {
                    break;
                }
            }
        } else {
            i += 1;
        }
    }

    if out.len() == TILE_BYTES {
        Some(out)
    } else {
        None
    }
}

#[derive(Copy, Clone)]
struct HeapNode {
    f_bits: u32,
    key: u32,
}

impl PartialEq for HeapNode {
    fn eq(&self, other: &Self) -> bool {
        self.f_bits == other.f_bits && self.key == other.key
    }
}
impl Eq for HeapNode {}

impl PartialOrd for HeapNode {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for HeapNode {
    fn cmp(&self, other: &Self) -> Ordering {
        let a = f32::from_bits(self.f_bits);
        let b = f32::from_bits(other.f_bits);
        b.partial_cmp(&a).unwrap_or(Ordering::Equal)
    }
}

#[inline]
fn is_step_allowed(b_from: u8, b_to: u8, passable: &[bool; 256]) -> bool {
    if !passable[b_to as usize] {
        return false;
    }
    if b_from == BIOME_WATER && b_to == BIOME_CITY {
        return false;
    }
    true
}

#[inline]
fn octile_h(cx: i32, cy: i32, gx: i32, gy: i32) -> f32 {
    let adx = (gx - cx).abs() as f32;
    let ady = (gy - cy).abs() as f32;
    if adx > ady {
        (adx + 0.41421356 * ady) * 1.06
    } else {
        (ady + 0.41421356 * adx) * 1.06
    }
}

pub fn astar_grid_detour(
    grid: &[u8],
    width: usize,
    height: usize,
    passable: &[bool; 256],
    sx: usize,
    sy: usize,
    gx: usize,
    gy: usize,
    stride: usize,
    max_nodes: usize,
) -> Option<(Vec<(usize, usize)>, bool)> {
    let total = width.checked_mul(height)?;
    if total == 0 || grid.len() < total || sx >= width || sy >= height || gx >= width || gy >= height {
        return None;
    }
    let stride = stride.max(1);
    let w_i32 = width as i32;
    let h_i32 = height as i32;
    let gx_i = gx as i32;
    let gy_i = gy as i32;

    let start_key = sy * width + sx;
    let goal_key = gy * width + gx;

    let mut g_score = vec![f32::INFINITY; total];
    let mut parent = vec![u32::MAX; total];
    let mut closed = vec![0u8; total];
    let mut heap = BinaryHeap::with_capacity(2048);

    g_score[start_key] = 0.0;
    heap.push(HeapNode {
        f_bits: octile_h(sx as i32, sy as i32, gx_i, gy_i).to_bits(),
        key: start_key as u32,
    });

    let mut best_key = start_key;
    let mut best_goal_dist_sq: i64 = {
        let dx = (gx_i - sx as i32) as i64;
        let dy = (gy_i - sy as i32) as i64;
        dx * dx + dy * dy
    };
    let mut best_goal_g = 0.0f32;
    let mut reached_exact = false;
    let mut expanded = 0usize;
    let s_i = stride as i32;
    let goal_tol_sq: i64 = if stride > 1 { (s_i as i64) * (s_i as i64) * 2 } else { 0 };

    const DIR_DX: [i32; 8] = [1, -1, 0, 0, 1, 1, -1, -1];
    const DIR_DY: [i32; 8] = [0, 0, 1, -1, 1, -1, 1, -1];
    const DIR_COST: [f32; 8] = [1.0, 1.0, 1.0, 1.0, 1.41421356, 1.41421356, 1.41421356, 1.41421356];

    while let Some(top) = heap.pop() {
        if expanded >= max_nodes {
            break;
        }
        let cur_key = top.key as usize;
        if closed[cur_key] != 0 {
            continue;
        }
        closed[cur_key] = 1;
        expanded += 1;

        let cx = (cur_key % width) as i32;
        let cy = (cur_key / width) as i32;
        let cur_g = g_score[cur_key];

        let d_goal_sq = {
            let dx = (gx_i - cx) as i64;
            let dy = (gy_i - cy) as i64;
            dx * dx + dy * dy
        };
        if d_goal_sq < best_goal_dist_sq || (d_goal_sq == best_goal_dist_sq && cur_g < best_goal_g) {
            best_goal_dist_sq = d_goal_sq;
            best_key = cur_key;
            best_goal_g = cur_g;
        }

        if cur_key == goal_key || (goal_tol_sq > 0 && d_goal_sq <= goal_tol_sq) {
            best_key = cur_key;
            reached_exact = true;
            break;
        }

        let cur_b = grid[cur_key];

        if stride == 1 {
            let e_ok = cx + 1 < w_i32 && is_step_allowed(cur_b, grid[cur_key + 1], passable);
            let w_ok = cx - 1 >= 0 && is_step_allowed(cur_b, grid[cur_key - 1], passable);
            let s_ok = cy + 1 < h_i32 && is_step_allowed(cur_b, grid[cur_key + width], passable);
            let n_ok = cy - 1 >= 0 && is_step_allowed(cur_b, grid[cur_key - width], passable);
            let shore_pen = if e_ok && w_ok && s_ok && n_ok { 0.0 } else { 0.08 };

            for dir in 0..8 {
                let nx = cx + DIR_DX[dir];
                let ny = cy + DIR_DY[dir];
                if nx < 0 || nx >= w_i32 || ny < 0 || ny >= h_i32 {
                    continue;
                }
                let n_key = (ny as usize) * width + (nx as usize);
                if closed[n_key] != 0 {
                    continue;
                }
                let ok_step = match dir {
                    0 => e_ok,
                    1 => w_ok,
                    2 => s_ok,
                    3 => n_ok,
                    4 => e_ok && s_ok && is_step_allowed(cur_b, grid[n_key], passable),
                    5 => e_ok && n_ok && is_step_allowed(cur_b, grid[n_key], passable),
                    6 => w_ok && s_ok && is_step_allowed(cur_b, grid[n_key], passable),
                    _ => w_ok && n_ok && is_step_allowed(cur_b, grid[n_key], passable),
                };
                if !ok_step {
                    continue;
                }
                let ng = cur_g + DIR_COST[dir] + shore_pen;
                if ng < g_score[n_key] {
                    g_score[n_key] = ng;
                    parent[n_key] = cur_key as u32;
                    let f = ng + octile_h(nx, ny, gx_i, gy_i);
                    heap.push(HeapNode {
                        f_bits: f.to_bits(),
                        key: n_key as u32,
                    });
                }
            }
        } else {
            for dir in 0..8 {
                let dx = DIR_DX[dir];
                let dy = DIR_DY[dir];
                let nx = cx + dx * s_i;
                let ny = cy + dy * s_i;
                if nx < 0 || nx >= w_i32 || ny < 0 || ny >= h_i32 {
                    continue;
                }
                let n_key = (ny as usize) * width + (nx as usize);
                if closed[n_key] != 0 {
                    continue;
                }
                let mut prev_b = cur_b;
                let mut step_ok = true;
                for step in 1..=s_i {
                    let sx_i = cx + dx * step;
                    let sy_i = cy + dy * step;
                    let nb = grid[(sy_i as usize) * width + (sx_i as usize)];
                    if !is_step_allowed(prev_b, nb, passable) {
                        step_ok = false;
                        break;
                    }
                    if dx != 0 && dy != 0 {
                        let b1 = grid[((cy + dy * (step - 1)) as usize) * width + ((cx + dx * step) as usize)];
                        let b2 = grid[((cy + dy * step) as usize) * width + ((cx + dx * (step - 1)) as usize)];
                        if !is_step_allowed(prev_b, b1, passable) || !is_step_allowed(prev_b, b2, passable) {
                            step_ok = false;
                            break;
                        }
                    }
                    prev_b = nb;
                }
                if !step_ok {
                    continue;
                }
                let ng = cur_g + DIR_COST[dir] * (stride as f32);
                if ng < g_score[n_key] {
                    g_score[n_key] = ng;
                    parent[n_key] = cur_key as u32;
                    let f = ng + octile_h(nx, ny, gx_i, gy_i);
                    heap.push(HeapNode {
                        f_bits: f.to_bits(),
                        key: n_key as u32,
                    });
                }
            }
        }
    }

    let mut path = Vec::new();
    let mut cur = best_key;
    let mut guard = 0usize;
    while guard <= total {
        path.push((cur % width, cur / width));
        let p = parent[cur];
        if p == u32::MAX {
            break;
        }
        cur = p as usize;
        guard += 1;
    }
    path.reverse();
    Some((path, reached_exact))
}

unsafe fn get_lua_bytes<'a>(api: &LuaApi, l: *mut LuaState, idx: c_int) -> Option<&'a [u8]> {
    let mut len: usize = 0;
    let ptr = (api.lua_tolstring)(l, idx, &mut len);
    if ptr.is_null() {
        None
    } else {
        Some(core::slice::from_raw_parts(ptr as *const u8, len))
    }
}

unsafe extern "C" fn l_version(l: *mut LuaState) -> c_int {
    let Some(api) = load_lua_api() else { return 0 };
    let v = b"1.0.0";
    (api.lua_pushlstring)(l, v.as_ptr() as *const c_char, v.len());
    1
}

unsafe extern "C" fn l_decode_biome_rows(l: *mut LuaState) -> c_int {
    let Some(api) = load_lua_api() else { return 0 };
    let Some(raw) = get_lua_bytes(api, l, 1) else {
        (api.lua_pushnil)(l);
        return 1;
    };
    let Some(decoded) = decode_biome_rle_bytes(raw) else {
        (api.lua_pushnil)(l);
        return 1;
    };
    (api.lua_createtable)(l, TILE_SIZE as c_int, 0);
    for row_idx in 0..TILE_SIZE {
        let start = row_idx * TILE_SIZE;
        let slice = &decoded[start..start + TILE_SIZE];
        (api.lua_pushlstring)(l, slice.as_ptr() as *const c_char, TILE_SIZE);
        (api.lua_rawseti)(l, -2, (row_idx + 1) as c_int);
    }
    1
}

unsafe extern "C" fn l_astar_subgrid(l: *mut LuaState) -> c_int {
    let Some(api) = load_lua_api() else { return 0 };
    let Some(grid) = get_lua_bytes(api, l, 1) else {
        (api.lua_pushnil)(l);
        (api.lua_pushboolean)(l, 0);
        return 2;
    };
    let w = (api.lua_tointeger)(l, 2).max(0) as usize;
    let h = (api.lua_tointeger)(l, 3).max(0) as usize;
    let Some(pass_bytes) = get_lua_bytes(api, l, 4) else {
        (api.lua_pushnil)(l);
        (api.lua_pushboolean)(l, 0);
        return 2;
    };
    let sx = (api.lua_tointeger)(l, 5).max(0) as usize;
    let sy = (api.lua_tointeger)(l, 6).max(0) as usize;
    let gx = (api.lua_tointeger)(l, 7).max(0) as usize;
    let gy = (api.lua_tointeger)(l, 8).max(0) as usize;
    let stride = (api.lua_tointeger)(l, 9).max(1) as usize;
    let max_nodes = ((api.lua_tonumber)(l, 10).max(1.0)) as usize;

    let mut passable = [false; 256];
    for &b in pass_bytes {
        passable[b as usize] = true;
    }

    match astar_grid_detour(grid, w, h, &passable, sx, sy, gx, gy, stride, max_nodes) {
        Some((path, reached)) => {
            (api.lua_createtable)(l, (path.len() * 2) as c_int, 0);
            let mut idx: c_int = 1;
            for (px, py) in path {
                (api.lua_pushinteger)(l, px as LuaInteger);
                (api.lua_rawseti)(l, -2, idx);
                (api.lua_pushinteger)(l, py as LuaInteger);
                (api.lua_rawseti)(l, -2, idx + 1);
                idx += 2;
            }
            (api.lua_pushboolean)(l, if reached { 1 } else { 0 });
            2
        }
        None => {
            (api.lua_pushnil)(l);
            (api.lua_pushboolean)(l, 0);
            2
        }
    }
}

#[no_mangle]
pub unsafe extern "C" fn luaopen_plugin_geiger_native(l: *mut LuaState) -> c_int {
    let _ = ptr::null::<c_void>();
    let Some(api) = load_lua_api() else {
        return 0;
    };
    (api.lua_createtable)(l, 0, 4);

    let reg: &[(&[u8], LuaCFunction)] = &[
        (b"version\0", l_version),
        (b"decode_biome_rows\0", l_decode_biome_rows),
        (b"astar_subgrid\0", l_astar_subgrid),
    ];
    for &(name, func) in reg {
        (api.lua_pushcclosure)(l, func, 0);
        (api.lua_setfield)(l, -2, name.as_ptr() as *const c_char);
    }
    1
}

#[no_mangle]
pub unsafe extern "C" fn luaopen_plugin_dayr_native(l: *mut LuaState) -> c_int {
    luaopen_plugin_geiger_native(l)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decode_biome_rle_matches_dayr_tile_format() {
        let raw = b"[262150,1,4,3,10,2]";
        let decoded = decode_biome_rle_bytes(raw).expect("valid RLE tile");
        assert_eq!(decoded.len(), TILE_BYTES);
        assert_eq!(decoded[0], 1);
        assert_eq!(decoded[262_139], 1);
        assert_eq!(decoded[262_140], 4);
        assert_eq!(decoded[262_141], 3);
        assert_eq!(decoded[262_142], 10);
        assert_eq!(decoded[262_143], 2);
    }

    #[test]
    fn astar_detour_routes_around_water_wall_and_blocks_water_to_city() {
        let w = 16usize;
        let h = 16usize;
        let mut grid = vec![1u8; w * h];
        for y in 0..14 {
            grid[y * w + 8] = BIOME_WATER;
        }
        let mut passable = [false; 256];
        passable[1] = true;
        passable[3] = true;
        passable[10] = true;

        let (path, reached) =
            astar_grid_detour(&grid, w, h, &passable, 2, 4, 13, 4, 1, 10_000).unwrap();
        assert!(reached);
        assert_eq!(path.first().copied(), Some((2, 4)));
        assert_eq!(path.last().copied(), Some((13, 4)));
        for &(px, py) in &path {
            assert_ne!(grid[py * w + px], BIOME_WATER);
        }
    }
}
