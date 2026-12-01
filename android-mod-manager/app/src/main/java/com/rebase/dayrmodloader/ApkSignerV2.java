package com.rebase.dayrmodloader;

import java.io.BufferedOutputStream;
import java.io.ByteArrayOutputStream;
import java.io.File;
import java.io.FileInputStream;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.io.RandomAccessFile;
import java.math.BigInteger;
import java.nio.ByteBuffer;
import java.nio.ByteOrder;
import java.nio.charset.StandardCharsets;
import java.security.KeyFactory;
import java.security.KeyPair;
import java.security.KeyPairGenerator;
import java.security.MessageDigest;
import java.security.PrivateKey;
import java.security.PublicKey;
import java.security.SecureRandom;
import java.security.Signature;
import java.security.spec.PKCS8EncodedKeySpec;
import java.security.spec.X509EncodedKeySpec;
import java.text.SimpleDateFormat;
import java.util.ArrayList;
import java.util.Calendar;
import java.util.Date;
import java.util.List;
import java.util.Locale;
import java.util.TimeZone;
import java.util.zip.CRC32;
import java.util.zip.Deflater;
import java.util.zip.ZipEntry;

/**
 * Pure-Java persistent PKCS#8/X.509 DER keystore, 16KB/.so + 4B/arsc aligned ZIP writer,
 * and streaming APK Signature Scheme v2 ("APK Sig Block 42") signer.
 */
public final class ApkSignerV2 {
    private static final int CHUNK_SIZE = 1048576;
    private static final int V2_SIGNATURE_BLOCK_ID = 0x7109871A;
    private static final int VERITY_PADDING_BLOCK_ID = 0x42726577;
    private static final int SIG_RSA_PKCS1_V15_SHA256 = 0x0103;

    public static final class SigningMaterial {
        public final PrivateKey privateKey;
        public final byte[] certDer;
        public final byte[] spkiDer;

        public SigningMaterial(PrivateKey privateKey, byte[] certDer, byte[] spkiDer) {
            this.privateKey = privateKey;
            this.certDer = certDer;
            this.spkiDer = spkiDer;
        }
    }

    private ApkSignerV2() {}

    public static SigningMaterial ensureSigningMaterial(File keyFile, File certFile, File spkiFile) throws Exception {
        if (keyFile.isFile() && certFile.isFile() && spkiFile.isFile()) {
            byte[] pk8 = readAll(keyFile);
            byte[] cert = readAll(certFile);
            byte[] spki = readAll(spkiFile);
            KeyFactory kf = KeyFactory.getInstance("RSA");
            PrivateKey priv = kf.generatePrivate(new PKCS8EncodedKeySpec(pk8));
            return new SigningMaterial(priv, cert, spki);
        }

        if (keyFile.getParentFile() != null) {
            //noinspection ResultOfMethodCallIgnored
            keyFile.getParentFile().mkdirs();
        }
        KeyPairGenerator kpg = KeyPairGenerator.getInstance("RSA");
        kpg.initialize(2048, new SecureRandom());
        KeyPair kp = kpg.generateKeyPair();
        byte[] spki = kp.getPublic().getEncoded();
        byte[] cert = buildSelfSignedCertDer(kp.getPrivate(), kp.getPublic());
        byte[] pk8 = kp.getPrivate().getEncoded();

        writeAll(keyFile, pk8);
        writeAll(certFile, cert);
        writeAll(spkiFile, spki);
        return new SigningMaterial(kp.getPrivate(), cert, spki);
    }

    public static String sha256HexUpper(byte[] data) throws Exception {
        MessageDigest md = MessageDigest.getInstance("SHA-256");
        byte[] d = md.digest(data);
        StringBuilder sb = new StringBuilder(d.length * 2);
        for (byte b : d) {
            sb.append(String.format(Locale.US, "%02X", b & 0xFF));
        }
        return sb.toString();
    }

