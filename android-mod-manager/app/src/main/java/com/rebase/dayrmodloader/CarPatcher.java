package com.rebase.dayrmodloader;

import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.nio.ByteBuffer;
import java.nio.ByteOrder;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;

/**
 * Pure-Java Solar2D CAR v1 parser/writer + 32-bit Lua 5.1 bytecode patcher.
 * Applies signature-based Offline No-GPGS & ModLoader v2 injection on-device.
 */
public final class CarPatcher {
    public static final double INFINITE_CAPS_VALUE = 2_147_483_647.0;
    private static final byte[] LUA51_HDR_32 = new byte[]{
            0x1B, 'L', 'u', 'a', 0x51, 0x00, 0x01, 0x04, 0x04, 0x04, 0x08, 0x00
    };

    private static final int OP_MOVE = 0;
    private static final int OP_LOADK = 1;
    private static final int OP_LOADBOOL = 2;
    private static final int OP_GETUPVAL = 4;
    private static final int OP_GETGLOBAL = 5;
    private static final int OP_GETTABLE = 6;
    private static final int OP_SETGLOBAL = 7;
    private static final int OP_SETTABLE = 9;
    private static final int OP_NEWTABLE = 10;
    private static final int OP_SELF = 11;
    private static final int OP_JMP = 22;
    private static final int OP_LT = 24;
    private static final int OP_TEST = 26;
    private static final int OP_CALL = 28;
    private static final int OP_RETURN = 30;

    public static final class PatchResult {
        public final byte[] patchedCar;
        public final String gameVersion;
        public final int modulesPatched;

        public PatchResult(byte[] patchedCar, String gameVersion, int modulesPatched) {
            this.patchedCar = patchedCar;
            this.gameVersion = gameVersion;
            this.modulesPatched = modulesPatched;
        }
    }

    static final class CarArchive {
        final int version;
        final List<String> names = new ArrayList<>();
        final Map<String, byte[]> map = new LinkedHashMap<>();
        byte[] trailer;

        CarArchive(int version, byte[] trailer) {
            this.version = version;
            this.trailer = trailer;
        }

        static CarArchive parse(byte[] raw) throws IOException {
            if (raw.length < 16 || raw[0] != 'r' || raw[1] != 'a' || raw[2] != 'c' || raw[3] != 0x01) {
                throw new IOException("Invalid Solar2D resource.car header");
            }
            ByteBuffer bb = ByteBuffer.wrap(raw).order(ByteOrder.LITTLE_ENDIAN);
            int ver = bb.getInt(4);
            int idxSize = bb.getInt(8);
            int count = bb.getInt(12);
            int pos = 16;
            long maxEnd = 16L + idxSize;

            List<String> entryNames = new ArrayList<>(count);
            List<Integer> dataOffsets = new ArrayList<>(count);
            for (int i = 0; i < count; i++) {
                int tag = bb.getInt(pos);
                if (tag != 1) {
                    throw new IOException("Unexpected CAR index tag " + tag + " at " + pos);
                }
                int dataOff = bb.getInt(pos + 4);
                int nameLen = bb.getInt(pos + 8);
                pos += 12;
                String name = new String(raw, pos, nameLen, StandardCharsets.UTF_8);
                pos += ((nameLen + 4) & ~3);
                entryNames.add(name);
                dataOffsets.add(dataOff);
            }

            CarArchive car = new CarArchive(ver, new byte[0]);
            long highestEnd = pos;
            for (int i = 0; i < count; i++) {
                int off = dataOffsets.get(i);
                int dtag = bb.getInt(off);
                if (dtag != 2) {
                    throw new IOException("Unexpected CAR data tag " + dtag + " for " + entryNames.get(i));
                }
                int blockLen = bb.getInt(off + 4);
                int payloadLen = bb.getInt(off + 8);
                byte[] payload = Arrays.copyOfRange(raw, off + 12, off + 12 + payloadLen);
                car.names.add(entryNames.get(i));
                car.map.put(entryNames.get(i), payload);
                long blockEnd = (long) off + 8L + (long) blockLen;
                if (blockEnd > highestEnd) {
                    highestEnd = blockEnd;
                }
            }
            if (highestEnd < raw.length) {
                car.trailer = Arrays.copyOfRange(raw, (int) highestEnd, raw.length);
            }
            return car;
        }

        void upsert(String name, byte[] data) {
            if (!map.containsKey(name)) {
                names.add(name);
            }
            map.put(name, data);
        }

