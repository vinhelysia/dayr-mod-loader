"""
Save-preserving Android APK packager, 16KB/4B aligner, and APK v1+v2 signer for Geiger Mod Loader.
Accepts either an official .xapk (merging split APKs dynamically) or a standalone .apk,
replaces assets/resource.car with the supplied patched CAR, optionally bundles enabled mods
into assets/mods/, and signs with a persistent PKCS#12 keystore so updates keep existing saves.
"""

from __future__ import annotations

import argparse
import datetime
import glob
import hashlib
import io
import json
import os
import shutil
import struct
import subprocess
import tempfile
import zipfile
from pathlib import Path

from cryptography import x509
from cryptography.hazmat.primitives import hashes, serialization
from cryptography.hazmat.primitives.asymmetric import padding, rsa
from cryptography.hazmat.primitives.serialization import pkcs12
from cryptography.x509.oid import NameOID

KEYSTORE_PASS = b"dayrmod"
KEY_ALIAS = "dayrmod"


def find_jarsigner(explicit: str | None) -> Path:
    if explicit:
        p = Path(explicit)
        if p.is_file():
            return p
        raise FileNotFoundError(f"jarsigner not found at {p}")

    which_js = shutil.which("jarsigner")
    if which_js:
        return Path(which_js)

    candidates: list[str] = []
    java_home = os.environ.get("JAVA_HOME")
    if java_home:
        candidates.append(str(Path(java_home) / "bin" / "jarsigner.exe"))
        candidates.append(str(Path(java_home) / "bin" / "jarsigner"))

    for pattern in [
        r"C:\Program Files\Java\*\bin\jarsigner.exe",
        r"C:\Program Files\Eclipse Adoptium\*\bin\jarsigner.exe",
        r"C:\Program Files\Microsoft\*\bin\jarsigner.exe",
        "/usr/bin/jarsigner",
    ]:
        candidates.extend(sorted(glob.glob(pattern), reverse=True))

    for c in candidates:
        cp = Path(c)
        if cp.is_file():
            return cp

    raise FileNotFoundError(
        "jarsigner not found on PATH or standard JDK directories (required for Android APK v1+v2 signing)"
    )


def _read_axml_strings(buf: bytes, pos: int) -> list[str]:
    ctype, hsz, csz = struct.unpack_from("<HHI", buf, pos)
    assert ctype == 0x0001
    scount, stcount, flags, sstart, _ = struct.unpack_from("<IIIII", buf, pos + 8)
    is_utf8 = bool(flags & 0x100)
    offs = struct.unpack_from(f"<{scount}I", buf, pos + hsz)
    base = pos + sstart
    out = []
    for o in offs:
        p = base + o
        if is_utf8:
            b0 = buf[p]
            p += 2 if (b0 & 0x80) else 1
            b1 = buf[p]
            if b1 & 0x80:
                slen = ((b1 & 0x7F) << 8) | buf[p + 1]
                p += 2
            else:
                slen = b1
                p += 1
            out.append(buf[p : p + slen].decode("utf-8"))
        else:
            u0 = struct.unpack_from("<H", buf, p)[0]
            p += 2
            if u0 & 0x8000:
                u1 = struct.unpack_from("<H", buf, p)[0]
                p += 2
                slen = ((u0 & 0x7FFF) << 16) | u1
            else:
                slen = u0
            out.append(buf[p : p + slen * 2].decode("utf-16le"))
    return out