    // --- Pure-Java DER X.509 v3 certificate generator ---
    private static byte[] buildSelfSignedCertDer(PrivateKey priv, PublicKey pub) throws Exception {
        // OIDs
        byte[] oidSha256WithRsa = derTag(0x06, new byte[]{0x2A, (byte) 0x86, 0x48, (byte) 0x86, (byte) 0xF7, 0x0D, 0x01, 0x01, 0x0B});
        byte[] algSeq = derSeq(concat(oidSha256WithRsa, new byte[]{0x05, 0x00}));

        byte[] oidCn = derTag(0x06, new byte[]{0x55, 0x04, 0x03});
        byte[] cnStr = derTag(0x0C, "DayR Offline Mod".getBytes(StandardCharsets.UTF_8));
        byte[] rdnSet = derTag(0x31, derSeq(concat(oidCn, cnStr)));
        byte[] nameSeq = derSeq(rdnSet);

        byte[] randSerial = new byte[16];
        new SecureRandom().nextBytes(randSerial);
        byte[] serialBytes = new BigInteger(1, randSerial).toByteArray();
        byte[] serialDer = derTag(0x02, serialBytes);

        Calendar cal = Calendar.getInstance(TimeZone.getTimeZone("UTC"), Locale.US);
        cal.add(Calendar.DAY_OF_MONTH, -1);
        Date notBefore = cal.getTime();
        cal.add(Calendar.YEAR, 20);
        Date notAfter = cal.getTime();

        byte[] validity = derSeq(concat(derTime(notBefore), derTime(notAfter)));
        byte[] version = derTag(0xA0, derTag(0x02, new byte[]{0x02})); // v3
        byte[] spki = derTagCheck(pub.getEncoded()); // already SubjectPublicKeyInfo SEQUENCE

        // BasicConstraints cA=FALSE extension so strict validators accept v3
        byte[] oidBc = derTag(0x06, new byte[]{0x55, 0x1D, 0x13});
        byte[] bcOctet = derTag(0x04, derSeq(new byte[0]));
        byte[] exts = derTag(0xA3, derSeq(derSeq(concat(oidBc, bcOctet))));

        ByteArrayOutputStream tbs = new ByteArrayOutputStream();
        tbs.write(version);
        tbs.write(serialDer);
        tbs.write(algSeq);
        tbs.write(nameSeq);
        tbs.write(validity);
        tbs.write(nameSeq);
        tbs.write(spki);
        tbs.write(exts);
        byte[] tbsBytes = derSeq(tbs.toByteArray());

        Signature sig = Signature.getInstance("SHA256withRSA");
        sig.initSign(priv);
        sig.update(tbsBytes);
        byte[] sigRaw = sig.sign();
        byte[] sigBits = new byte[1 + sigRaw.length];
        sigBits[0] = 0x00;
        System.arraycopy(sigRaw, 0, sigBits, 1, sigRaw.length);

        return derSeq(concat(tbsBytes, concat(algSeq, derTag(0x03, sigBits))));
    }

    private static byte[] derTagCheck(byte[] raw) throws IOException {
        if (raw == null || raw.length < 2 || raw[0] != 0x30) {
            throw new IOException("Invalid SPKI DER");
        }
        return raw;
    }

    private static byte[] derTime(Date d) {
        SimpleDateFormat utcFmt = new SimpleDateFormat("yyMMddHHmmss'Z'", Locale.US);
        utcFmt.setTimeZone(TimeZone.getTimeZone("UTC"));
        return derTag(0x17, utcFmt.format(d).getBytes(StandardCharsets.US_ASCII));
    }

    private static byte[] derSeq(byte[] content) {
        return derTag(0x30, content);
    }

    private static byte[] derTag(int tag, byte[] content) {
        byte[] lenBytes = derLen(content.length);
        byte[] out = new byte[1 + lenBytes.length + content.length];
        out[0] = (byte) tag;
        System.arraycopy(lenBytes, 0, out, 1, lenBytes.length);
        System.arraycopy(content, 0, out, 1 + lenBytes.length, content.length);
        return out;
    }

    private static byte[] derLen(int len) {
        if (len < 128) {
            return new byte[]{(byte) len};
        }
        ByteArrayOutputStream bos = new ByteArrayOutputStream();
        int tmp = len;
        List<Byte> bytes = new ArrayList<>();
        while (tmp > 0) {
            bytes.add(0, (byte) (tmp & 0xFF));
            tmp >>>= 8;
        }
        bos.write(0x80 | bytes.size());
        for (byte b : bytes) bos.write(b);
        return bos.toByteArray();
    }