        byte[] serialize() throws IOException {
            int count = names.size();
            int indexBytes = 4; // count field fits inside idxSize? Wait: match CAR header layout!
            int dirSize = 0;
            List<byte[]> nameBytesList = new ArrayList<>(count);
            for (String n : names) {
                byte[] nb = n.getBytes(StandardCharsets.UTF_8);
                nameBytesList.add(nb);
                dirSize += 12 + ((nb.length + 4) & ~3);
            }
            // In Solar2D CAR v1: header[8..12] is (dirSize + 4) when pos starts at 16 -> first dataOff = 16 + dirSize?
            // Wait: verify from original offset delta cleanly below; standard Solar2D puts data starting at 16 + dirSize (+4 for end tag if any, no: exact header[8] = dirSize + 4? Let's match exact!).
            int firstDataOff = 16 + dirSize;
            int totalData = 0;
            for (String n : names) {
                int len = map.get(n).length;
                int dlenUnaligned = 4 + len;
                int dlenAligned = (dlenUnaligned + 3) & ~3;
                totalData += 8 + dlenAligned;
            }
            byte[] out = new byte[firstDataOff + totalData + trailer.length];
            ByteBuffer bb = ByteBuffer.wrap(out).order(ByteOrder.LITTLE_ENDIAN);
            out[0] = 'r';
            out[1] = 'a';
            out[2] = 'c';
            out[3] = 0x01;
            bb.putInt(4, version);
            bb.putInt(8, dirSize + 4);
            bb.putInt(12, count);

            int dirPos = 16;
            int dataPos = firstDataOff;
            for (int i = 0; i < count; i++) {
                String n = names.get(i);
                byte[] nb = nameBytesList.get(i);
                byte[] payload = map.get(n);
                int dlenUnaligned = 4 + payload.length;
                int dlenAligned = (dlenUnaligned + 3) & ~3;

                bb.putInt(dirPos, 1);
                bb.putInt(dirPos + 4, dataPos);
                bb.putInt(dirPos + 8, nb.length);
                System.arraycopy(nb, 0, out, dirPos + 12, nb.length);
                dirPos += 12 + ((nb.length + 4) & ~3);

                bb.putInt(dataPos, 2);
                bb.putInt(dataPos + 4, dlenAligned);
                bb.putInt(dataPos + 8, payload.length);
                System.arraycopy(payload, 0, out, dataPos + 12, payload.length);
                dataPos += 8 + dlenAligned;
            }
            if (trailer.length > 0) {
                System.arraycopy(trailer, 0, out, dataPos, trailer.length);
            }
            return out;
        }
    }

    // --- Minimal 32-bit Lua 5.1 bytecode AST ---
    private static final class LuaConst {
        final int type; // 0=nil, 1=bool, 3=number, 4=str
        final boolean bVal;
        final double dVal;
        final String sVal;
        final byte[] rawStrBytes; // preserve exact non-UTF8/NUL bytes if any

        LuaConst(int type, boolean bVal, double dVal, String sVal, byte[] rawStrBytes) {
            this.type = type;
            this.bVal = bVal;
            this.dVal = dVal;
            this.sVal = sVal;
            this.rawStrBytes = rawStrBytes;
        }

        String asStr() {
            return type == 4 ? sVal : null;
        }
    }

    private static final class LuaProto {
        byte[] sourceBytes;
        int lineDefined;
        int lastLineDefined;
        int nups;
        int numParams;
        int isVararg;
        int maxStackSize;
        int[] code;
        List<LuaConst> consts = new ArrayList<>();
        List<LuaProto> protos = new ArrayList<>();
        int[] lineinfo;
        byte[][] localNames;
        int[] localStarts;
        int[] localEnds;
        byte[][] upvalueNames;

        boolean hasStr(String s) {
            for (LuaConst c : consts) {
                if (s.equals(c.asStr())) return true;
            }
            return false;
        }

        int findStrConst(String s) {
            for (int i = 0; i < consts.size(); i++) {
                if (s.equals(consts.get(i).asStr())) return i;
            }
            return -1;
        }

        boolean hasNum(double val) {
            return findNumConst(val) >= 0;
        }

        int findNumConst(double val) {
            for (int i = 0; i < consts.size(); i++) {
                LuaConst c = consts.get(i);
                if (c.type == 3 && Double.compare(c.dVal, val) == 0) {
                    return i;
                }
            }
            return -1;
        }

        int addNumConst(double val) {
            for (int i = 0; i < consts.size(); i++) {
                LuaConst c = consts.get(i);
                if (c.type == 3 && Double.compare(c.dVal, val) == 0) {
                    return i;
                }
            }
            consts.add(new LuaConst(3, false, val, null, null));
            return consts.size() - 1;
        }

        int addStrConst(String s) {
            int existing = findStrConst(s);
            if (existing >= 0) return existing;
            byte[] raw = (s + "\0").getBytes(StandardCharsets.UTF_8);
            consts.add(new LuaConst(4, false, 0.0, s, raw));
            return consts.size() - 1;
        }
    }

    private static final class LuaChunk {
        final byte[] header;
        final LuaProto proto;

        LuaChunk(byte[] header, LuaProto proto) {
            this.header = header;
            this.proto = proto;
        }

        static LuaChunk parse(byte[] raw) throws IOException {
            if (raw.length < 12 || raw[0] != 0x1B || raw[1] != 'L' || raw[2] != 'u' || raw[3] != 'a' || raw[4] != 0x51) {
                throw new IOException("Not a Lua 5.1 bytecode chunk");
            }
            byte[] hdr = Arrays.copyOfRange(raw, 0, 12);
            int szT = hdr[8] & 0xFF;
            if (szT != 4 && szT != 8) {
                throw new IOException("Unsupported Lua size_t: " + szT);
            }
            ByteBuffer bb = ByteBuffer.wrap(raw).order(ByteOrder.LITTLE_ENDIAN);
            bb.position(12);
            LuaProto root = readProto(bb, szT);
            return new LuaChunk(hdr, root);
        }

        byte[] serialize() throws IOException {
            ByteArrayOutputStream bos = new ByteArrayOutputStream(1024);
            bos.write(header);
            int szT = header[8] & 0xFF;
            writeProto(bos, proto, szT);
            return bos.toByteArray();
        }
    }

    private static byte[] readLuaStr(ByteBuffer bb, int szT) {
        long len = (szT == 4) ? (bb.getInt() & 0xFFFFFFFFL) : bb.getLong();
        if (len == 0) {
            return new byte[0];
        }
        byte[] raw = new byte[(int) len];
        bb.get(raw);
        return raw;
    }

    private static void writeLuaStr(ByteArrayOutputStream bos, byte[] rawWithNull, int szT) throws IOException {
        writeSizeT(bos, rawWithNull.length, szT);
        if (rawWithNull.length > 0) {
            bos.write(rawWithNull);
        }
    }