def patch_manifest_standalone(axml: bytes) -> bytes:
    """Strip split-APK enforcement attributes and vending.splits meta-data for standalone install."""
    rtype, rhsz, rcsz = struct.unpack_from("<HHI", axml, 0)
    assert rtype == 0x0003 and rhsz == 8 and rcsz == len(axml)

    out = bytearray(axml[:8])
    strings: list[str] = []
    res_ids: list[int] = []
    pos = 8
    skip_next_end_metadata = False

    strip_manifest_attrs = {"requiredSplitTypes", "splitTypes", "isSplitRequired"}
    strip_manifest_rids = {0x0101064E, 0x0101064F, 0x01010591}
    strip_metadata_names = {
        "com.android.vending.splits.required",
        "com.android.vending.splits",
        "com.android.vending.derived.apk.id",
    }
    strip_provider_names = {
        "com.google.android.gms.games.provider.PlayGamesInitProvider",
        "com.my.target.common.MyTargetContentProvider",
        "com.yandex.mobile.ads.core.initializer.MobileAdsInitializeProvider",
        "com.facebook.internal.FacebookInitProvider",
        "com.applovin.sdk.AppLovinInitProvider",
        "io.appmetrica.analytics.internal.PreloadInfoContentProvider",
        "com.google.android.gms.ads.MobileAdsInitProvider",
        "com.adjust.sdk.SystemLifecycleContentProvider",
    }

    rid_large_heap = 0x0101035A
    pool_flags = 0
    scan_pos = 8
    while scan_pos + 8 <= len(axml):
        sct, shsz, scsz = struct.unpack_from("<HHI", axml, scan_pos)
        if sct == 0x0001:
            strings = _read_axml_strings(axml, scan_pos)
            pool_flags = struct.unpack_from("<I", axml, scan_pos + 16)[0]
        elif sct == 0x0180:
            cnt = (scsz - shsz) // 4
            res_ids = list(struct.unpack_from(f"<{cnt}I", axml, scan_pos + shsz))
            break
        scan_pos += scsz

    large_heap_idx = -1
    pool_mutated = False
    for i, r in enumerate(res_ids):
        if r == rid_large_heap:
            large_heap_idx = i
            break
    if large_heap_idx < 0:
        for i, r in enumerate(res_ids):
            if r in strip_manifest_rids and i < len(strings):
                large_heap_idx = i
                res_ids[i] = rid_large_heap
                strings[i] = "largeHeap"
                pool_mutated = True
                break

    while pos + 8 <= len(axml):
        ctype, hsz, csz = struct.unpack_from("<HHI", axml, pos)
        chunk = axml[pos : pos + csz]

        if skip_next_end_metadata:
            assert ctype == 0x0103, f"Expected END_ELEMENT after stripped element, got 0x{ctype:04x}"
            _, tag_idx = struct.unpack_from("<II", chunk, 16)
            assert strings[tag_idx] in ("meta-data", "provider")
            skip_next_end_metadata = False
            pos += csz
            continue

        if ctype == 0x0001:
            if pool_mutated:
                out.extend(_serialize_res_string_pool(strings, pool_flags & ~0x01))
            else:
                out.extend(chunk)
        elif ctype == 0x0180:
            new_rchunk = bytearray(chunk[:hsz])
            if res_ids:
                new_rchunk.extend(struct.pack(f"<{len(res_ids)}I", *res_ids))
            struct.pack_into("<I", new_rchunk, 4, len(new_rchunk))
            out.extend(new_rchunk)
        elif ctype == 0x0102:
            _, name_idx = struct.unpack_from("<II", chunk, 16)
            attr_start, attr_sz, attr_cnt, id_idx, cls_idx, sty_idx = struct.unpack_from("<HHHHHH", chunk, 24)
            tag = strings[name_idx]

            if tag == "manifest":
                assert id_idx == 0 and cls_idx == 0 and sty_idx == 0
                kept_attrs = bytearray()
                kept_cnt = 0
                for i in range(attr_cnt):
                    ao = 16 + attr_start + i * attr_sz
                    attr_bytes = chunk[ao : ao + attr_sz]
                    _, aname_idx, _, _, _, _, _ = struct.unpack_from("<IIIHBBI", attr_bytes, 0)
                    aname = strings[aname_idx]
                    rid = res_ids[aname_idx] if aname_idx < len(res_ids) else 0
                    if aname in strip_manifest_attrs or rid in strip_manifest_rids:
                        continue
                    kept_attrs.extend(attr_bytes)
                    kept_cnt += 1
                new_chunk = (
                    bytearray(chunk[: 16 + attr_start])
                    + kept_attrs
                    + bytearray(chunk[16 + attr_start + attr_cnt * attr_sz :])
                )
                struct.pack_into("<I", new_chunk, 4, len(new_chunk))
                struct.pack_into("<H", new_chunk, 28, kept_cnt)
                out.extend(new_chunk)
            elif tag == "application" and attr_sz == 20 and large_heap_idx >= 0:
                android_ns_idx = -1
                has_large_heap = False
                for i in range(attr_cnt):
                    ao = 16 + attr_start + i * attr_sz
                    ns, aname_idx = struct.unpack_from("<II", chunk, ao)
                    rid = res_ids[aname_idx] if aname_idx < len(res_ids) else 0
                    if rid != 0 and ns != 0xFFFFFFFF and android_ns_idx < 0:
                        android_ns_idx = ns
                    if rid == rid_large_heap:
                        has_large_heap = True
                kept_attrs = bytearray()
                kept_cnt = 0
                inserted_lh = False
                lh_bytes = (
                    struct.pack("<IIIHBBI", android_ns_idx, large_heap_idx, 0xFFFFFFFF, 8, 0, 0x12, 0xFFFFFFFF)
                    if android_ns_idx >= 0
                    else b""
                )
                for i in range(attr_cnt):
                    ao = 16 + attr_start + i * attr_sz
                    attr_bytes = bytearray(chunk[ao : ao + attr_sz])
                    _, aname_idx = struct.unpack_from("<II", attr_bytes, 0)
                    rid = res_ids[aname_idx] if aname_idx < len(res_ids) else 0
                    if not has_large_heap and not inserted_lh and lh_bytes and (rid == 0 or rid > rid_large_heap):
                        kept_attrs.extend(lh_bytes)
                        kept_cnt += 1
                        inserted_lh = True
                    if rid == rid_large_heap:
                        struct.pack_into("<IHBBI", attr_bytes, 8, 0xFFFFFFFF, 8, 0, 0x12, 0xFFFFFFFF)
                    kept_attrs.extend(attr_bytes)
                    kept_cnt += 1
                if not has_large_heap and not inserted_lh and lh_bytes:
                    kept_attrs.extend(lh_bytes)
                    kept_cnt += 1
                new_chunk = (
                    bytearray(chunk[: 16 + attr_start])
                    + kept_attrs
                    + bytearray(chunk[16 + attr_start + attr_cnt * attr_sz :])
                )
                struct.pack_into("<I", new_chunk, 4, len(new_chunk))
                struct.pack_into("<H", new_chunk, 28, kept_cnt)
                out.extend(new_chunk)
            elif tag in ("meta-data", "provider"):
                drop = False
                target_names = strip_metadata_names if tag == "meta-data" else strip_provider_names
                for i in range(attr_cnt):
                    ao = 16 + attr_start + i * attr_sz
                    _, aname_idx, _, _, _, atype, adata = struct.unpack_from("<IIIHBBI", chunk, ao)
                    if strings[aname_idx] == "name" and atype == 3 and strings[adata] in target_names:
                        next_off = pos + csz
                        if next_off + 8 <= len(axml) and struct.unpack_from("<H", axml, next_off)[0] == 0x0103:
                            drop = True
                        break
                if drop:
                    skip_next_end_metadata = True
                else:
                    out.extend(chunk)
            else:
                out.extend(chunk)
        else:
            out.extend(chunk)
        pos += csz

    assert not skip_next_end_metadata and pos == len(axml)
    struct.pack_into("<I", out, 4, len(out))
    return bytes(out)