    // --- Streaming Aligned ZIP Writer (16KB .so + 4B resources.arsc) ---
    public static final class AlignedZipWriter implements AutoCloseable {
        private static final class CdRecord {
            final byte[] nameBytes;
            final int method;
            final int crc;
            final long compSize;
            final long uncompSize;
            final long localHeaderOffset;

            CdRecord(byte[] nameBytes, int method, int crc, long compSize, long uncompSize, long localHeaderOffset) {
                this.nameBytes = nameBytes;
                this.method = method;
                this.crc = crc;
                this.compSize = compSize;
                this.uncompSize = uncompSize;
                this.localHeaderOffset = localHeaderOffset;
            }
        }

        private final BufferedOutputStream out;
        private long pos = 0;
        private final List<CdRecord> records = new ArrayList<>();

        public AlignedZipWriter(File destFile) throws IOException {
            if (destFile.getParentFile() != null) {
                //noinspection ResultOfMethodCallIgnored
                destFile.getParentFile().mkdirs();
            }
            this.out = new BufferedOutputStream(new FileOutputStream(destFile), 65536);
        }

        public void writeEntryBytes(String name, byte[] data, boolean store) throws IOException {
            byte[] nameBytes = name.getBytes(StandardCharsets.UTF_8);
            CRC32 crc = new CRC32();
            crc.update(data);
            int crcVal = (int) crc.getValue();

            int method = store ? ZipEntry.STORED : ZipEntry.DEFLATED;
            byte[] payload = data;
            if (!store) {
                payload = deflateBytes(data);
            }

            int padLen = computeAlignPad(name, store, pos + 30 + nameBytes.length);
            long hdrOff = pos;
            writeLocalHeader(nameBytes, method, crcVal, payload.length, data.length, padLen);
            out.write(payload);
            pos += payload.length;
            records.add(new CdRecord(nameBytes, method, crcVal, payload.length, data.length, hdrOff));
        }

        /**
         * Stream a large pre-measured entry directly from an InputStream without buffering uncompressed data.
         * Used for STORED entries (.so, resources.arsc) whose CRC and size are known from ZipEntry, or raw copy.
         */
        public void writeStoredStream(String name, InputStream in, long knownSize, int knownCrc) throws IOException {
            byte[] nameBytes = name.getBytes(StandardCharsets.UTF_8);
            int padLen = computeAlignPad(name, true, pos + 30 + nameBytes.length);
            long hdrOff = pos;
            writeLocalHeader(nameBytes, ZipEntry.STORED, knownCrc, knownSize, knownSize, padLen);
            byte[] buf = new byte[65536];
            long written = 0;
            int n;
            while ((n = in.read(buf)) > 0) {
                out.write(buf, 0, n);
                written += n;
            }
            if (written != knownSize) {
                throw new IOException("Size mismatch streaming `" + name + "`: expected " + knownSize + ", got " + written);
            }
            pos += written;
            records.add(new CdRecord(nameBytes, ZipEntry.STORED, knownCrc, written, written, hdrOff));
        }