    private static void writeSizeT(ByteArrayOutputStream bos, long v, int szT) throws IOException {
        byte[] b = new byte[szT];
        ByteBuffer.wrap(b).order(ByteOrder.LITTLE_ENDIAN);
        if (szT == 4) {
            ByteBuffer.wrap(b).order(ByteOrder.LITTLE_ENDIAN).putInt((int) v);
        } else {
            ByteBuffer.wrap(b).order(ByteOrder.LITTLE_ENDIAN).putLong(v);
        }
        bos.write(b);
    }

    private static void writeInt(ByteArrayOutputStream bos, int v) throws IOException {
        byte[] b = new byte[4];
        ByteBuffer.wrap(b).order(ByteOrder.LITTLE_ENDIAN).putInt(v);
        bos.write(b);
    }

    private static void writeDouble(ByteArrayOutputStream bos, double d) throws IOException {
        byte[] b = new byte[8];
        ByteBuffer.wrap(b).order(ByteOrder.LITTLE_ENDIAN).putDouble(d);
        bos.write(b);
    }

    private static LuaProto readProto(ByteBuffer bb, int szT) throws IOException {
        LuaProto p = new LuaProto();
        p.sourceBytes = readLuaStr(bb, szT);
        p.lineDefined = bb.getInt();
        p.lastLineDefined = bb.getInt();
        p.nups = bb.get() & 0xFF;
        p.numParams = bb.get() & 0xFF;
        p.isVararg = bb.get() & 0xFF;
        p.maxStackSize = bb.get() & 0xFF;

        int nCode = bb.getInt();
        p.code = new int[nCode];
        for (int i = 0; i < nCode; i++) {
            p.code[i] = bb.getInt();
        }

        int nConsts = bb.getInt();
        for (int i = 0; i < nConsts; i++) {
            int t = bb.get() & 0xFF;
            if (t == 0) {
                p.consts.add(new LuaConst(0, false, 0.0, null, null));
            } else if (t == 1) {
                p.consts.add(new LuaConst(1, bb.get() != 0, 0.0, null, null));
            } else if (t == 3) {
                p.consts.add(new LuaConst(3, false, bb.getDouble(), null, null));
            } else if (t == 4) {
                byte[] sb = readLuaStr(bb, szT);
                String s = sb.length > 0 ? new String(sb, 0, sb.length - 1, StandardCharsets.UTF_8) : "";
                p.consts.add(new LuaConst(4, false, 0.0, s, sb));
            } else {
                throw new IOException("Unsupported Lua constant type " + t);
            }
        }

        int nProtos = bb.getInt();
        for (int i = 0; i < nProtos; i++) {
            p.protos.add(readProto(bb, szT));
        }

        int nLines = bb.getInt();
        p.lineinfo = new int[nLines];
        for (int i = 0; i < nLines; i++) {
            p.lineinfo[i] = bb.getInt();
        }

        int nLoc = bb.getInt();
        p.localNames = new byte[nLoc][];
        p.localStarts = new int[nLoc];
        p.localEnds = new int[nLoc];
        for (int i = 0; i < nLoc; i++) {
            p.localNames[i] = readLuaStr(bb, szT);
            p.localStarts[i] = bb.getInt();
            p.localEnds[i] = bb.getInt();
        }

        int nUps = bb.getInt();
        p.upvalueNames = new byte[nUps][];
        for (int i = 0; i < nUps; i++) {
            p.upvalueNames[i] = readLuaStr(bb, szT);
        }
        return p;
    }

    private static void writeProto(ByteArrayOutputStream bos, LuaProto p, int szT) throws IOException {
        writeLuaStr(bos, p.sourceBytes, szT);
        writeInt(bos, p.lineDefined);
        writeInt(bos, p.lastLineDefined);
        bos.write(p.nups);
        bos.write(p.numParams);
        bos.write(p.isVararg);
        bos.write(p.maxStackSize);

        writeInt(bos, p.code.length);
        for (int ins : p.code) {
            writeInt(bos, ins);
        }

        writeInt(bos, p.consts.size());
        for (LuaConst c : p.consts) {
            bos.write(c.type);
            if (c.type == 1) {
                bos.write(c.bVal ? 1 : 0);
            } else if (c.type == 3) {
                writeDouble(bos, c.dVal);
            } else if (c.type == 4) {
                writeLuaStr(bos, c.rawStrBytes, szT);
            }
        }

        writeInt(bos, p.protos.size());
        for (LuaProto sub : p.protos) {
            writeProto(bos, sub, szT);
        }

        writeInt(bos, p.lineinfo.length);
        for (int ln : p.lineinfo) {
            writeInt(bos, ln);
        }

        writeInt(bos, p.localNames.length);
        for (int i = 0; i < p.localNames.length; i++) {
            writeLuaStr(bos, p.localNames[i], szT);
            writeInt(bos, p.localStarts[i]);
            writeInt(bos, p.localEnds[i]);
        }

        writeInt(bos, p.upvalueNames.length);
        for (byte[] un : p.upvalueNames) {
            writeLuaStr(bos, un, szT);
        }
    }

    // --- Instruction helpers ---
    private static int opcode(int i) { return i & 0x3F; }
    private static int opA(int i) { return (i >>> 6) & 0xFF; }
    private static int opB(int i) { return (i >>> 23) & 0x1FF; }
    private static int opC(int i) { return (i >>> 14) & 0x1FF; }
    private static int opBx(int i) { return (i >>> 14) & 0x3FFFF; }
    private static int rk(int k) { return k + 256; }

