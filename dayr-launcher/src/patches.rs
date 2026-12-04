use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};

use crate::car::CarArchive;
use crate::lua51::{
    enc_abc, enc_abx, enc_asbx, op_a, op_b, op_bx, op_c, opcode, rk_k, LuaChunk, LuaProto, Op,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum PatchTarget {
    #[default]
    PcDesktop,
    Android,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PatchConfig {
    pub desktop_mode: bool,
    pub caps: Option<f64>,
    pub premium: bool,
    pub shop_bypass: bool,
    #[serde(default = "default_true_patch")]
    pub caps_iap: bool,
    pub grant_belaz: bool,
    pub unbreakable_belaz: bool,
    #[serde(default = "default_true_patch")]
    pub disable_gpgs: bool,
    pub word_size_bits: u8,
    #[serde(default)]
    pub target: PatchTarget,
}

fn default_true_patch() -> bool {
    true
}

impl Default for PatchConfig {
    fn default() -> Self {
        Self {
            desktop_mode: true,
            caps: Some(2_147_483_647.0),
            premium: true,
            shop_bypass: true,
            caps_iap: true,
            grant_belaz: true,
            unbreakable_belaz: true,
            disable_gpgs: true,
            word_size_bits: 32,
            target: PatchTarget::PcDesktop,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct PatchReport {
    pub applied: Vec<String>,
    pub warnings: Vec<String>,
    pub modules_patched: usize,
    pub total_modules: usize,
}

fn parse_checked(car: &CarArchive, name: &str) -> Result<LuaChunk> {
    let raw = car
        .get(name)
        .with_context(|| format!("module `{name}` missing from resource.car"))?;
    let chunk = LuaChunk::parse(raw).with_context(|| format!("failed to parse `{name}`"))?;
    let rt = chunk.serialize()?;
    if rt.as_slice() != raw {
        bail!("round-trip mismatch on unmodified `{name}`");
    }
    Ok(chunk)
}

fn proto_has_str(proto: &LuaProto, s: &str) -> bool {
    proto.consts.iter().any(|c| c.as_str() == Some(s))
}

fn proto_has_num(proto: &LuaProto, n: f64) -> bool {
    proto.consts.iter().any(|c| c.as_num() == Some(n))
}

fn find_str_const(proto: &LuaProto, s: &str) -> Option<u32> {
    proto
        .consts
        .iter()
        .position(|c| c.as_str() == Some(s))
        .map(|i| i as u32)
}

fn find_num_const(proto: &LuaProto, n: f64) -> Option<u32> {
    proto
        .consts
        .iter()
        .position(|c| c.as_num() == Some(n))
        .map(|i| i as u32)
}

fn find_subproto_mut<'a, F>(proto: &'a mut LuaProto, pred: &F) -> Option<&'a mut LuaProto>
where
    F: Fn(&LuaProto) -> bool,
{
    for sub in &mut proto.protos {
        if pred(sub) {
            return Some(sub);
        }
        if let Some(deep) = find_subproto_mut(sub, pred) {
            return Some(deep);
        }
    }
    None
}

fn patch_main_global_bool(proto: &mut LuaProto, global_name: &str, value: bool) -> Result<()> {
    for i in 1..proto.code.len() {
        let sg = proto.code[i];
        if opcode(sg) == Op::SetGlobal as u32
            && proto
                .consts
                .get(op_bx(sg) as usize)
                .and_then(|c| c.as_str())
                == Some(global_name)
        {
            let prev = proto.code[i - 1];
            if opcode(prev) == Op::LoadBool as u32 {
                let reg = op_a(prev);
                proto.code[i - 1] = enc_abc(Op::LoadBool, reg, u32::from(value), 0);
                return Ok(());
            }
        }
    }
    bail!("main.lu: SETGLOBAL `{global_name}` pattern not found")
}

fn patch_auth_get_platform(auth_proto: &mut LuaProto) -> Result<()> {
    let gp = find_subproto_mut(auth_proto, &|p| {
        proto_has_str(p, "simulator") && proto_has_str(p, "environment")
    })
    .context("lib.auth.getPlatformName signature not found")?;
    let k_sim = find_str_const(gp, "simulator").context("`simulator` const missing")?;
    gp.code = vec![
        enc_abx(Op::LoadK, 0, k_sim),
        enc_abc(Op::Return, 0, 2, 0),
    ];
    Ok(())
}

fn patch_control_gpg_gate(ctrl_proto: &mut LuaProto) -> Result<()> {
    let ci = find_subproto_mut(ctrl_proto, &|p| {
        proto_has_str(p, "GOOGLE_PC") && proto_has_str(p, "lib.control.control_gpg")
    })
    .context("lib.control._control_master.initAll signature not found")?;

    for i in 0..ci.code.len().saturating_sub(5) {
        if opcode(ci.code[i]) == Op::GetGlobal as u32
            && ci
                .consts
                .get(op_bx(ci.code[i]) as usize)
                .and_then(|c| c.as_str())
                == Some("GOOGLE_PC")
            && opcode(ci.code[i + 1]) == Op::Test as u32
            && opcode(ci.code[i + 2]) == Op::Jmp as u32
            && ci.code[i + 3..ci.code.len().min(i + 8)].iter().any(|&ins| {
                opcode(ins) == Op::LoadK as u32
                    && ci
                        .consts
                        .get(op_bx(ins) as usize)
                        .and_then(|c| c.as_str())
                        == Some("lib.control.control_gpg")
            })
        {
            ci.code[i + 2] = enc_asbx(Op::Jmp, 0, 0);
            return Ok(());
        }
    }
    bail!("lib.control._control_master GOOGLE_PC gate pattern not found")
}

fn patch_yookassa_platform(yk_proto: &mut LuaProto) -> Result<()> {
    let k_android = find_str_const(yk_proto, "android").context("yookassa `android` missing")?;
    for i in 0..yk_proto.code.len().saturating_sub(5) {
        let g = yk_proto.code[i];
        let gt = yk_proto.code[i + 1];
        let lk = yk_proto.code[i + 2];
        let cl = yk_proto.code[i + 3];
        let idx = yk_proto.code[i + 4];
        let is_system = opcode(g) == Op::GetGlobal as u32
            && yk_proto.consts.get(op_bx(g) as usize).and_then(|c| c.as_str()) == Some("system");
        let is_getinfo = opcode(gt) == Op::GetTable as u32
            && op_c(gt) >= 256
            && yk_proto
                .consts
                .get((op_c(gt) - 256) as usize)
                .and_then(|c| c.as_str())
                == Some("getInfo");
        let is_plat = opcode(lk) == Op::LoadK as u32
            && yk_proto.consts.get(op_bx(lk) as usize).and_then(|c| c.as_str())
                == Some("platform");
        if is_system
            && is_getinfo
            && is_plat
            && opcode(cl) == Op::Call as u32
            && opcode(idx) == Op::GetTable as u32
        {
            let dst = op_a(g);
            yk_proto.code[i] = enc_abx(Op::LoadK, dst, k_android);
            let noop = enc_abc(Op::Move, dst, dst, 0);
            yk_proto.code[i + 1] = noop;
            yk_proto.code[i + 2] = noop;
            yk_proto.code[i + 3] = noop;
            return Ok(());
        }
    }
    bail!("lib.shop.yookassa_logic system.getInfo('platform') pattern not found")
}

fn patch_loading_hide_button(ll_proto: &mut LuaProto) -> Result<()> {
    let ll91 = find_subproto_mut(ll_proto, &|p| {
        proto_has_str(p, "main_menu")
            && proto_has_str(p, "isHideButton")
            && proto_has_str(p, "TEST_BUILD")
            && proto_has_str(p, "simulator")
    })
    .context("lib.loading.loading_list step 91% subproto not found")?;

    for i in 0..ll91.code.len().saturating_sub(15) {
        if opcode(ll91.code[i]) != Op::GetGlobal as u32
            || ll91
                .consts
                .get(op_bx(ll91.code[i]) as usize)
                .and_then(|c| c.as_str())
                != Some("TEST_BUILD")
        {
            continue;
        }
        // Check this TEST_BUILD precedes `environment` + `isHideButton`
        let window_end = (i + 28).min(ll91.code.len());
        let has_sim = ll91.code[i..window_end].iter().any(|&ins| {
            opcode(ins) == Op::Eq as u32
                && op_c(ins) >= 256
                && ll91
                    .consts
                    .get((op_c(ins) - 256) as usize)
                    .and_then(|c| c.as_str())
                    == Some("simulator")
        });
        if !has_sim {
            continue;
        }
        if let Some(rel_hide) = ll91.code[i..window_end].iter().position(|&ins| {
            opcode(ins) == Op::SetTable as u32
                && op_b(ins) >= 256
                && ll91
                    .consts
                    .get((op_b(ins) - 256) as usize)
                    .and_then(|c| c.as_str())
                    == Some("isHideButton")
        }) {
            let hide_idx = i + rel_hide;
            for j in hide_idx..=(hide_idx + 4).min(ll91.code.len() - 1) {
                if opcode(ll91.code[j]) == Op::Jmp as u32 {
                    let sbx = (j - i) as i32;
                    ll91.code[i] = enc_asbx(Op::Jmp, 0, sbx);
                    return Ok(());
                }
            }
        }
    }
    bail!("lib.loading.loading_list isHideButton lock pattern not found")
}

fn patch_profile_caps(prof_proto: &mut LuaProto, caps_val: f64) -> Result<()> {
    {
        let get_caps = find_subproto_mut(prof_proto, &|p| {
            proto_has_str(p, "capsInfo") && proto_has_str(p, "cipherToNum")
        })
        .context("lib.profile.getCaps signature not found")?;
        let k_caps = get_caps.add_num_const(caps_val);
        get_caps.code = vec![
            enc_abx(Op::LoadK, 0, k_caps),
            enc_abc(Op::Return, 0, 2, 0),
        ];
    }
    {
        let spend_caps = find_subproto_mut(prof_proto, &|p| {
            proto_has_str(p, "getCaps")
                && proto_has_str(p, "setCaps")
                && proto_has_str(p, "math")
                && proto_has_str(p, "max")
        })
        .context("lib.profile.spendCaps signature not found")?;
        spend_caps.code = vec![enc_abc(Op::Return, 0, 1, 0)];
    }
    Ok(())
}

fn patch_profile_premium(prof_proto: &mut LuaProto, pm_proto: &mut LuaProto) -> Result<()> {
    let is_prem = find_subproto_mut(prof_proto, &|p| {
        proto_has_str(p, "PREMIUM_APK")
            && proto_has_str(p, "PREMIUM")
            && proto_has_str(p, "checkPremiumAfk")
    })
    .context("lib.profile.isPremium signature not found")?;
    is_prem.code = vec![
        enc_abc(Op::LoadBool, 0, 1, 0),
        enc_abc(Op::Return, 0, 2, 0),
    ];

    // Match isPremium(type) specifically: only its extra-tier branch reads specialPurchases
    // and validates the prem2 purchase ids against the login cache code.
    let pm_is_prem = find_subproto_mut(pm_proto, &|p| {
        proto_has_str(p, "specialPurchases")
            && proto_has_str(p, "prem2Id")
            && proto_has_str(p, "prem2MailId")
            && proto_has_str(p, "login")
            && proto_has_str(p, "CACHE_CODE2")
    })
    .context("lib.managers.premium_manager.isPremium signature not found")?;
    let k_zero = find_num_const(pm_is_prem, 0.0).context("0.0 const missing")?;
    pm_is_prem.code = vec![
        enc_abc(Op::LoadBool, 0, 1, 0),
        enc_abx(Op::LoadK, 1, k_zero),
        enc_abc(Op::Return, 0, 3, 0),
    ];
    Ok(())
}

fn patch_shop_bypass(
    srv_proto: &mut LuaProto,
    shop_v2_proto: &mut LuaProto,
    auth_proto: &mut LuaProto,
    msc_proto: &mut LuaProto,
) -> Result<()> {
    // 1) lib.config.server_config.lu: drop isShopAuth/isAuth/isLoadInapp keys in shop_access table
    let mut patched_srv = false;
    for i in 0..srv_proto.code.len().saturating_sub(5) {
        if opcode(srv_proto.code[i]) == Op::NewTable as u32
            && opcode(srv_proto.code[i + 1]) == Op::SetTable as u32
            && opcode(srv_proto.code[i + 2]) == Op::SetTable as u32
            && opcode(srv_proto.code[i + 3]) == Op::SetTable as u32
            && opcode(srv_proto.code[i + 4]) == Op::SetTable as u32
        {
            let k1 = op_b(srv_proto.code[i + 1]);
            let k2 = op_b(srv_proto.code[i + 2]);
            let k3 = op_b(srv_proto.code[i + 3]);
            let k4 = op_b(srv_proto.code[i + 4]);
            let s = |rk: u32| -> Option<&str> {
                if rk >= 256 {
                    srv_proto
                        .consts
                        .get((rk - 256) as usize)
                        .and_then(|c| c.as_str())
                } else {
                    None
                }
            };
            if s(k1) == Some("isShopAuth")
                && s(k2) == Some("isAuth")
                && s(k3) == Some("isLoadInapp")
                && s(k4) == Some("shop_access")
            {
                let reg = op_a(srv_proto.code[i]);
                let noop = enc_abc(Op::Move, reg, reg, 0);
                srv_proto.code[i + 1] = noop;
                srv_proto.code[i + 2] = noop;
                srv_proto.code[i + 3] = noop;
                patched_srv = true;
                break;
            }
        }
    }
    if !patched_srv {
        bail!("lib.config.server_config shop_access pattern not found");
    }

    // 2) lib.shop.shop_v2_partial_logic wrapper referencing checkReconnectNeeded
    let wrapper = find_subproto_mut(shop_v2_proto, &|p| {
        proto_has_str(p, "checkReconnectNeeded")
            && p.code.len() >= 10
            && opcode(p.code[0]) == Op::GetGlobal as u32
            && opcode(p.code[p.code.len() - 4]) == Op::GetUpval as u32
    })
    .context("lib.shop.shop_v2_partial_logic wrapper signature not found")?;
    let ret_pos = wrapper
        .code
        .iter()
        .rposition(|&ins| opcode(ins) == Op::GetUpval as u32)
        .context("shop_v2 wrapper GETUPVAL not found")?;
    wrapper.code[0] = enc_asbx(Op::Jmp, 0, (ret_pos - 1) as i32);

    // 3) lib.auth.checkReconnectNeeded
    let chk_rec = find_subproto_mut(auth_proto, &|p| {
        proto_has_str(p, "getReconnectReason") && proto_has_str(p, "server_reconnect")
    })
    .context("lib.auth.checkReconnectNeeded signature not found")?;
    chk_rec.code = vec![
        enc_abc(Op::LoadBool, 0, 0, 0),
        enc_abc(Op::Return, 0, 2, 0),
    ];

    // 4) master_saves_controller licensing init
    let lic_init = find_subproto_mut(msc_proto, &|p| {
        proto_has_str(p, "masterServer")
            && proto_has_str(p, "licensing")
            && proto_has_str(p, "ANDROID")
    })
    .context("master_saves_controller licensing init signature not found")?;
    if opcode(lic_init.code.get(2).copied().unwrap_or(0)) != Op::GetGlobal as u32 {
        bail!("master_saves_controller licensing opcode layout mismatch");
    }
    lic_init.code[2] = enc_abc(Op::Return, 0, 1, 0);
    Ok(())
}

fn rk_const_str<'a>(proto: &'a LuaProto, rk: u32) -> Option<&'a str> {
    if rk & 0x100 != 0 {
        proto
            .consts
            .get((rk & 0xFF) as usize)
            .and_then(|c| c.as_str())
    } else {
        None
    }
}

/// Turn every real-money in-app purchase into a Caps purchase.
///
/// `buyInapp` is called on the in-app product object (`main.inapp:get(id)`),
/// so `self.cents` carries the original fiat price in cents. The function is
/// replaced with a local flow that checks the Caps balance, spends Caps and
/// grants the product through `complete`, never contacting the store.
///
/// `runBuyInapp` is patched to skip its multiplayer/load guard and its
/// YooKassa RF branch so the local Caps flow is always used (offline too).
///
/// `initAll` shows the Caps amount instead of the localized fiat price.
fn patch_inapp_to_caps(inapp_method: &mut LuaProto, inapp_logic: &mut LuaProto) -> Result<()> {
    patch_buy_inapp_caps(inapp_method)?;
    patch_run_buy_inapp_caps(inapp_method)?;
    patch_inapp_price_display(inapp_logic)?;
    Ok(())
}

fn buy_inapp_already_caps(p: &LuaProto) -> bool {
    p.code.len() == 70
        && opcode(p.code[0]) == Op::GetTable as u32
        && op_a(p.code[0]) == 2
        && op_b(p.code[0]) == 0
        && rk_const_str(p, op_c(p.code[0])) == Some("cents")
}

fn patch_buy_inapp_caps(inapp_method: &mut LuaProto) -> Result<()> {
    let buy = find_subproto_mut(inapp_method, &|p| {
        proto_has_str(p, "newInfoObj")
            && proto_has_str(p, "addInfoObj")
            && proto_has_str(p, "nickname")
            && proto_has_str(p, "purchaseTest")
            && proto_has_str(p, "purshaceRF")
            && proto_has_str(p, "HUAWEI")
    })
    .context("lib.inapp.method.buyInapp signature not found")?;

    if buy_inapp_already_caps(buy) {
        return Ok(());
    }

    let k_cents = buy.add_str_const("cents");
    let k_hundred = buy.add_num_const(100.0);
    let k_one = buy.add_num_const(1.0);
    let k_main = buy.add_str_const("main");
    let k_profile = buy.add_str_const("profile");
    let k_get_caps = buy.add_str_const("getCaps");
    let k_interface = buy.add_str_const("interface");
    let k_open = buy.add_str_const("open");
    let k_id = buy.add_str_const("id");
    let k_message = buy.add_str_const("message");
    let k_title = buy.add_str_const("title");
    let k_strings = buy.add_str_const("strings");
    let k_warning = buy.add_str_const("warning");
    let k_text = buy.add_str_const("text");
    let k_not_enough = buy.add_str_const("iNotHaveCaps");
    let k_new_info = buy.add_str_const("newInfoObj");
    let k_add_info = buy.add_str_const("addInfoObj");
    let k_info = buy.add_str_const("info");
    let k_is_change_name = buy.add_str_const("isChangeName");
    let k_nickname = buy.add_str_const("nickname");
    let k_edit = buy.add_str_const("edit");
    let k_name_new = buy.add_str_const("nameNew");
    let k_save = buy.add_str_const("save");
    let k_game = buy.add_str_const("game");
    let k_inapp_obj = buy.add_str_const("inappObj");
    let k_spend_caps = buy.add_str_const("spendCaps");
    let k_complete = buy.add_str_const("complete");

    if [
        k_cents,
        k_main,
        k_profile,
        k_get_caps,
        k_interface,
        k_open,
        k_id,
        k_message,
        k_title,
        k_strings,
        k_warning,
        k_text,
        k_not_enough,
        k_new_info,
        k_add_info,
        k_info,
        k_is_change_name,
        k_nickname,
        k_edit,
        k_name_new,
        k_save,
        k_game,
        k_inapp_obj,
        k_spend_caps,
        k_complete,
    ]
    .into_iter()
    .any(|k| k >= 256)
    {
        bail!("buyInapp constant index overflow (>= 256)");
    }

    // Equivalent Lua:
    //   local price = self.cents or 100
    //   if price < 1 then price = 1 end
    //   if main.profile:getCaps() < price then
    //     main.interface:open({id = "message", title = strings.warning,
    //                          text = strings.iNotHaveCaps})
    //     return
    //   end
    //   data = data or {}
    //   local info = self:newInfoObj(data)
    //   if info then self:addInfoObj({info = info}) end
    //   if data.isChangeName and data.nickname then
    //     main.profile:edit("nameNew", data.nickname)
    //     main.profile:save()
    //   end
    //   main.game:save()
    //   data.inappObj = self
    //   data.info = info
    //   main.profile:spendCaps(price)
    //   self:complete(data)
    buy.code = vec![
        enc_abc(Op::GetTable, 2, 0, rk_k(k_cents)),
        enc_abc(Op::Test, 2, 0, 1),
        enc_asbx(Op::Jmp, 0, 1),
        enc_abx(Op::LoadK, 2, k_hundred),
        enc_abc(Op::Lt, 0, 2, rk_k(k_one)),
        enc_asbx(Op::Jmp, 0, 1),
        enc_abx(Op::LoadK, 2, k_one),
        enc_abc(Op::GetGlobal, 3, 0, k_main),
        enc_abc(Op::GetTable, 3, 3, rk_k(k_profile)),
        enc_abc(Op::SelfOp, 3, 3, rk_k(k_get_caps)),
        enc_abc(Op::Call, 3, 2, 2),
        enc_abc(Op::Lt, 0, 3, 2),
        enc_asbx(Op::Jmp, 0, 13),
        enc_abc(Op::GetGlobal, 4, 0, k_main),
        enc_abc(Op::GetTable, 4, 4, rk_k(k_interface)),
        enc_abc(Op::SelfOp, 4, 4, rk_k(k_open)),
        enc_abc(Op::NewTable, 6, 0, 3),
        enc_abc(Op::SetTable, 6, rk_k(k_id), rk_k(k_message)),
        enc_abc(Op::GetGlobal, 7, 0, k_strings),
        enc_abc(Op::GetTable, 7, 7, rk_k(k_warning)),
        enc_abc(Op::SetTable, 6, rk_k(k_title), 7),
        enc_abc(Op::GetGlobal, 7, 0, k_strings),
        enc_abc(Op::GetTable, 7, 7, rk_k(k_not_enough)),
        enc_abc(Op::SetTable, 6, rk_k(k_text), 7),
        enc_abc(Op::Call, 4, 3, 1),
        enc_abc(Op::Return, 0, 1, 0),
        enc_abc(Op::Test, 1, 0, 1),
        enc_asbx(Op::Jmp, 0, 2),
        enc_abc(Op::NewTable, 4, 0, 0),
        enc_abc(Op::Move, 1, 4, 0),
        enc_abc(Op::SelfOp, 4, 0, rk_k(k_new_info)),
        enc_abc(Op::Move, 6, 1, 0),
        enc_abc(Op::Call, 4, 3, 2),
        enc_abc(Op::Test, 4, 0, 0),
        enc_asbx(Op::Jmp, 0, 4),
        enc_abc(Op::SelfOp, 5, 0, rk_k(k_add_info)),
        enc_abc(Op::NewTable, 7, 0, 1),
        enc_abc(Op::SetTable, 7, rk_k(k_info), 4),
        enc_abc(Op::Call, 5, 3, 1),
        enc_abc(Op::GetTable, 5, 1, rk_k(k_is_change_name)),
        enc_abc(Op::Test, 5, 0, 0),
        enc_asbx(Op::Jmp, 0, 13),
        enc_abc(Op::GetTable, 5, 1, rk_k(k_nickname)),
        enc_abc(Op::Test, 5, 0, 0),
        enc_asbx(Op::Jmp, 0, 10),
        enc_abc(Op::GetGlobal, 5, 0, k_main),
        enc_abc(Op::GetTable, 5, 5, rk_k(k_profile)),
        enc_abc(Op::SelfOp, 5, 5, rk_k(k_edit)),
        enc_abx(Op::LoadK, 7, k_name_new),
        enc_abc(Op::GetTable, 8, 1, rk_k(k_nickname)),
        enc_abc(Op::Call, 5, 4, 1),
        enc_abc(Op::GetGlobal, 5, 0, k_main),
        enc_abc(Op::GetTable, 5, 5, rk_k(k_profile)),
        enc_abc(Op::SelfOp, 5, 5, rk_k(k_save)),
        enc_abc(Op::Call, 5, 2, 1),
        enc_abc(Op::GetGlobal, 5, 0, k_main),
        enc_abc(Op::GetTable, 5, 5, rk_k(k_game)),
        enc_abc(Op::SelfOp, 5, 5, rk_k(k_save)),
        enc_abc(Op::Call, 5, 2, 1),
        enc_abc(Op::SetTable, 1, rk_k(k_inapp_obj), 0),
        enc_abc(Op::SetTable, 1, rk_k(k_info), 4),
        enc_abc(Op::GetGlobal, 5, 0, k_main),
        enc_abc(Op::GetTable, 5, 5, rk_k(k_profile)),
        enc_abc(Op::SelfOp, 5, 5, rk_k(k_spend_caps)),
        enc_abc(Op::Move, 7, 2, 0),
        enc_abc(Op::Call, 5, 3, 1),
        enc_abc(Op::SelfOp, 5, 0, rk_k(k_complete)),
        enc_abc(Op::Move, 7, 1, 0),
        enc_abc(Op::Call, 5, 3, 1),
        enc_abc(Op::Return, 0, 1, 0),
    ];
    buy.maxstacksize = buy.maxstacksize.max(9);
    buy.nlines = 0;
    buy.lineinfo.clear();
    Ok(())
}

fn patch_run_buy_inapp_caps(inapp_method: &mut LuaProto) -> Result<()> {
    let run = find_subproto_mut(inapp_method, &|p| {
        proto_has_str(p, "checkRunBuyInapp")
            && proto_has_str(p, "inappObj")
            && proto_has_str(p, "openInappRF")
            && proto_has_str(p, "buyInapp")
    })
    .context("lib.inapp.method.runBuyInapp signature not found")?;

    // 1) Skip `checkRunBuyInapp` (multiplayer auth / product load guard):
    //    offline profiles are not authorized for the real store but the
    //    Caps flow is fully local.
    let check_idx = run
        .code
        .iter()
        .position(|&ins| {
            opcode(ins) == Op::SelfOp as u32
                && rk_const_str(run, op_c(ins)) == Some("checkRunBuyInapp")
        })
        .context("runBuyInapp checkRunBuyInapp call not found")?;
    if let Some(guard_test) = (check_idx + 1..(check_idx + 6).min(run.code.len()))
        .find(|&i| opcode(run.code[i]) == Op::Test as u32)
    {
        if opcode(*run.code.get(guard_test + 1).context("guard JMP missing")?) != Op::Jmp as u32
            || opcode(*run.code.get(guard_test + 2).context("guard RETURN missing")?)
                != Op::Return as u32
        {
            bail!("runBuyInapp guard layout mismatch");
        }
        let guard_target = guard_test + 3;
        run.code[guard_test] =
            enc_asbx(Op::Jmp, 0, guard_target as i32 - guard_test as i32 - 1);
    }

    // 2) Never take the YooKassa `openInappRF` branch: jump straight to
    //    `self:buyInapp(data)`.
    let open_idx = run
        .code
        .iter()
        .position(|&ins| {
            opcode(ins) == Op::SelfOp as u32 && rk_const_str(run, op_c(ins)) == Some("openInappRF")
        })
        .context("runBuyInapp openInappRF call not found")?;
    if let Some(rf_test) = (open_idx.saturating_sub(5)..open_idx)
        .rev()
        .find(|&i| opcode(run.code[i]) == Op::Test as u32)
    {
        let buy_idx = (open_idx + 1..run.code.len())
            .find(|&i| {
                let ins = run.code[i];
                opcode(ins) == Op::SelfOp as u32 && rk_const_str(run, op_c(ins)) == Some("buyInapp")
            })
            .context("runBuyInapp buyInapp call not found")?;
        run.code[rf_test] = enc_asbx(Op::Jmp, 0, buy_idx as i32 - rf_test as i32 - 1);
    }
    Ok(())
}

fn patch_inapp_price_display(inapp_logic: &mut LuaProto) -> Result<()> {
    let init_all = find_subproto_mut(inapp_logic, &|p| {
        proto_has_str(p, "_initAll")
            && proto_has_str(p, "table")
            && proto_has_str(p, "getProductId")
            && proto_has_str(p, "productId")
    })
    .context("lib.inapp.initAll signature not found")?;

    let k_cents = init_all.add_str_const("cents");
    let k_localized = init_all.add_str_const("localizedPrice");
    let k_tostring = init_all.add_str_const("tostring");
    let k_hundred = init_all.add_num_const(100.0);

    let product_set_idx = init_all
        .code
        .iter()
        .position(|&ins| {
            opcode(ins) == Op::SetTable as u32
                && rk_const_str(init_all, op_b(ins)) == Some("productId")
        })
        .context("initAll productId assignment not found")?;

    if init_all.code.get(product_set_idx + 1).is_some_and(|&ins| {
        opcode(ins) == Op::GetTable as u32
            && op_a(ins) == 6
            && op_b(ins) == 5
            && rk_const_str(init_all, op_c(ins)) == Some("cents")
    }) {
        return Ok(());
    }

    let mut injected = vec![
        enc_abc(Op::GetTable, 6, 5, rk_k(k_cents)),
        enc_abc(Op::Test, 6, 0, 1),
        enc_asbx(Op::Jmp, 0, 1),
        enc_abx(Op::LoadK, 6, k_hundred),
        enc_abc(Op::GetGlobal, 7, 0, k_tostring),
        enc_abc(Op::Move, 8, 6, 0),
        enc_abc(Op::Call, 7, 2, 2),
        enc_abc(Op::SetTable, 5, rk_k(k_localized), 7),
    ];
    init_all
        .code
        .splice(product_set_idx + 1..product_set_idx + 1, injected.drain(..));
    init_all.maxstacksize = init_all.maxstacksize.max(9);
    Ok(())
}

fn patch_grant_belaz(game_proto: &mut LuaProto) -> Result<()> {
    let gs = find_subproto_mut(game_proto, &|p| {
        proto_has_str(p, "main")
            && proto_has_str(p, "inventory")
            && proto_has_str(p, "checkResumeCurrent")
            && proto_has_str(p, "openPremiumAdUI")
            && proto_has_num(p, 0.0)
            && proto_has_num(p, 1.0)
    })
    .context("lib.game.start signature not found")?;

    if gs.code.is_empty() || opcode(*gs.code.last().unwrap()) != Op::Return as u32 {
        bail!("lib.game.start does not end with RETURN");
    }
    if gs.maxstacksize < 11 {
        gs.maxstacksize = 11;
    }

    let k_main = find_str_const(gs, "main").context("`main` const missing")?;
    let k_zero = find_num_const(gs, 0.0).context("`0.0` const missing")?;
    let k_one = find_num_const(gs, 1.0).context("`1.0` const missing")?;
    let k_inv = find_str_const(gs, "inventory").context("`inventory` const missing")?;

    let k_count = gs.add_str_const("getEveryWhereItemCount");
    let k_id = gs.add_str_const("id");
    let k_belaz = gs.add_str_const("belaz");
    let k_belaz_dmg = gs.add_str_const("belaz_damaged");
    let k_add = gs.add_str_const("addItemInfo");
    let k_info = gs.add_str_const("info");
    if [k_main, k_zero, k_one, k_inv, k_count, k_id, k_belaz, k_belaz_dmg, k_add, k_info]
        .into_iter()
        .any(|k| k >= 256)
    {
        bail!("lib.game.start constant index overflow (>= 256)");
    }

    let tail = [
        enc_abx(Op::GetGlobal, 5, k_main),
        enc_abc(Op::GetTable, 5, 5, rk_k(k_inv)),
        enc_abc(Op::SelfOp, 5, 5, rk_k(k_count)),
        enc_abc(Op::NewTable, 7, 0, 1),
        enc_abc(Op::SetTable, 7, rk_k(k_id), rk_k(k_belaz)),
        enc_abc(Op::Call, 5, 3, 2),
        enc_abc(Op::Eq, 0, 5, rk_k(k_zero)),
        enc_asbx(Op::Jmp, 0, 18),
        enc_abx(Op::GetGlobal, 5, k_main),
        enc_abc(Op::GetTable, 5, 5, rk_k(k_inv)),
        enc_abc(Op::SelfOp, 5, 5, rk_k(k_count)),
        enc_abc(Op::NewTable, 7, 0, 1),
        enc_abc(Op::SetTable, 7, rk_k(k_id), rk_k(k_belaz_dmg)),
        enc_abc(Op::Call, 5, 3, 2),
        enc_abc(Op::Eq, 0, 5, rk_k(k_zero)),
        enc_asbx(Op::Jmp, 0, 10),
        enc_abx(Op::GetGlobal, 5, k_main),
        enc_abc(Op::GetTable, 5, 5, rk_k(k_inv)),
        enc_abc(Op::SelfOp, 5, 5, rk_k(k_add)),
        enc_abc(Op::NewTable, 7, 0, 1),
        enc_abc(Op::NewTable, 8, 2, 0),
        enc_abx(Op::LoadK, 9, k_belaz),
        enc_abx(Op::LoadK, 10, k_one),
        enc_abc(Op::SetList, 8, 2, 1),
        enc_abc(Op::SetTable, 7, rk_k(k_info), 8),
        enc_abc(Op::Call, 5, 3, 1),
        enc_abc(Op::Return, 0, 1, 0),
    ];
    let pop_ret = gs.code.len() - 1;
    gs.code.truncate(pop_ret);
    gs.code.extend_from_slice(&tail);
    gs.nlines = 0;
    gs.lineinfo.clear();
    Ok(())
}

fn patch_unbreakable_belaz(tr: &mut LuaProto) -> Result<()> {
    let k_tpl = find_str_const(tr, "template").context("transport `template` missing")?;
    let k_repair = find_str_const(tr, "repair").context("transport `repair` missing")?;
    let k_dmax = find_str_const(tr, "durabilityMax").context("transport `durabilityMax` missing")?;
    let k_onekm = find_str_const(tr, "oneKmTransport").context("transport `oneKmTransport` missing")?;
    let k_broke = find_str_const(tr, "broke").context("transport `broke` missing")?;
    let k_truck = find_str_const(tr, "truck").context("transport `truck` missing")?;
    let k_vehicle = find_str_const(tr, "vehicle").context("transport `vehicle` missing")?;
    let k_belaz = find_str_const(tr, "belaz").context("transport `belaz` missing")?;
    let k_rem_tags = find_str_const(tr, "removeTags").context("transport `removeTags` missing")?;
    let k_rep_tag =
        find_str_const(tr, "repairable_transport").context("transport `repairable_transport` missing")?;

    let mut belaz_start = None;
    for i in 0..tr.code.len().saturating_sub(4) {
        if opcode(tr.code[i]) == Op::LoadK as u32
            && op_bx(tr.code[i]) == k_belaz
            && opcode(tr.code[i + 2]) == Op::SetTable as u32
            && op_b(tr.code[i + 2]) == rk_k(k_tpl)
            && op_c(tr.code[i + 2]) == rk_k(k_truck)
        {
            belaz_start = Some(i);
            break;
        }
    }
    let start = belaz_start.context("transport.lu `belaz` entry signature not found")?;
    let win_end = (start + 130).min(tr.code.len());

    let mut pos_dmax = None;
    let mut pos_repair = None;
    let mut pos_onekm = None;
    let mut pos_broke = None;
    let tbl_reg = op_a(tr.code[start + 2]);

    for i in start..win_end {
        let ins = tr.code[i];
        if opcode(ins) != Op::SetTable as u32 || op_a(ins) != tbl_reg {
            continue;
        }
        let kb = op_b(ins);
        if kb == rk_k(k_dmax) && pos_dmax.is_none() {
            pos_dmax = Some(i);
        } else if kb == rk_k(k_repair) && pos_repair.is_none() {
            pos_repair = Some(i);
        } else if kb == rk_k(k_onekm) && pos_onekm.is_none() {
            pos_onekm = Some(i);
        } else if kb == rk_k(k_broke) && pos_broke.is_none() {
            pos_broke = Some(i);
            break;
        }
    }

    let p_dmax = pos_dmax.context("belaz durabilityMax SetTable missing")?;
    let p_repair = pos_repair.context("belaz repair SetTable missing")?;
    let p_onekm = pos_onekm.context("belaz oneKmTransport SetTable missing")?;
    let p_broke = pos_broke.context("belaz broke SetTable missing")?;

    if p_dmax < 1 || p_repair < 1 || p_onekm < 3 || p_broke < p_onekm + 9 {
        bail!("belaz instruction layout out of expected sequence");
    }

    let noop = enc_abc(Op::Move, tbl_reg, tbl_reg, 0);
    // template = "vehicle" (instead of durabilityMax)
    let tmp_reg = op_a(tr.code[p_dmax - 1]);
    tr.code[p_dmax - 1] = enc_abx(Op::LoadK, tmp_reg, k_vehicle);
    tr.code[p_dmax] = enc_abc(Op::SetTable, tbl_reg, rk_k(k_tpl), tmp_reg);

    // repair = false
    let rep_reg = op_c(tr.code[p_repair]);
    tr.code[p_repair - 1] = enc_abc(Op::LoadBool, rep_reg, 0, 0);

    // noop oneKmTransport block, emit removeTags = { "repairable_transport" }, noop broke block
    for slot in &mut tr.code[p_onekm - 3..=p_onekm] {
        *slot = noop;
    }
    tr.code[p_onekm + 1] = enc_abc(Op::NewTable, 4, 1, 0);
    tr.code[p_onekm + 2] = enc_abx(Op::LoadK, 5, k_rep_tag);
    tr.code[p_onekm + 3] = enc_abc(Op::SetList, 4, 1, 1);
    tr.code[p_onekm + 4] = enc_abx(Op::LoadK, 5, k_rem_tags);
    tr.code[p_onekm + 5] = enc_abc(Op::SetTable, tbl_reg, 5, 4);
    for slot in &mut tr.code[p_broke - 3..=p_broke] {
        *slot = noop;
    }
    Ok(())
}

pub fn verify_patch_targets(car: &CarArchive) -> Result<()> {
    for name in [
        "main.lu",
        "lib.auth.auth.lu",
        "lib.profile.lu",
        "lib.managers.premium_manager.lu",
        "lib.config.server_config.lu",
        "lib.shop.shop_v2_partial_logic.lu",
        "lib.shop.shop_logic.lu",
        "lib.inapp.method.inapp_method.lu",
        "lib.inapp.inapp_logic.lu",
        "lib.multiplayer.master.master_saves_controller.lu",
        "lib.game.lu",
        "lib.items.obj_list.transport.lu",
        "lib.control._control_master.lu",
        "lib.shop.yookassa_logic.lu",
        "lib.loading.loading_list.lu",
    ] {
        let _ = parse_checked(car, name)?;
    }
    Ok(())
}

pub fn apply_patches(car: &mut CarArchive, cfg: &PatchConfig) -> Result<PatchReport> {
    let size_t_bytes: u8 = match cfg.word_size_bits {
        32 => 4,
        64 => 8,
        other => bail!("invalid word_size_bits {other} (expected 32 or 64)"),
    };

    let mut applied = Vec::new();
    let mut warnings = Vec::new();

    let mut main_chunk = parse_checked(car, "main.lu")?;
    let mut auth_chunk = parse_checked(car, "lib.auth.auth.lu")?;
    let mut profile_chunk = parse_checked(car, "lib.profile.lu")?;
    let mut prem_mgr_chunk = parse_checked(car, "lib.managers.premium_manager.lu")?;
    let mut srv_cfg_chunk = parse_checked(car, "lib.config.server_config.lu")?;
    let mut shop_v2_chunk = parse_checked(car, "lib.shop.shop_v2_partial_logic.lu")?;
    let mut inapp_method_chunk = parse_checked(car, "lib.inapp.method.inapp_method.lu")?;
    let mut inapp_logic_chunk = parse_checked(car, "lib.inapp.inapp_logic.lu")?;
    let mut msc_chunk = parse_checked(car, "lib.multiplayer.master.master_saves_controller.lu")?;
    let mut game_chunk = parse_checked(car, "lib.game.lu")?;
    let mut transport_chunk = parse_checked(car, "lib.items.obj_list.transport.lu")?;
    let mut ctrl_chunk = parse_checked(car, "lib.control._control_master.lu")?;
    let mut yookassa_chunk = parse_checked(car, "lib.shop.yookassa_logic.lu")?;
    let mut loading_list_chunk = parse_checked(car, "lib.loading.loading_list.lu")?;

    let mut touched = [false; 15];

    if cfg.desktop_mode && cfg.target == PatchTarget::PcDesktop {
        match (
            patch_main_global_bool(&mut main_chunk.proto, "WINDOWS", true),
            patch_main_global_bool(&mut main_chunk.proto, "IS_SEND_INCIDENTS_TO_SERVER", false),
        ) {
            (Ok(()), Ok(())) => touched[0] = true,
            (Err(e), _) | (_, Err(e)) => warnings.push(format!("main.lu desktop patch skipped: {e}")),
        }
        if let Err(e) = patch_auth_get_platform(&mut auth_chunk.proto) {
            warnings.push(format!("auth simulator patch skipped: {e}"));
        } else {
            touched[1] = true;
        }
        if let Err(e) = patch_control_gpg_gate(&mut ctrl_chunk.proto) {
            warnings.push(format!("control_gpg patch skipped: {e}"));
        } else {
            touched[9] = true;
        }
        if let Err(e) = patch_yookassa_platform(&mut yookassa_chunk.proto) {
            warnings.push(format!("yookassa win32 patch skipped: {e}"));
        } else {
            touched[10] = true;
        }
        if let Err(e) = patch_loading_hide_button(&mut loading_list_chunk.proto) {
            warnings.push(format!("menu unlock patch skipped: {e}"));
        } else {
            touched[11] = true;
        }
        applied.push(
            "desktop_mode (WINDOWS=true, auth=simulator, PC keyboard/mouse, yookassa + menu fix)"
                .to_string(),
        );
    } else if cfg.target == PatchTarget::Android {
        if let Err(e) = patch_main_global_bool(&mut main_chunk.proto, "IS_SEND_INCIDENTS_TO_SERVER", false) {
            warnings.push(format!("android incident telemetry patch skipped: {e}"));
        } else {
            touched[0] = true;
        }
        if cfg.disable_gpgs {
            if let Err(e) = patch_auth_get_platform(&mut auth_chunk.proto) {
                warnings.push(format!("android no_gpgs auth patch skipped: {e}"));
            } else {
                touched[1] = true;
                applied.push(
                    "no_gpgs (Google Play Games auth disabled -> offline simulator profile)"
                        .to_string(),
                );
            }
        }
    }

    if let Some(caps_val) = cfg.caps {
        match patch_profile_caps(&mut profile_chunk.proto, caps_val) {
            Ok(()) => {
                touched[2] = true;
                applied.push(format!("caps ({caps_val:.0})"));
            }
            Err(e) => warnings.push(format!("caps patch skipped: {e}")),
        }
    }

    if cfg.premium {
        match patch_profile_premium(&mut profile_chunk.proto, &mut prem_mgr_chunk.proto) {
            Ok(()) => {
                touched[2] = true;
                touched[3] = true;
                applied.push("premium (Basic + Extra)".to_string());
            }
            Err(e) => warnings.push(format!("premium patch skipped: {e}")),
        }
    }

    if cfg.shop_bypass {
        match patch_shop_bypass(
            &mut srv_cfg_chunk.proto,
            &mut shop_v2_chunk.proto,
            &mut auth_chunk.proto,
            &mut msc_chunk.proto,
        ) {
            Ok(()) => {
                touched[4] = true;
                touched[5] = true;
                touched[1] = true;
                touched[6] = true;
                applied.push("shop_bypass (offline shop + GPGS/licensing bypass)".to_string());
            }
            Err(e) => warnings.push(format!("shop_bypass patch skipped: {e}")),
        }
    }

    if cfg.caps_iap {
        match patch_inapp_to_caps(&mut inapp_method_chunk.proto, &mut inapp_logic_chunk.proto) {
            Ok(()) => {
                touched[12] = true;
                touched[13] = true;
                applied.push("caps_iap (real-money purchases cost Caps)".to_string());
            }
            Err(e) => warnings.push(format!("caps_iap patch skipped: {e}")),
        }
    }

    if cfg.grant_belaz {
        match patch_grant_belaz(&mut game_chunk.proto) {
            Ok(()) => {
                touched[7] = true;
                applied.push("grant_belaz (one-time BelAZ grant on load/new game)".to_string());
            }
            Err(e) => warnings.push(format!("grant_belaz patch skipped: {e}")),
        }
    }

    if cfg.unbreakable_belaz {
        match patch_unbreakable_belaz(&mut transport_chunk.proto) {
            Ok(()) => {
                touched[8] = true;
                applied.push("unbreakable_belaz (no durability/wear)".to_string());
            }
            Err(e) => warnings.push(format!("unbreakable_belaz patch skipped: {e}")),
        }
    }

    let chunks_with_names = [
        ("main.lu", main_chunk, touched[0]),
        ("lib.auth.auth.lu", auth_chunk, touched[1]),
        ("lib.profile.lu", profile_chunk, touched[2]),
        ("lib.managers.premium_manager.lu", prem_mgr_chunk, touched[3]),
        ("lib.config.server_config.lu", srv_cfg_chunk, touched[4]),
        ("lib.shop.shop_v2_partial_logic.lu", shop_v2_chunk, touched[5]),
        ("lib.inapp.method.inapp_method.lu", inapp_method_chunk, touched[12]),
        ("lib.inapp.inapp_logic.lu", inapp_logic_chunk, touched[13]),
        ("lib.multiplayer.master.master_saves_controller.lu", msc_chunk, touched[6]),
        ("lib.game.lu", game_chunk, touched[7]),
        ("lib.items.obj_list.transport.lu", transport_chunk, touched[8]),
        ("lib.control._control_master.lu", ctrl_chunk, touched[9]),
        ("lib.shop.yookassa_logic.lu", yookassa_chunk, touched[10]),
        ("lib.loading.loading_list.lu", loading_list_chunk, touched[11]),
    ];

    let mut modules_patched = 0usize;
    for (name, chunk, is_touched) in chunks_with_names {
        if is_touched || size_t_bytes != 4 {
            let bytes = chunk.serialize_with_size_t(size_t_bytes)?;
            car.set(name, bytes);
            if is_touched {
                modules_patched += 1;
            }
        }
    }

    if size_t_bytes != 4 {
        for (_name, data) in &mut car.entries {
            if let Ok(parsed) = LuaChunk::parse(data) {
                if parsed.header[8] != size_t_bytes {
                    *data = parsed.serialize_with_size_t(size_t_bytes)?;
                }
            }
        }
    }

    Ok(PatchReport {
        applied,
        warnings,
        modules_patched,
        total_modules: car.entries.len(),
    })
}