        public void writeStreamEntry(String name, InputStream in, boolean store, File scratchDir) throws IOException {
            if (store) {
                File tmp = new File(scratchDir, "zip_tmp_store.bin");
                CRC32 crc = new CRC32();
                long sz = 0;
                byte[] buf = new byte[65536];
                try (FileOutputStream fos = new FileOutputStream(tmp)) {
                    int n;
                    while ((n = in.read(buf)) > 0) {
                        crc.update(buf, 0, n);
                        fos.write(buf, 0, n);
                        sz += n;
                    }
                }
                try (FileInputStream fis = new FileInputStream(tmp)) {
                    writeStoredStream(name, fis, sz, (int) crc.getValue());
                } finally {
                    //noinspection ResultOfMethodCallIgnored
                    tmp.delete();
                }
                return;
            }

            // Deflate into scratch file if large so heap stays tiny
            CRC32 crc = new CRC32();
            Deflater def = new Deflater(6, true);
            byte[] buf = new byte[65536];
            byte[] cbuf = new byte[65536];
            long uncomp = 0;
            long comp = 0;
            File tmp = new File(scratchDir, "zip_tmp_def.bin");
            try (FileOutputStream fos = new FileOutputStream(tmp)) {
                int n;
                while ((n = in.read(buf)) > 0) {
                    uncomp += n;
                    crc.update(buf, 0, n);
                    def.setInput(buf, 0, n);
                    while (!def.needsInput()) {
                        int c = def.deflate(cbuf);
                        if (c > 0) {
                            fos.write(cbuf, 0, c);
                            comp += c;
                        }
                    }
                }
                def.finish();
                while (!def.finished()) {
                    int c = def.deflate(cbuf);
                    if (c > 0) {
                        fos.write(cbuf, 0, c);
                        comp += c;
                    }
                }
            } finally {
                def.end();
            }

            byte[] nameBytes = name.getBytes(StandardCharsets.UTF_8);
            long hdrOff = pos;
            writeLocalHeader(nameBytes, ZipEntry.DEFLATED, (int) crc.getValue(), comp, uncomp, 0);
            try (FileInputStream fis = new FileInputStream(tmp)) {
                int n;
                while ((n = fis.read(buf)) > 0) {
                    out.write(buf, 0, n);
                }
            } finally {
                //noinspection ResultOfMethodCallIgnored
                tmp.delete();
            }
            pos += comp;
            records.add(new CdRecord(nameBytes, ZipEntry.DEFLATED, (int) crc.getValue(), comp, uncomp, hdrOff));
        }

        private static int computeAlignPad(String name, boolean store, long dataStartNoExtra) {
            if (!store) return 0;
            int align = name.endsWith(".so") ? 16384 : ("resources.arsc".equals(name) ? 4 : 1);
            if (align <= 1) return 0;
            int rem = (int) (dataStartNoExtra % align);
            return rem == 0 ? 0 : (align - rem);
        }

        private void writeLocalHeader(byte[] nameBytes, int method, int crc, long compSize, long uncompSize, int extraLen) throws IOException {
            byte[] hdr = new byte[30];
            ByteBuffer bb = ByteBuffer.wrap(hdr).order(ByteOrder.LITTLE_ENDIAN);
            bb.putInt(0x04034B50);
            bb.putShort((short) 20);
            bb.putShort((short) 0);
            bb.putShort((short) method);
            bb.putShort((short) 0);
            bb.putShort((short) 0x5421); // 2026-01-01 fixed DOS date
            bb.putInt(crc);
            bb.putInt((int) compSize);
            bb.putInt((int) uncompSize);
            bb.putShort((short) nameBytes.length);
            bb.putShort((short) extraLen);
            out.write(hdr);
            out.write(nameBytes);
            if (extraLen > 0) {
                out.write(new byte[extraLen]);
            }
            pos += 30L + nameBytes.length + extraLen;
        }

        @Override
        public void close() throws IOException {
            long cdOff = pos;
            long cdSize = 0;
            byte[] cdHdr = new byte[46];
            for (CdRecord rec : records) {
                ByteBuffer bb = ByteBuffer.wrap(cdHdr).order(ByteOrder.LITTLE_ENDIAN);
                bb.putInt(0x02014B50);
                bb.putShort((short) 20);
                bb.putShort((short) 20);
                bb.putShort((short) 0);
                bb.putShort((short) rec.method);
                bb.putShort((short) 0);
                bb.putShort((short) 0x5421);
                bb.putInt(rec.crc);
                bb.putInt((int) rec.compSize);
                bb.putInt((int) rec.uncompSize);
                bb.putShort((short) rec.nameBytes.length);
                bb.putShort((short) 0);
                bb.putShort((short) 0);
                bb.putShort((short) 0);
                bb.putShort((short) 0);
                bb.putInt(0);
                bb.putInt((int) rec.localHeaderOffset);
                out.write(cdHdr);
                out.write(rec.nameBytes);
                cdSize += 46L + rec.nameBytes.length;
            }
            byte[] eocd = new byte[22];
            ByteBuffer bb = ByteBuffer.wrap(eocd).order(ByteOrder.LITTLE_ENDIAN);
            bb.putInt(0x06054B50);
            bb.putShort((short) 0);
            bb.putShort((short) 0);
            bb.putShort((short) records.size());
            bb.putShort((short) records.size());
            bb.putInt((int) cdSize);
            bb.putInt((int) cdOff);
            bb.putShort((short) 0);
            out.write(eocd);
            out.flush();
            out.close();
        }
    }