def _parse_res_string_pool(buf: bytes, pos: int) -> tuple[list[str], int, int]:
    ctype, hsz, csz = struct.unpack_from("<HHI", buf, pos)
    assert ctype == 0x0001
    scount, stcount, flags, sstart, _ = struct.unpack_from("<IIIII", buf, pos + 8)
    assert stcount == 0 and (flags & 0x100) != 0
    offs = struct.unpack_from(f"<{scount}I", buf, pos + hsz)
    base = pos + sstart
    strs = []
    for o in offs:
        p = base + o
        b0 = buf[p]
        p += 2 if (b0 & 0x80) else 1
        b1 = buf[p]
        if b1 & 0x80:
            slen = ((b1 & 0x7F) << 8) | buf[p + 1]
            p += 2
        else:
            slen = b1
            p += 1
        strs.append(buf[p : p + slen].decode("utf-8"))
    return strs, flags, csz


def _enc_len_utf8(n: int) -> bytes:
    if n < 0x80:
        return bytes([n])
    return bytes([((n >> 8) & 0x7F) | 0x80, n & 0xFF])


def _enc_len_utf16(n: int) -> bytes:
    if n < 0x8000:
        return struct.pack("<H", n)
    return struct.pack("<HH", 0x8000 | ((n >> 16) & 0x7FFF), n & 0xFFFF)


def _serialize_res_string_pool(strs: list[str], flags: int = 0x100) -> bytes:
    utf8 = (flags & 0x100) != 0
    offs = []
    data = bytearray()
    for s in strs:
        offs.append(len(data))
        u16 = s.encode("utf-16-le")
        u16_len = len(u16) // 2
        if utf8:
            u8 = s.encode("utf-8")
            data.extend(_enc_len_utf8(u16_len))
            data.extend(_enc_len_utf8(len(u8)))
            data.extend(u8)
            data.append(0)
        else:
            data.extend(_enc_len_utf16(u16_len))
            data.extend(u16)
            data.extend(b"\x00\x00")
    while len(data) % 4 != 0:
        data.append(0)
    hsz = 28
    sstart = hsz + 4 * len(strs)
    csz = sstart + len(data)
    out = bytearray(struct.pack("<HHIIIIII", 0x0001, hsz, csz, len(strs), 0, flags, sstart, 0))
    if offs:
        out.extend(struct.pack(f"<{len(offs)}I", *offs))
    out.extend(data)
    return bytes(out)


def _parse_arsc_package(arsc: bytes) -> dict:
    ttype, thsz, tcsz = struct.unpack_from("<HHI", arsc, 0)
    assert ttype == 0x0002 and tcsz == len(arsc)
    pkg_cnt = struct.unpack_from("<I", arsc, 8)[0]
    assert pkg_cnt == 1
    pos = thsz
    gstrs, gflags, gcsz = _parse_res_string_pool(arsc, pos)
    pos += gcsz

    ptype, phsz, pcsz = struct.unpack_from("<HHI", arsc, pos)
    assert ptype == 0x0200 and pos + pcsz == len(arsc)
    pkg_hdr = bytearray(arsc[pos : pos + phsz])
    p2 = pos + phsz
    _, _, tcsz_pool = struct.unpack_from("<HHI", arsc, p2)
    type_strs_raw = arsc[p2 : p2 + tcsz_pool]
    p2 += tcsz_pool
    kstrs, kflags, kcsz = _parse_res_string_pool(arsc, p2)
    p2 += kcsz

    chunks = []
    while p2 + 8 <= pos + pcsz:
        c2, h2, s2 = struct.unpack_from("<HHI", arsc, p2)
        chunks.append((c2, h2, arsc[p2 : p2 + s2]))
        p2 += s2
    assert p2 == pos + pcsz
    return {
        "table_hdr": arsc[:thsz],
        "gstrs": gstrs,
        "gflags": gflags,
        "pkg_hdr": pkg_hdr,
        "type_strs_raw": type_strs_raw,
        "kstrs": kstrs,
        "kflags": kflags,
        "chunks": chunks,
    }