    private static String rkConstStr(LuaProto p, int rk) {
        if (rk < 256) return null;
        int idx = rk - 256;
        return idx < p.consts.size() ? p.consts.get(idx).asStr() : null;
    }

    private static int[] insertAt(int[] src, int index, int[] extra) {
        int[] out = new int[src.length + extra.length];
        System.arraycopy(src, 0, out, 0, index);
        System.arraycopy(extra, 0, out, index, extra.length);
        System.arraycopy(src, index, out, index + extra.length, src.length - index);
        return out;
    }
    private static int encABC(int op, int a, int b, int c) {
        return (op & 0x3F) | ((a & 0xFF) << 6) | ((c & 0x1FF) << 14) | ((b & 0x1FF) << 23);
    }
    private static int encABx(int op, int a, int bx) {
        return (op & 0x3F) | ((a & 0xFF) << 6) | ((bx & 0x3FFFF) << 14);
    }
    private static int encAsBx(int op, int a, int sbx) {
        return encABx(op, a, sbx + 131071);
    }

    private interface ProtoPredicate {
        boolean test(LuaProto p);
    }

    private static LuaProto findSubProto(LuaProto root, ProtoPredicate pred) {
        for (LuaProto sub : root.protos) {
            if (pred.test(sub)) return sub;
            LuaProto deep = findSubProto(sub, pred);
            if (deep != null) return deep;
        }
        return null;
    }

    private static String extractCurrentVersion(LuaProto mainProto) {
        for (int i = 1; i < mainProto.code.length; i++) {
            int sg = mainProto.code[i];
            if (opcode(sg) == OP_SETGLOBAL) {
                int bx = opBx(sg);
                if (bx < mainProto.consts.size() && "CURRENT_VERSION".equals(mainProto.consts.get(bx).asStr())) {
                    int prev = mainProto.code[i - 1];
                    if (opcode(prev) == OP_LOADK) {
                        int kIdx = opBx(prev);
                        if (kIdx < mainProto.consts.size()) {
                            String v = mainProto.consts.get(kIdx).asStr();
                            if (v != null && !v.isEmpty()) return v;
                        }
                    }
                }
            }
        }
        return "unknown";
    }

    private static boolean patchMainGlobalBool(LuaProto proto, String globalName, boolean value) {
        for (int i = 1; i < proto.code.length; i++) {
            int sg = proto.code[i];
            if (opcode(sg) == OP_SETGLOBAL) {
                int bx = opBx(sg);
                if (bx < proto.consts.size() && globalName.equals(proto.consts.get(bx).asStr())) {
                    int prev = proto.code[i - 1];
                    if (opcode(prev) == OP_LOADBOOL) {
                        int reg = opA(prev);
                        proto.code[i - 1] = encABC(OP_LOADBOOL, reg, value ? 1 : 0, 0);
                        return true;
                    }
                }
            }
        }
        return false;
    }

    private static boolean patchAuthNoGpgsAndReconnect(LuaProto authProto) {
        boolean patched = false;
        LuaProto gp = findSubProto(authProto, p -> p.hasStr("simulator") && p.hasStr("environment"));
        if (gp != null) {
            int kSim = gp.findStrConst("simulator");
            if (kSim >= 0) {
                gp.code = new int[]{
                        encABx(OP_LOADK, 0, kSim),
                        encABC(OP_RETURN, 0, 2, 0)
                };
                patched = true;
            }
        }
        LuaProto rec = findSubProto(authProto, p -> p.hasStr("getReconnectReason") && p.hasStr("server_reconnect"));
        if (rec != null) {
            rec.code = new int[]{
                    encABC(OP_LOADBOOL, 0, 0, 0),
                    encABC(OP_RETURN, 0, 2, 0)
            };
            patched = true;
        }
        return patched;
    }

    private static boolean patchServerConfigShopAccess(LuaProto srv) {
        for (int i = 0; i + 4 < srv.code.length; i++) {
            if (opcode(srv.code[i]) == OP_NEWTABLE
                    && opcode(srv.code[i + 1]) == OP_SETTABLE
                    && opcode(srv.code[i + 2]) == OP_SETTABLE
                    && opcode(srv.code[i + 3]) == OP_SETTABLE
                    && opcode(srv.code[i + 4]) == OP_SETTABLE) {
                int k1 = opB(srv.code[i + 1]) - 256;
                int k2 = opB(srv.code[i + 2]) - 256;
                int k3 = opB(srv.code[i + 3]) - 256;
                int k4 = opB(srv.code[i + 4]) - 256;
                if (k1 >= 0 && k2 >= 0 && k3 >= 0 && k4 >= 0
                        && "isShopAuth".equals(srv.consts.get(k1).asStr())
                        && "isAuth".equals(srv.consts.get(k2).asStr())
                        && "isLoadInapp".equals(srv.consts.get(k3).asStr())
                        && "shop_access".equals(srv.consts.get(k4).asStr())) {
                    int reg = opA(srv.code[i]);
                    int noop = encABC(OP_MOVE, reg, reg, 0);
                    srv.code[i + 1] = noop;
                    srv.code[i + 2] = noop;
                    srv.code[i + 3] = noop;
                    return true;
                }
            }
        }
        return false;
    }

    private static boolean patchShopV2Wrapper(LuaProto shopV2) {
        LuaProto wrapper = findSubProto(shopV2, p ->
                p.hasStr("checkReconnectNeeded")
                        && p.code.length >= 10
                        && opcode(p.code[0]) == OP_GETGLOBAL
                        && opcode(p.code[p.code.length - 4]) == OP_GETUPVAL
        );
        if (wrapper == null) return false;
        int retPos = -1;
        for (int i = wrapper.code.length - 1; i >= 0; i--) {
            if (opcode(wrapper.code[i]) == OP_GETUPVAL) {
                retPos = i;
                break;
            }
        }
        if (retPos < 1) return false;
        wrapper.code[0] = encAsBx(OP_JMP, 0, retPos - 1);
        return true;
    }