    private static byte[] deflateBytes(byte[] raw) {
        Deflater def = new Deflater(6, true);
        def.setInput(raw);
        def.finish();
        ByteArrayOutputStream bos = new ByteArrayOutputStream(raw.length / 2 + 64);
        byte[] buf = new byte[16384];
        while (!def.finished()) {
            int n = def.deflate(buf);
            if (n > 0) bos.write(buf, 0, n);
        }
        def.end();
        return bos.toByteArray();
    }

    // --- Streaming APK Signature Scheme v2 ("APK Sig Block 42") ---
    public static void signApkV2(File unsignedApk, File signedOutApk, SigningMaterial sm) throws Exception {
        if (signedOutApk.getParentFile() != null) {
            //noinspection ResultOfMethodCallIgnored
            signedOutApk.getParentFile().mkdirs();
        }
        long fileLen;
        long cdOff;
        long eocdOff;
        byte[] eocdBytes;
        try (RandomAccessFile raf = new RandomAccessFile(unsignedApk, "r")) {
            fileLen = raf.length();
            eocdOff = findEocd(raf, fileLen);
            eocdBytes = new byte[(int) (fileLen - eocdOff)];
            raf.seek(eocdOff);
            raf.readFully(eocdBytes);
            cdOff = ByteBuffer.wrap(eocdBytes, 16, 4).order(ByteOrder.LITTLE_ENDIAN).getInt() & 0xFFFFFFFFL;

            List<byte[]> chunks = new ArrayList<>();
            collectChunkDigests(raf, 0, cdOff, chunks);
            collectChunkDigests(raf, cdOff, eocdOff, chunks);
            collectChunkDigests(raf, eocdOff, fileLen, chunks);

            MessageDigest topMd = MessageDigest.getInstance("SHA-256");
            topMd.update((byte) 0x5A);
            topMd.update(u32le(chunks.size()));
            for (byte[] d : chunks) {
                topMd.update(d);
            }
            byte[] contentDigest = topMd.digest();

            byte[] digestsSeq = lp(concat(u32le(SIG_RSA_PKCS1_V15_SHA256), lp(contentDigest)));
            byte[] certsSeq = lp(sm.certDer);
            byte[] signedData = concat(lp(digestsSeq), concat(lp(certsSeq), lp(new byte[0])));

            Signature sig = Signature.getInstance("SHA256withRSA");
            sig.initSign(sm.privateKey);
            sig.update(signedData);
            byte[] sigBytes = sig.sign();
            byte[] sigsSeq = lp(concat(u32le(SIG_RSA_PKCS1_V15_SHA256), lp(sigBytes)));

            byte[] signer = concat(lp(signedData), concat(lp(sigsSeq), lp(sm.spkiDer)));
            byte[] v2BlockVal = lp(lp(signer));
            byte[] pair = concat(u64le(4L + v2BlockVal.length), concat(u32le(V2_SIGNATURE_BLOCK_ID), v2BlockVal));

            int baseTotal = 8 + pair.length + 8 + 16;
            int rem = baseTotal % 4096;
            byte[] padPair = new byte[0];
            if (rem != 0) {
                int need = (4096 - rem) % 4096;
                if (need < 12) need += 4096;
                byte[] padVal = new byte[need - 12];
                padPair = concat(u64le(4L + padVal.length), concat(u32le(VERITY_PADDING_BLOCK_ID), padVal));
            }
            byte[] pairs = concat(pair, padPair);
            long blockSizeField = pairs.length + 8L + 16L;
            byte[] signingBlock = concat(
                    u64le(blockSizeField),
                    concat(pairs, concat(u64le(blockSizeField), "APK Sig Block 42".getBytes(StandardCharsets.US_ASCII)))
            );
            if (signingBlock.length % 4096 != 0) {
                throw new IllegalStateException("Signing block not 4KB-aligned: " + signingBlock.length);
            }

            long newCdOff = cdOff + signingBlock.length;
            byte[] newEocd = eocdBytes.clone();
            ByteBuffer.wrap(newEocd, 16, 4).order(ByteOrder.LITTLE_ENDIAN).putInt((int) newCdOff);

            try (BufferedOutputStream fos = new BufferedOutputStream(new FileOutputStream(signedOutApk), 65536)) {
                copyRange(raf, 0, cdOff, fos);
                fos.write(signingBlock);
                copyRange(raf, cdOff, eocdOff, fos);
                fos.write(newEocd);
                fos.flush();
            }
        }
    }