def merge_arsc(base_arsc: bytes, split_arscs: list[bytes]) -> bytes:
    """Merge RES_TABLE_TYPE chunks from config splits (en, mdpi) into base resources.arsc."""
    base = _parse_arsc_package(base_arsc)
    base_gstrs = base["gstrs"]
    base_kstrs = base["kstrs"]
    g_map = {s: i for i, s in enumerate(base_gstrs)}
    k_map = {s: i for i, s in enumerate(base_kstrs)}

    def get_or_add(lst: list[str], idx_map: dict[str, int], s: str) -> int:
        idx = idx_map.get(s)
        if idx is None:
            idx = len(lst)
            lst.append(s)
            idx_map[s] = idx
        return idx

    spec_by_tid: dict[int, tuple[int, bytearray]] = {}
    out_chunks: list[bytearray] = []
    for ctype, hsz, raw in base["chunks"]:
        mut = bytearray(raw)
        out_chunks.append(mut)
        if ctype == 0x0202:
            tid = mut[8]
            ecnt = struct.unpack_from("<I", mut, 12)[0]
            spec_by_tid[tid] = (ecnt, mut)

    for sp_bytes in split_arscs:
        sp = _parse_arsc_package(sp_bytes)
        g_remap = [get_or_add(base_gstrs, g_map, s) for s in sp["gstrs"]]
        k_remap = [get_or_add(base_kstrs, k_map, s) for s in sp["kstrs"]]

        for ctype, hsz, raw in sp["chunks"]:
            if ctype == 0x0202:
                tid = raw[8]
                sp_ecnt = struct.unpack_from("<I", raw, 12)[0]
                base_ecnt, base_spec = spec_by_tid[tid]
                assert sp_ecnt <= base_ecnt
                for i in range(sp_ecnt):
                    bflag = struct.unpack_from("<I", base_spec, 16 + 4 * i)[0]
                    sflag = struct.unpack_from("<I", raw, 16 + 4 * i)[0]
                    struct.pack_into("<I", base_spec, 16 + 4 * i, bflag | sflag)
            elif ctype == 0x0201:
                tid = raw[8]
                tflags = raw[9]
                assert tflags == 0, f"Sparse TYPE chunk unsupported (tid={tid}, flags={tflags})"
                sp_ecnt, entries_start = struct.unpack_from("<II", raw, 12)
                base_ecnt, _ = spec_by_tid[tid]
                assert sp_ecnt <= base_ecnt

                hdr = bytearray(raw[:hsz])
                offs = list(struct.unpack_from(f"<{sp_ecnt}I", raw, hsz))
                edata = bytearray(raw[entries_start:])

                for off in offs:
                    if off == 0xFFFFFFFF:
                        continue
                    esize, eflags, key_idx = struct.unpack_from("<HHI", edata, off)
                    struct.pack_into("<I", edata, off + 4, k_remap[key_idx])
                    if (eflags & 0x0001) == 0:
                        _, _, dtype, vdata = struct.unpack_from("<HBBI", edata, off + esize)
                        if dtype == 0x03:
                            struct.pack_into("<I", edata, off + esize + 4, g_remap[vdata])
                    else:
                        _, count = struct.unpack_from("<II", edata, off + 8)
                        mpos = off + esize
                        for _ in range(count):
                            _, _, dtype, vdata = struct.unpack_from("<HBBI", edata, mpos + 4)
                            if dtype == 0x03:
                                struct.pack_into("<I", edata, mpos + 8, g_remap[vdata])
                            mpos += 12

                padded_offs = offs + [0xFFFFFFFF] * (base_ecnt - sp_ecnt)
                new_entries_start = hsz + 4 * base_ecnt
                assert new_entries_start == entries_start + 4 * (base_ecnt - sp_ecnt)
                new_chunk = bytearray(hdr)
                new_chunk.extend(struct.pack(f"<{base_ecnt}I", *padded_offs))
                new_chunk.extend(edata)
                struct.pack_into("<I", new_chunk, 4, len(new_chunk))
                struct.pack_into("<II", new_chunk, 12, base_ecnt, new_entries_start)
                out_chunks.append(new_chunk)
            else:
                out_chunks.append(bytearray(raw))

    new_gpool = _serialize_res_string_pool(base_gstrs, base["gflags"])
    new_kpool = _serialize_res_string_pool(base_kstrs, base["kflags"])

    pkg_hdr = base["pkg_hdr"]
    pkg_body = base["type_strs_raw"] + new_kpool + b"".join(bytes(c) for c in out_chunks)
    pkg_total = len(pkg_hdr) + len(pkg_body)
    struct.pack_into("<I", pkg_hdr, 4, pkg_total)

    table_hdr = bytearray(base["table_hdr"])
    total_sz = len(table_hdr) + len(new_gpool) + pkg_total
    struct.pack_into("<I", table_hdr, 4, total_sz)
    return bytes(table_hdr) + new_gpool + bytes(pkg_hdr) + pkg_body


def ensure_keystore(keystore_path: Path) -> tuple[rsa.RSAPrivateKey, bytes]:
    if not keystore_path.exists():
        keystore_path.parent.mkdir(parents=True, exist_ok=True)
        key = rsa.generate_private_key(public_exponent=65537, key_size=2048)
        subject = issuer = x509.Name([x509.NameAttribute(NameOID.COMMON_NAME, "DayR Offline Mod")])
        now = datetime.datetime.now(datetime.timezone.utc)
        cert = (
            x509.CertificateBuilder()
            .subject_name(subject)
            .issuer_name(issuer)
            .public_key(key.public_key())
            .serial_number(x509.random_serial_number())
            .not_valid_before(now - datetime.timedelta(days=1))
            .not_valid_after(now + datetime.timedelta(days=365 * 25))
            .sign(key, hashes.SHA256())
        )
        p12_bytes = pkcs12.serialize_key_and_certificates(
            name=KEY_ALIAS.encode("utf-8"),
            key=key,
            cert=cert,
            cas=None,
            encryption_algorithm=serialization.BestAvailableEncryption(KEYSTORE_PASS),
        )
        keystore_path.write_bytes(p12_bytes)

    p12_data = keystore_path.read_bytes()
    key, cert, _ = pkcs12.load_key_and_certificates(p12_data, KEYSTORE_PASS)
    assert isinstance(key, rsa.RSAPrivateKey) and cert is not None
    return key, cert.public_bytes(serialization.Encoding.DER)