    private static boolean patchMscLicensing(LuaProto msc) {
        LuaProto lic = findSubProto(msc, p ->
                p.hasStr("masterServer") && p.hasStr("licensing") && p.hasStr("ANDROID")
        );
        if (lic == null || lic.code.length <= 2 || opcode(lic.code[2]) != OP_GETGLOBAL) {
            return false;
        }
        lic.code[2] = encABC(OP_RETURN, 0, 1, 0);
        return true;
    }

    private static boolean patchProfileCaps(LuaProto profProto, double capsVal) {
        LuaProto getCaps = findSubProto(profProto, p ->
                p.hasStr("capsInfo") && p.hasStr("cipherToNum")
        );
        LuaProto spendCaps = findSubProto(profProto, p ->
                p.hasStr("getCaps") && p.hasStr("setCaps") && p.hasStr("math") && p.hasStr("max")
        );
        if (getCaps == null || spendCaps == null) {
            return false;
        }
        int kCaps = getCaps.addNumConst(capsVal);
        getCaps.code = new int[]{
                encABx(OP_LOADK, 0, kCaps),
                encABC(OP_RETURN, 0, 2, 0)
        };
        spendCaps.code = new int[]{
                encABC(OP_RETURN, 0, 1, 0)
        };
        return true;
    }

    private static boolean patchProfilePremium(LuaProto profProto) {
        LuaProto isPrem = findSubProto(profProto, p ->
                p.hasStr("PREMIUM_APK") && p.hasStr("PREMIUM") && p.hasStr("checkPremiumAfk")
        );
        if (isPrem == null) {
            return false;
        }
        isPrem.code = new int[]{
                encABC(OP_LOADBOOL, 0, 1, 0),
                encABC(OP_RETURN, 0, 2, 0)
        };
        return true;
    }

    private static boolean patchPremiumManager(LuaProto pmProto) {
        // Match isPremium(type) specifically: only its extra-tier branch reads specialPurchases
        // and validates the prem2 purchase ids against the login cache code.
        LuaProto pmIsPrem = findSubProto(pmProto, p ->
                p.hasStr("specialPurchases") && p.hasStr("prem2Id")
                        && p.hasStr("prem2MailId") && p.hasStr("login")
                        && p.hasStr("CACHE_CODE2")
        );
        if (pmIsPrem == null) {
            return false;
        }
        int kZero = pmIsPrem.findNumConst(0.0);
        if (kZero < 0) {
            return false;
        }
        pmIsPrem.code = new int[]{
                encABC(OP_LOADBOOL, 0, 1, 0),
                encABx(OP_LOADK, 1, kZero),
                encABC(OP_RETURN, 0, 3, 0)
        };
        return true;
    }

    private static boolean isCapsBuyInapp(LuaProto p) {
        return p.code.length == 70
                && opcode(p.code[0]) == OP_GETTABLE
                && opA(p.code[0]) == 2
                && opB(p.code[0]) == 0
                && "cents".equals(rkConstStr(p, opC(p.code[0])));
    }