    private static long findEocd(RandomAccessFile raf, long fileLen) throws IOException {
        long minOff = Math.max(0, fileLen - 65535 - 22);
        int readLen = (int) (fileLen - minOff);
        byte[] tail = new byte[readLen];
        raf.seek(minOff);
        raf.readFully(tail);
        for (int i = tail.length - 22; i >= 0; i--) {
            if (tail[i] == 'P' && tail[i + 1] == 'K' && tail[i + 2] == 0x05 && tail[i + 3] == 0x06) {
                int cmtLen = ByteBuffer.wrap(tail, i + 20, 2).order(ByteOrder.LITTLE_ENDIAN).getShort() & 0xFFFF;
                if (i + 22 + cmtLen == tail.length) {
                    return minOff + i;
                }
            }
        }
        throw new IOException("ZIP EOCD not found");
    }

    private static void collectChunkDigests(RandomAccessFile raf, long start, long end, List<byte[]> out) throws Exception {
        byte[] buf = new byte[CHUNK_SIZE];
        long pos = start;
        raf.seek(pos);
        while (pos < end) {
            int want = (int) Math.min(CHUNK_SIZE, end - pos);
            raf.readFully(buf, 0, want);
            MessageDigest md = MessageDigest.getInstance("SHA-256");
            md.update((byte) 0xA5);
            md.update(u32le(want));
            md.update(buf, 0, want);
            out.add(md.digest());
            pos += want;
        }
    }

    private static void copyRange(RandomAccessFile raf, long start, long end, OutputStream out) throws IOException {
        byte[] buf = new byte[65536];
        long pos = start;
        raf.seek(pos);
        while (pos < end) {
            int want = (int) Math.min(buf.length, end - pos);
            raf.readFully(buf, 0, want);
            out.write(buf, 0, want);
            pos += want;
        }
    }

    private static byte[] lp(byte[] b) {
        return concat(u32le(b.length), b);
    }

    private static byte[] u32le(int v) {
        byte[] b = new byte[4];
        ByteBuffer.wrap(b).order(ByteOrder.LITTLE_ENDIAN).putInt(v);
        return b;
    }

    private static byte[] u64le(long v) {
        byte[] b = new byte[8];
        ByteBuffer.wrap(b).order(ByteOrder.LITTLE_ENDIAN).putLong(v);
        return b;
    }

    private static byte[] concat(byte[] a, byte[] b) {
        byte[] out = new byte[a.length + b.length];
        System.arraycopy(a, 0, out, 0, a.length);
        System.arraycopy(b, 0, out, a.length, b.length);
        return out;
    }

    private static byte[] readAll(File f) throws IOException {
        try (FileInputStream fis = new FileInputStream(f)) {
            ByteArrayOutputStream bos = new ByteArrayOutputStream((int) f.length());
            byte[] buf = new byte[8192];
            int n;
            while ((n = fis.read(buf)) > 0) bos.write(buf, 0, n);
            return bos.toByteArray();
        }
    }

    private static void writeAll(File f, byte[] data) throws IOException {
        try (FileOutputStream fos = new FileOutputStream(f)) {
            fos.write(data);
        }
    }
}