def is_sig_entry(name: str) -> bool:
    if name == "stamp-cert-sha256":
        return True
    if name.startswith("META-INF/"):
        upper = name.upper()
        if upper == "META-INF/MANIFEST.MF" or upper.endswith((".SF", ".RSA", ".DSA", ".EC")):
            return True
    return False


def collect_mod_entries(mods_dir: Path | None) -> list[tuple[str, bytes]]:
    if not mods_dir or not mods_dir.is_dir():
        return []
    out: list[tuple[str, bytes]] = []
    for root, dirs, files in os.walk(mods_dir):
        # Skip disabled mod directories cleanly
        dirs[:] = sorted(d for d in dirs if not d.endswith(".disabled"))
        rel_root = Path(root).relative_to(mods_dir)
        for fname in sorted(files):
            if fname.endswith(".disabled"):
                continue
            if rel_root == Path(".") and fname.lower() == "readme.md":
                continue
            full = Path(root) / fname
            arc_rel = (rel_root / fname).as_posix() if rel_root != Path(".") else fname
            out.append((f"assets/mods/{arc_rel}", full.read_bytes()))
    return out


def detect_pairip_in_apk(zf: zipfile.ZipFile) -> str | None:
    for name in zf.namelist():
        lower = name.lower()
        if "libpairipcore.so" in lower or lower.startswith("assets/pairip/") or "/pairip/" in lower:
            return f"native/asset marker: {name}"
    if "AndroidManifest.xml" in zf.namelist():
        axml = zf.read("AndroidManifest.xml")
        if len(axml) >= 16:
            rtype, rhsz, rcsz = struct.unpack_from("<HHI", axml, 0)
            if rtype == 0x0003 and rhsz == 8 and rcsz == len(axml):
                pos = 8
                while pos + 8 <= len(axml):
                    ctype, _hsz, csz = struct.unpack_from("<HHI", axml, pos)
                    if csz < 8 or pos + csz > len(axml):
                        break
                    if ctype == 0x0001:
                        for s in _read_axml_strings(axml, pos):
                            low = s.lower()
                            if (
                                s == "com.gm_shaber.dayrpremium"
                                or low.startswith("com.pairip.")
                                or "pairip" in low
                                or "LicenseActivity" in s
                            ):
                                return f"manifest marker: {s}"
                        break
                    pos += csz
    return None


def collect_native_plugin_libs(native_libs_dir: Path | None) -> dict[str, bytes]:
    roots: list[Path] = []
    if native_libs_dir is not None:
        roots.append(native_libs_dir)
    default_root = Path(__file__).resolve().parent.parent / "assets" / "android_native"
    roots.append(default_root)
    for root in roots:
        if not root.is_dir():
            continue
        out: dict[str, bytes] = {}
        for abi in ("arm64-v8a", "armeabi-v7a"):
            for fname in ("libplugin.geiger_native.so", "libplugin.dayr_native.so"):
                so_file = root / abi / fname
                if so_file.is_file():
                    out[abi] = so_file.read_bytes()
                    break
        if out:
            return out
    return {}