    private static boolean patchBuyInappCaps(LuaProto buy) {
        int kCents = buy.addStrConst("cents");
        int kHundred = buy.addNumConst(100.0);
        int kOne = buy.addNumConst(1.0);
        int kMain = buy.addStrConst("main");
        int kProfile = buy.addStrConst("profile");
        int kGetCaps = buy.addStrConst("getCaps");
        int kInterface = buy.addStrConst("interface");
        int kOpen = buy.addStrConst("open");
        int kId = buy.addStrConst("id");
        int kMessage = buy.addStrConst("message");
        int kTitle = buy.addStrConst("title");
        int kStrings = buy.addStrConst("strings");
        int kWarning = buy.addStrConst("warning");
        int kText = buy.addStrConst("text");
        int kNotEnough = buy.addStrConst("iNotHaveCaps");
        int kNewInfo = buy.addStrConst("newInfoObj");
        int kAddInfo = buy.addStrConst("addInfoObj");
        int kInfo = buy.addStrConst("info");
        int kIsChangeName = buy.addStrConst("isChangeName");
        int kNickname = buy.addStrConst("nickname");
        int kEdit = buy.addStrConst("edit");
        int kNameNew = buy.addStrConst("nameNew");
        int kSave = buy.addStrConst("save");
        int kGame = buy.addStrConst("game");
        int kInappObj = buy.addStrConst("inappObj");
        int kSpendCaps = buy.addStrConst("spendCaps");
        int kComplete = buy.addStrConst("complete");
        int[] keys = new int[]{
                kCents, kMain, kProfile, kGetCaps, kInterface, kOpen, kId, kMessage,
                kStrings, kWarning, kTitle, kText, kNotEnough, kNewInfo, kAddInfo, kInfo,
                kIsChangeName, kNickname, kEdit, kNameNew, kSave, kGame, kInappObj,
                kSpendCaps, kComplete
        };
        for (int k : keys) {
            if (k >= 256) return false;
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
        buy.code = new int[]{
                encABC(OP_GETTABLE, 2, 0, rk(kCents)),
                encABC(OP_TEST, 2, 0, 1),
                encAsBx(OP_JMP, 0, 1),
                encABx(OP_LOADK, 2, kHundred),
                encABC(OP_LT, 0, 2, rk(kOne)),
                encAsBx(OP_JMP, 0, 1),
                encABx(OP_LOADK, 2, kOne),
                encABC(OP_GETGLOBAL, 3, 0, kMain),
                encABC(OP_GETTABLE, 3, 3, rk(kProfile)),
                encABC(OP_SELF, 3, 3, rk(kGetCaps)),
                encABC(OP_CALL, 3, 2, 2),
                encABC(OP_LT, 0, 3, 2),
                encAsBx(OP_JMP, 0, 13),
                encABC(OP_GETGLOBAL, 4, 0, kMain),
                encABC(OP_GETTABLE, 4, 4, rk(kInterface)),
                encABC(OP_SELF, 4, 4, rk(kOpen)),
                encABC(OP_NEWTABLE, 6, 0, 3),
                encABC(OP_SETTABLE, 6, rk(kId), rk(kMessage)),
                encABC(OP_GETGLOBAL, 7, 0, kStrings),
                encABC(OP_GETTABLE, 7, 7, rk(kWarning)),
                encABC(OP_SETTABLE, 6, rk(kTitle), 7),
                encABC(OP_GETGLOBAL, 7, 0, kStrings),
                encABC(OP_GETTABLE, 7, 7, rk(kNotEnough)),
                encABC(OP_SETTABLE, 6, rk(kText), 7),
                encABC(OP_CALL, 4, 3, 1),
                encABC(OP_RETURN, 0, 1, 0),
                encABC(OP_TEST, 1, 0, 1),
                encAsBx(OP_JMP, 0, 2),
                encABC(OP_NEWTABLE, 4, 0, 0),
                encABC(OP_MOVE, 1, 4, 0),
                encABC(OP_SELF, 4, 0, rk(kNewInfo)),
                encABC(OP_MOVE, 6, 1, 0),
                encABC(OP_CALL, 4, 3, 2),
                encABC(OP_TEST, 4, 0, 0),
                encAsBx(OP_JMP, 0, 4),
                encABC(OP_SELF, 5, 0, rk(kAddInfo)),
                encABC(OP_NEWTABLE, 7, 0, 1),
                encABC(OP_SETTABLE, 7, rk(kInfo), 4),
                encABC(OP_CALL, 5, 3, 1),
                encABC(OP_GETTABLE, 5, 1, rk(kIsChangeName)),
                encABC(OP_TEST, 5, 0, 0),
                encAsBx(OP_JMP, 0, 13),
                encABC(OP_GETTABLE, 5, 1, rk(kNickname)),
                encABC(OP_TEST, 5, 0, 0),
                encAsBx(OP_JMP, 0, 10),
                encABC(OP_GETGLOBAL, 5, 0, kMain),
                encABC(OP_GETTABLE, 5, 5, rk(kProfile)),
                encABC(OP_SELF, 5, 5, rk(kEdit)),
                encABx(OP_LOADK, 7, kNameNew),
                encABC(OP_GETTABLE, 8, 1, rk(kNickname)),
                encABC(OP_CALL, 5, 4, 1),
                encABC(OP_GETGLOBAL, 5, 0, kMain),
                encABC(OP_GETTABLE, 5, 5, rk(kProfile)),
                encABC(OP_SELF, 5, 5, rk(kSave)),
                encABC(OP_CALL, 5, 2, 1),
                encABC(OP_GETGLOBAL, 5, 0, kMain),
                encABC(OP_GETTABLE, 5, 5, rk(kGame)),
                encABC(OP_SELF, 5, 5, rk(kSave)),
                encABC(OP_CALL, 5, 2, 1),
                encABC(OP_SETTABLE, 1, rk(kInappObj), 0),
                encABC(OP_SETTABLE, 1, rk(kInfo), 4),
                encABC(OP_GETGLOBAL, 5, 0, kMain),
                encABC(OP_GETTABLE, 5, 5, rk(kProfile)),
                encABC(OP_SELF, 5, 5, rk(kSpendCaps)),
                encABC(OP_MOVE, 7, 2, 0),
                encABC(OP_CALL, 5, 3, 1),
                encABC(OP_SELF, 5, 0, rk(kComplete)),
                encABC(OP_MOVE, 7, 1, 0),
                encABC(OP_CALL, 5, 3, 1),
                encABC(OP_RETURN, 0, 1, 0)
        };
        buy.maxStackSize = Math.max(buy.maxStackSize, 9);
        buy.lineinfo = new int[0];
        return true;
    }

    private static boolean patchRunBuyInappCaps(LuaProto inappMethod) {
        LuaProto run = findSubProto(inappMethod, p ->
                p.hasStr("checkRunBuyInapp")
                        && p.hasStr("inappObj")
                        && p.hasStr("openInappRF")
                        && p.hasStr("buyInapp")
        );
        if (run == null) return false;

        int checkIdx = -1;
        for (int i = 0; i < run.code.length; i++) {
            if (opcode(run.code[i]) == OP_SELF
                    && "checkRunBuyInapp".equals(rkConstStr(run, opC(run.code[i])))) {
                checkIdx = i;
                break;
            }
        }
        if (checkIdx < 0) return false;

        // 1) Skip `checkRunBuyInapp` (multiplayer auth / product load guard):
        //    offline profiles are not authorized for the real store but the
        //    Caps flow is fully local.
        int guardTest = -1;
        for (int i = checkIdx + 1; i < Math.min(checkIdx + 6, run.code.length); i++) {
            if (opcode(run.code[i]) == OP_TEST) {
                guardTest = i;
                break;
            }
        }
        if (guardTest >= 0) {
            if (guardTest + 2 >= run.code.length
                    || opcode(run.code[guardTest + 1]) != OP_JMP
                    || opcode(run.code[guardTest + 2]) != OP_RETURN) {
                return false;
            }
            run.code[guardTest] = encAsBx(OP_JMP, 0, 2);
        }

        // 2) Never take the YooKassa `openInappRF` branch: jump straight to
        //    `self:buyInapp(data)`.
        int openIdx = -1;
        for (int i = 0; i < run.code.length; i++) {
            if (opcode(run.code[i]) == OP_SELF
                    && "openInappRF".equals(rkConstStr(run, opC(run.code[i])))) {
                openIdx = i;
                break;
            }
        }
        if (openIdx < 0) return false;

        int rfTest = -1;
        for (int i = openIdx - 1; i >= Math.max(0, openIdx - 5); i--) {
            if (opcode(run.code[i]) == OP_TEST) {
                rfTest = i;
                break;
            }
        }
        if (rfTest >= 0) {
            int buyIdx = -1;
            for (int i = openIdx + 1; i < run.code.length; i++) {
                if (opcode(run.code[i]) == OP_SELF
                        && "buyInapp".equals(rkConstStr(run, opC(run.code[i])))) {
                    buyIdx = i;
                    break;
                }
            }
            if (buyIdx < 0) return false;
            run.code[rfTest] = encAsBx(OP_JMP, 0, buyIdx - rfTest - 1);
        }
        return true;
    }

    private static boolean patchInappPriceDisplay(LuaProto inappLogic) {
        LuaProto initAll = findSubProto(inappLogic, p ->
                p.hasStr("_initAll")
                        && p.hasStr("table")
                        && p.hasStr("getProductId")
                        && p.hasStr("productId")
        );
        if (initAll == null) return false;

        int kCents = initAll.addStrConst("cents");
        int kLocalized = initAll.addStrConst("localizedPrice");
        int kToString = initAll.addStrConst("tostring");
        int kHundred = initAll.addNumConst(100.0);
        if (kCents >= 256 || kLocalized >= 256 || kToString >= 256) return false;

        int productSetIdx = -1;
        for (int i = 0; i < initAll.code.length; i++) {
            if (opcode(initAll.code[i]) == OP_SETTABLE
                    && "productId".equals(rkConstStr(initAll, opB(initAll.code[i])))) {
                productSetIdx = i;
                break;
            }
        }
        if (productSetIdx < 0) return false;

        if (productSetIdx + 1 < initAll.code.length
                && opcode(initAll.code[productSetIdx + 1]) == OP_GETTABLE
                && opA(initAll.code[productSetIdx + 1]) == 6
                && opB(initAll.code[productSetIdx + 1]) == 5
                && "cents".equals(rkConstStr(initAll, opC(initAll.code[productSetIdx + 1])))) {
            return true;
        }

        int[] injected = new int[]{
                encABC(OP_GETTABLE, 6, 5, rk(kCents)),
                encABC(OP_TEST, 6, 0, 1),
                encAsBx(OP_JMP, 0, 1),
                encABx(OP_LOADK, 6, kHundred),
                encABC(OP_GETGLOBAL, 7, 0, kToString),
                encABC(OP_MOVE, 8, 6, 0),
                encABC(OP_CALL, 7, 2, 2),
                encABC(OP_SETTABLE, 5, rk(kLocalized), 7)
        };
        initAll.code = insertAt(initAll.code, productSetIdx + 1, injected);
        initAll.maxStackSize = Math.max(initAll.maxStackSize, 9);
        return true;
    }

    private static boolean patchInappToCaps(LuaProto inappMethod, LuaProto inappLogic) {
        LuaProto buy = findSubProto(inappMethod, p ->
                p.hasStr("newInfoObj")
                        && p.hasStr("addInfoObj")
                        && p.hasStr("nickname")
                        && p.hasStr("purchaseTest")
                        && p.hasStr("purshaceRF")
                        && p.hasStr("HUAWEI")
        );
        if (buy == null) return false;
        if (!isCapsBuyInapp(buy) && !patchBuyInappCaps(buy)) return false;
        if (!patchRunBuyInappCaps(inappMethod)) return false;
        if (!patchInappPriceDisplay(inappLogic)) return false;
        return true;
    }

    public static PatchResult patchCarBytes(byte[] rawCar, byte[] modloaderLu, byte[] mainNoGpgsLu) throws IOException {
        return patchCarBytes(rawCar, modloaderLu, mainNoGpgsLu, false, false, false);
    }

    public static PatchResult patchCarBytes(byte[] rawCar, byte[] modloaderLu, byte[] mainNoGpgsLu, boolean infiniteCaps) throws IOException {
        return patchCarBytes(rawCar, modloaderLu, mainNoGpgsLu, infiniteCaps, false, false);
    }

    public static PatchResult patchCarBytes(byte[] rawCar, byte[] modloaderLu, byte[] mainNoGpgsLu, boolean infiniteCaps, boolean unlockPremium) throws IOException {
        return patchCarBytes(rawCar, modloaderLu, mainNoGpgsLu, infiniteCaps, unlockPremium, false);
    }

    public static PatchResult patchCarBytes(byte[] rawCar, byte[] modloaderLu, byte[] mainNoGpgsLu, boolean infiniteCaps, boolean unlockPremium, boolean capsIap) throws IOException {
        if (!startsWith(modloaderLu, LUA51_HDR_32) || !startsWith(mainNoGpgsLu, LUA51_HDR_32)) {
            throw new IOException("Bundled ModLoader binaries do not have expected Lua 5.1 32-bit header");
        }
        CarArchive car = CarArchive.parse(rawCar);
        int patched = 0;

        byte[] origMainRaw = car.map.containsKey("dayr_orig_main.lu")
                ? car.map.get("dayr_orig_main.lu")
                : car.map.get("main.lu");
        if (origMainRaw == null) {
            throw new IOException("main.lu missing from Android resource.car");
        }
        LuaChunk mainChunk = LuaChunk.parse(origMainRaw);
        String gameVersion = extractCurrentVersion(mainChunk.proto);
        if (patchMainGlobalBool(mainChunk.proto, "IS_SEND_INCIDENTS_TO_SERVER", false)) {
            origMainRaw = mainChunk.serialize();
            patched++;
        }

        // Apply signature patches to auth, shop, licensing bypasses
        String authName = "lib.auth.auth.lu";
        if (car.map.containsKey(authName)) {
            LuaChunk c = LuaChunk.parse(car.map.get(authName));
            if (patchAuthNoGpgsAndReconnect(c.proto)) {
                car.upsert(authName, c.serialize());
                patched++;
            }
        }
        String srvName = "lib.config.server_config.lu";
        if (car.map.containsKey(srvName)) {
            LuaChunk c = LuaChunk.parse(car.map.get(srvName));
            if (patchServerConfigShopAccess(c.proto)) {
                car.upsert(srvName, c.serialize());
                patched++;
            }
        }
        String shopV2Name = "lib.shop.shop_v2_partial_logic.lu";
        if (car.map.containsKey(shopV2Name)) {
            LuaChunk c = LuaChunk.parse(car.map.get(shopV2Name));
            if (patchShopV2Wrapper(c.proto)) {
                car.upsert(shopV2Name, c.serialize());
                patched++;
            }
        }
        String mscName = "lib.multiplayer.master.master_saves_controller.lu";
        if (car.map.containsKey(mscName)) {
            LuaChunk c = LuaChunk.parse(car.map.get(mscName));
            if (patchMscLicensing(c.proto)) {
                car.upsert(mscName, c.serialize());
                patched++;
            }
        }
        String profName = "lib.profile.lu";
        String origProfBackup = "dayr_orig_profile.lu";
        if (car.map.containsKey(profName)) {
            if (infiniteCaps || unlockPremium) {
                if (!car.map.containsKey(origProfBackup)) {
                    car.upsert(origProfBackup, car.map.get(profName));
                }
                LuaChunk c = LuaChunk.parse(car.map.get(origProfBackup));
                boolean profChanged = false;
                if (infiniteCaps && patchProfileCaps(c.proto, INFINITE_CAPS_VALUE)) {
                    profChanged = true;
                }
                if (unlockPremium && patchProfilePremium(c.proto)) {
                    profChanged = true;
                }
                if (profChanged) {
                    car.upsert(profName, c.serialize());
                    patched++;
                }
            } else if (car.map.containsKey(origProfBackup)) {
                car.upsert(profName, car.map.get(origProfBackup));
                patched++;
            }
        }
        String pmName = "lib.managers.premium_manager.lu";
        String origPmBackup = "dayr_orig_premium_manager.lu";
        if (car.map.containsKey(pmName)) {
            if (unlockPremium) {
                if (!car.map.containsKey(origPmBackup)) {
                    car.upsert(origPmBackup, car.map.get(pmName));
                }
                LuaChunk c = LuaChunk.parse(car.map.get(origPmBackup));
                if (patchPremiumManager(c.proto)) {
                    car.upsert(pmName, c.serialize());
                    patched++;
                }
            } else if (car.map.containsKey(origPmBackup)) {
                car.upsert(pmName, car.map.get(origPmBackup));
                patched++;
            }
        }

        String inappMethodName = "lib.inapp.method.inapp_method.lu";
        String inappLogicName = "lib.inapp.inapp_logic.lu";
        String origInappMethodBackup = "dayr_orig_inapp_method.lu";
        String origInappLogicBackup = "dayr_orig_inapp_logic.lu";
        if (car.map.containsKey(inappMethodName) && car.map.containsKey(inappLogicName)) {
            if (capsIap) {
                if (!car.map.containsKey(origInappMethodBackup)) {
                    car.upsert(origInappMethodBackup, car.map.get(inappMethodName));
                }
                if (!car.map.containsKey(origInappLogicBackup)) {
                    car.upsert(origInappLogicBackup, car.map.get(inappLogicName));
                }
                LuaChunk methodChunk = LuaChunk.parse(car.map.get(origInappMethodBackup));
                LuaChunk logicChunk = LuaChunk.parse(car.map.get(origInappLogicBackup));
                if (patchInappToCaps(methodChunk.proto, logicChunk.proto)) {
                    car.upsert(inappMethodName, methodChunk.serialize());
                    car.upsert(inappLogicName, logicChunk.serialize());
                    patched += 2;
                }
            } else {
                if (car.map.containsKey(origInappMethodBackup)) {
                    car.upsert(inappMethodName, car.map.get(origInappMethodBackup));
                    patched++;
                }
                if (car.map.containsKey(origInappLogicBackup)) {
                    car.upsert(inappLogicName, car.map.get(origInappLogicBackup));
                    patched++;
                }
            }
        }

        // Inject Offline No-GPGS ModLoader v2 wrapper
        car.upsert("dayr_orig_main.lu", origMainRaw);
        car.upsert("dayr_modloader.lu", modloaderLu);
        car.upsert("main.lu", mainNoGpgsLu);
        patched += 2;

        return new PatchResult(car.serialize(), gameVersion, patched);
    }

    private static boolean startsWith(byte[] data, byte[] prefix) {
        if (data == null || data.length < prefix.length) return false;
        for (int i = 0; i < prefix.length; i++) {
            if (data[i] != prefix[i]) return false;
        }
        return true;
    }
}