def build_unsigned_apk(
    source_path: Path,
    patched_car: bytes,
    mods_dir: Path | None,
    out_unsigned_apk: Path,
    native_libs_dir: Path | None = None,
) -> int:
    mod_entries = collect_mod_entries(mods_dir)
    mod_names = {arc for arc, _ in mod_entries}
    native_plugins = collect_native_plugin_libs(native_libs_dir)
    seen_names: set[str] = set()

    with zipfile.ZipFile(source_path, "r") as zsrc:
        names = set(zsrc.namelist())
        base_entry_name = next(
            (
                cand
                for cand in (
                    "com.gm_shaber.dayr.apk",
                    "com.gm_shaber.dayrpremium.apk",
                    "base.apk",
                )
                if cand in names
            ),
            None,
        )

        if base_entry_name is not None:
            base_raw = zsrc.read(base_entry_name)
            manifest = {}
            if "manifest.json" in names:
                manifest = json.loads(zsrc.read("manifest.json").decode("utf-8"))
            split_files = [item["file"] for item in manifest.get("split_apks", [])]
            if not split_files:
                split_files = [n for n in zsrc.namelist() if n.endswith(".apk")]

            # Pick base + arm64_v8a (or armeabi_v7a) + preloadedAssets + primary en locale + mdpi
            extra_splits: list[str] = []
            for preferred in [
                "config.arm64_v8a.apk",
                "config.armeabi_v7a.apk",
                "config.en.apk",
                "config.mdpi.apk",
                "preloadedAssets.apk",
            ]:
                if preferred in split_files and preferred != base_entry_name:
                    extra_splits.append(preferred)

            split_zips = [zipfile.ZipFile(io.BytesIO(zsrc.read(sf)), "r") for sf in extra_splits]
            try:
                with zipfile.ZipFile(io.BytesIO(base_raw), "r") as zbase:
                    for zchk in [zbase, *split_zips]:
                        hit = detect_pairip_in_apk(zchk)
                        if hit is not None:
                            raise RuntimeError(
                                f"Google Play Pairip protection detected ({hit}). "
                                "Paid Day R Premium APKs redirect repacked Android APKs to Google Play on launch. "
                                "Use a free Day R Survival (com.gm_shaber.dayr) .xapk/.apk with the launcher's "
                                "'Unlock Basic Premium & Premium Extra' patch enabled instead."
                            )
                    patched_manifest = patch_manifest_standalone(zbase.read("AndroidManifest.xml"))
                    arsc_splits = [
                        sz.read("resources.arsc")
                        for sz in split_zips
                        if "resources.arsc" in sz.namelist()
                    ]
                    merged_arsc = merge_arsc(zbase.read("resources.arsc"), arsc_splits)

                    with zipfile.ZipFile(out_unsigned_apk, "w") as zout:
                        def write_entry(
                            info: zipfile.ZipInfo,
                            data: bytes,
                            force_compress: int | None = None,
                        ) -> None:
                            if info.filename in seen_names:
                                return
                            seen_names.add(info.filename)
                            ctype = info.compress_type if force_compress is None else force_compress
                            zi = zipfile.ZipInfo(info.filename, date_time=info.date_time)
                            zi.compress_type = ctype
                            zi.external_attr = info.external_attr
                            if ctype == zipfile.ZIP_DEFLATED:
                                zout.writestr(zi, data, compress_type=zipfile.ZIP_DEFLATED, compresslevel=6)
                            else:
                                zout.writestr(zi, data, compress_type=zipfile.ZIP_STORED)

                        for info in zbase.infolist():
                            if info.is_dir() or is_sig_entry(info.filename) or info.filename in mod_names:
                                continue
                            if info.filename == "AndroidManifest.xml":
                                write_entry(info, patched_manifest)
                            elif info.filename == "resources.arsc":
                                write_entry(info, merged_arsc, force_compress=zipfile.ZIP_STORED)
                            elif info.filename == "assets/resource.car":
                                write_entry(info, patched_car)
                            else:
                                write_entry(info, zbase.read(info.filename))

                        for zsp in split_zips:
                            for info in zsp.infolist():
                                if (
                                    info.is_dir()
                                    or is_sig_entry(info.filename)
                                    or info.filename in ("AndroidManifest.xml", "resources.arsc")
                                    or info.filename in mod_names
                                ):
                                    continue
                                write_entry(info, zsp.read(info.filename))

                        for arc_name, raw_bytes in mod_entries:
                            seen_names.add(arc_name)
                            zi = zipfile.ZipInfo(arc_name, date_time=(2026, 1, 1, 0, 0, 0))
                            zi.compress_type = zipfile.ZIP_STORED
                            zout.writestr(zi, raw_bytes, compress_type=zipfile.ZIP_STORED)

                        for abi, so_bytes in native_plugins.items():
                            arc_so = f"lib/{abi}/libplugin.geiger_native.so"
                            if (
                                f"lib/{abi}/libcorona.so" in seen_names
                                or f"lib/{abi}/liblua.so" in seen_names
                            ) and arc_so not in seen_names:
                                seen_names.add(arc_so)
                                zi = zipfile.ZipInfo(arc_so, date_time=(2026, 1, 1, 0, 0, 0))
                                zi.compress_type = zipfile.ZIP_STORED
                                zout.writestr(zi, so_bytes, compress_type=zipfile.ZIP_STORED)
            finally:
                for sz in split_zips:
                    sz.close()
        else:
            # Standalone APK source
            hit = detect_pairip_in_apk(zsrc)
            if hit is not None:
                raise RuntimeError(
                    f"Google Play Pairip protection detected ({hit}). "
                    "Paid Premium APKs redirect repacked Android APKs to Google Play on launch. "
                    "Use a free base .xapk/.apk with the launcher's "
                    "'Unlock Basic Premium & Premium Extra' patch enabled instead."
                )
            with zipfile.ZipFile(out_unsigned_apk, "w") as zout:
                for info in zsrc.infolist():
                    if info.is_dir() or is_sig_entry(info.filename) or info.filename in mod_names:
                        continue
                    seen_names.add(info.filename)
                    data = patched_car if info.filename == "assets/resource.car" else zsrc.read(info.filename)
                    zi = zipfile.ZipInfo(info.filename, date_time=info.date_time)
                    zi.compress_type = info.compress_type
                    zi.external_attr = info.external_attr
                    if info.compress_type == zipfile.ZIP_DEFLATED:
                        zout.writestr(zi, data, compress_type=zipfile.ZIP_DEFLATED, compresslevel=6)
                    else:
                        zout.writestr(zi, data, compress_type=zipfile.ZIP_STORED)

                for arc_name, raw_bytes in mod_entries:
                    seen_names.add(arc_name)
                    zi = zipfile.ZipInfo(arc_name, date_time=(2026, 1, 1, 0, 0, 0))
                    zi.compress_type = zipfile.ZIP_STORED
                    zout.writestr(zi, raw_bytes, compress_type=zipfile.ZIP_STORED)

                for abi, so_bytes in native_plugins.items():
                    arc_so = f"lib/{abi}/libplugin.geiger_native.so"
                    if (
                        f"lib/{abi}/libcorona.so" in seen_names
                        or f"lib/{abi}/liblua.so" in seen_names
                    ) and arc_so not in seen_names:
                        seen_names.add(arc_so)
                        zi = zipfile.ZipInfo(arc_so, date_time=(2026, 1, 1, 0, 0, 0))
                        zi.compress_type = zipfile.ZIP_STORED
                        zout.writestr(zi, so_bytes, compress_type=zipfile.ZIP_STORED)

    return len(mod_entries)


def run_jarsigner(jarsigner_exe: Path, keystore_path: Path, apk_path: Path) -> None:
    cmd = [
        str(jarsigner_exe),
        "-keystore",
        str(keystore_path),
        "-storetype",
        "PKCS12",
        "-storepass",
        KEYSTORE_PASS.decode(),
        "-sigalg",
        "SHA256withRSA",
        "-digestalg",
        "SHA-256",
        str(apk_path),
        KEY_ALIAS,
    ]
    res = subprocess.run(cmd, capture_output=True, text=True)
    if res.returncode != 0:
        raise RuntimeError(f"jarsigner failed ({res.returncode}): {res.stdout}\n{res.stderr}")


def find_eocd(data: bytes) -> int:
    min_off = max(0, len(data) - 65535 - 22)
    pos = data.rfind(b"PK\x05\x06", min_off)
    while pos != -1:
        cmt_len = struct.unpack_from("<H", data, pos + 20)[0]
        if pos + 22 + cmt_len == len(data):
            return pos
        pos = data.rfind(b"PK\x05\x06", min_off, pos)
    raise ValueError("EOCD not found")


def zipalign_apk(apk_bytes: bytes) -> bytes:
    eocd_off = find_eocd(apk_bytes)
    disk_no, cd_disk, n_disk, n_tot, cd_size, cd_off, cmt_len = struct.unpack_from(
        "<HHHHIIH", apk_bytes, eocd_off + 4
    )
    cmt = apk_bytes[eocd_off + 22 : eocd_off + 22 + cmt_len]

    out_files = bytearray()
    cd_records = []
    pos = cd_off
    for _ in range(n_tot):
        if apk_bytes[pos : pos + 4] != b"PK\x01\x02":
            raise ValueError("Bad CD entry signature")
        (
            ver_made,
            ver_need,
            flags,
            comp_method,
            mtime,
            mdate,
            crc32,
            comp_size,
            uncomp_size,
            fn_len,
            extra_len,
            fcmt_len,
            disk_start,
            int_attr,
            ext_attr,
            lfh_off,
        ) = struct.unpack_from("<HHHHHHIIIHHHHHII", apk_bytes, pos + 4)
        fn = apk_bytes[pos + 46 : pos + 46 + fn_len]
        cd_extra = apk_bytes[pos + 46 + fn_len : pos + 46 + fn_len + extra_len]
        fcmt = apk_bytes[pos + 46 + fn_len + extra_len : pos + 46 + fn_len + extra_len + fcmt_len]
        pos += 46 + fn_len + extra_len + fcmt_len

        if apk_bytes[lfh_off : lfh_off + 4] != b"PK\x03\x04":
            raise ValueError("Bad LFH signature")
        l_fn_len, l_extra_len = struct.unpack_from("<HH", apk_bytes, lfh_off + 26)
        lfh_hdr_body = apk_bytes[lfh_off + 4 : lfh_off + 30]
        l_fn = apk_bytes[lfh_off + 30 : lfh_off + 30 + l_fn_len]
        l_extra = apk_bytes[lfh_off + 30 + l_fn_len : lfh_off + 30 + l_fn_len + l_extra_len]
        payload_start = lfh_off + 30 + l_fn_len + l_extra_len
        payload = apk_bytes[payload_start : payload_start + comp_size]

        dd = b""
        if flags & 0x0008:
            dd_off = payload_start + comp_size
            if apk_bytes[dd_off : dd_off + 4] == b"PK\x07\x08":
                dd = apk_bytes[dd_off : dd_off + 16]
            else:
                dd = apk_bytes[dd_off : dd_off + 12]

        base_extra = b"" if all(b == 0 for b in l_extra) else l_extra
        new_lfh_off = len(out_files)
        if comp_method == 0:
            name_str = fn.decode("utf-8", "replace")
            align = 16384 if name_str.endswith(".so") else 4
            unpadded_data_off = new_lfh_off + 30 + l_fn_len + len(base_extra)
            rem = unpadded_data_off % align
            pad_len = (align - rem) % align
            new_l_extra = base_extra + (b"\x00" * pad_len)
        else:
            new_l_extra = base_extra

        out_files.extend(b"PK\x03\x04")
        out_files.extend(lfh_hdr_body[:22])
        out_files.extend(struct.pack("<HH", l_fn_len, len(new_l_extra)))
        out_files.extend(l_fn)
        out_files.extend(new_l_extra)
        out_files.extend(payload)
        out_files.extend(dd)

        cd_rec = bytearray(b"PK\x01\x02")
        cd_rec.extend(
            struct.pack(
                "<HHHHHHIIIHHHHHII",
                ver_made,
                ver_need,
                flags,
                comp_method,
                mtime,
                mdate,
                crc32,
                comp_size,
                uncomp_size,
                fn_len,
                extra_len,
                fcmt_len,
                disk_start,
                int_attr,
                ext_attr,
                new_lfh_off,
            )
        )
        cd_rec.extend(fn)
        cd_rec.extend(cd_extra)
        cd_rec.extend(fcmt)
        cd_records.append(bytes(cd_rec))

    new_cd_off = len(out_files)
    new_cd = b"".join(cd_records)
    new_eocd = (
        struct.pack(
            "<4sHHHHIIH",
            b"PK\x05\x06",
            disk_no,
            cd_disk,
            n_disk,
            n_tot,
            len(new_cd),
            new_cd_off,
            cmt_len,
        )
        + cmt
    )
    return bytes(out_files) + new_cd + new_eocd


def lp(blob: bytes) -> bytes:
    return struct.pack("<I", len(blob)) + blob


def v2_chunk_digests(section: bytes) -> list[bytes]:
    out = []
    chunk_sz = 1048576
    if len(section) == 0:
        return out
    for off in range(0, len(section), chunk_sz):
        chunk = section[off : off + chunk_sz]
        h = hashlib.sha256()
        h.update(b"\xa5")
        h.update(struct.pack("<I", len(chunk)))
        h.update(chunk)
        out.append(h.digest())
    return out


def sign_apk_v2(apk_bytes: bytes, key: rsa.RSAPrivateKey, cert_der: bytes) -> bytes:
    eocd_off = find_eocd(apk_bytes)
    cd_off = struct.unpack_from("<I", apk_bytes, eocd_off + 16)[0]

    sec1 = apk_bytes[:cd_off]
    sec3 = apk_bytes[cd_off:eocd_off]
    sec4 = apk_bytes[eocd_off:]

    chunks = v2_chunk_digests(sec1) + v2_chunk_digests(sec3) + v2_chunk_digests(sec4)
    top_h = hashlib.sha256()
    top_h.update(b"\x5a")
    top_h.update(struct.pack("<I", len(chunks)))
    for d in chunks:
        top_h.update(d)
    content_digest = top_h.digest()

    alg_id = 0x0103
    digests_seq = lp(struct.pack("<I", alg_id) + lp(content_digest))
    certs_seq = lp(cert_der)
    attrs_seq = b""
    signed_data = lp(digests_seq) + lp(certs_seq) + lp(attrs_seq)

    sig_bytes = key.sign(signed_data, padding.PKCS1v15(), hashes.SHA256())
    sigs_seq = lp(struct.pack("<I", alg_id) + lp(sig_bytes))
    spki_der = key.public_key().public_bytes(
        serialization.Encoding.DER,
        serialization.PublicFormat.SubjectPublicKeyInfo,
    )
    signer = lp(signed_data) + lp(sigs_seq) + lp(spki_der)
    v2_block_val = lp(lp(signer))

    pair = struct.pack("<QI", 4 + len(v2_block_val), 0x7109871A) + v2_block_val
    base_total = 8 + len(pair) + 8 + 16
    rem = base_total % 4096
    pad_pair = b""
    if rem != 0:
        need = (4096 - rem) % 4096
        if need < 12:
            need += 4096
        pad_val = b"\x00" * (need - 12)
        pad_pair = struct.pack("<QI", 4 + len(pad_val), 0x42726577) + pad_val

    pairs = pair + pad_pair
    block_size_field = len(pairs) + 8 + 16
    signing_block = (
        struct.pack("<Q", block_size_field)
        + pairs
        + struct.pack("<Q", block_size_field)
        + b"APK Sig Block 42"
    )
    assert len(signing_block) % 4096 == 0

    new_cd_off = cd_off + len(signing_block)
    new_sec4 = bytearray(sec4)
    struct.pack_into("<I", new_sec4, 16, new_cd_off)
    return sec1 + signing_block + sec3 + bytes(new_sec4)


def main() -> None:
    parser = argparse.ArgumentParser(description="Package & sign standalone Android Geiger Offline APK")
    parser.add_argument("--source", required=True, help="Official .xapk or .apk path")
    parser.add_argument("--car", required=True, help="Patched resource.car path")
    parser.add_argument("--mods-dir", default="", help="Optional mods directory")
    parser.add_argument("--native-libs-dir", default="", help="Optional directory containing <abi>/libplugin.geiger_native.so")
    parser.add_argument("--keystore", required=True, help="Persistent PKCS#12 keystore path")
    parser.add_argument("--jarsigner", default="", help="Optional jarsigner executable path")
    parser.add_argument("--out", required=True, help="Output signed .apk path")
    args = parser.parse_args()

    source = Path(args.source)
    car_bytes = Path(args.car).read_bytes()
    mods_dir = Path(args.mods_dir) if args.mods_dir else None
    native_libs_dir = Path(args.native_libs_dir) if args.native_libs_dir else None
    keystore = Path(args.keystore)
    out_apk = Path(args.out)

    jarsigner_exe = find_jarsigner(args.jarsigner or None)
    key, cert_der = ensure_keystore(keystore)

    tmp_dir = Path(tempfile.mkdtemp(prefix="dayr_android_"))
    try:
        tmp_apk = tmp_dir / "unsigned.apk"
        bundled_mods = build_unsigned_apk(source, car_bytes, mods_dir, tmp_apk, native_libs_dir)
        run_jarsigner(jarsigner_exe, keystore, tmp_apk)
        aligned = zipalign_apk(tmp_apk.read_bytes())
        signed_v2 = sign_apk_v2(aligned, key, cert_der)
        out_apk.parent.mkdir(parents=True, exist_ok=True)
        out_apk.write_bytes(signed_v2)
        print(f"OK: {out_apk} ({len(signed_v2)} bytes, {bundled_mods} mod files bundled)")
    finally:
        shutil.rmtree(tmp_dir, ignore_errors=True)


if __name__ == "__main__":
    main()
