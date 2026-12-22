import com.android.apksig.ApkVerifier;
import com.android.apksig.util.DataSink;
import com.android.apksig.util.DataSource;
import java.io.File;
import java.io.IOException;
import java.io.RandomAccessFile;
import java.nio.ByteBuffer;
import java.nio.channels.FileChannel;
import java.security.MessageDigest;
import java.security.cert.X509Certificate;

public final class FastApkVerifier {
    public static void main(String[] args) throws Exception {
        if (args.length != 1) throw new IllegalArgumentException("Expected one APK path");
        File apk = new File(args[0]);
        try (RandomAccessFile input = new RandomAccessFile(apk, "r")) {
            ApkVerifier.Result result = new ApkVerifier.Builder(new MappedSource(input.getChannel())).build().verify();
            if (!result.isVerified()) throw new IOException("APK signature verification failed: " + result.getErrors());
            int index = 0;
            for (X509Certificate certificate : result.getSignerCertificates()) {
                byte[] digest = MessageDigest.getInstance("SHA-256").digest(certificate.getEncoded());
                StringBuilder hex = new StringBuilder();
                for (byte value : digest) {
                    hex.append("0123456789abcdef".charAt((value & 255) >>> 4));
                    hex.append("0123456789abcdef".charAt(value & 15));
                }
                System.out.println("Signer #" + (++index) + " certificate SHA-256 digest: " + hex);
            }
            if (index == 0) throw new IOException("Verified APK has no signer certificate");
        }
    }

    private static final class MappedSource implements DataSource {
        private static final int REGION = 64 * 1024 * 1024;
        private static final int FEED_CHUNK = 1024 * 1024;
        private final ByteBuffer[] regions;
        private final long start;
        private final long length;

        MappedSource(FileChannel channel) throws IOException {
            this.start = 0;
            this.length = channel.size();
            if (length == 0 || length > 2L * 1024 * 1024 * 1024) throw new IOException("Invalid APK length");
            this.regions = new ByteBuffer[(int) ((length + REGION - 1) / REGION)];
            for (int i = 0; i < regions.length; i++) {
                long offset = (long) i * REGION;
                regions[i] = channel.map(FileChannel.MapMode.READ_ONLY, offset, Math.min(REGION, length - offset));
            }
        }

        private MappedSource(ByteBuffer[] regions, long start, long length) {
            this.regions = regions;
            this.start = start;
            this.length = length;
        }

        private void check(long offset, long count) {
            if (offset < 0 || count < 0 || offset > length || count > length - offset) {
                throw new IndexOutOfBoundsException("APK data range is outside the file");
            }
        }

        @Override public long size() { return length; }

        @Override public DataSource slice(long offset, long count) {
            check(offset, count);
            return new MappedSource(regions, start + offset, count);
        }

        private ByteBuffer region(long offset, long count) {
            long absolute = start + offset;
            int inside = (int) (absolute % REGION);
            ByteBuffer view = regions[(int) (absolute / REGION)].duplicate();
            view.position(inside);
            view.limit(inside + (int) Math.min(count, Math.min(FEED_CHUNK, view.remaining())));
            return view.slice();
        }

        @Override public void feed(long offset, long count, DataSink sink) throws IOException {
            check(offset, count);
            while (count > 0) {
                ByteBuffer view = region(offset, count);
                int size = view.remaining();
                sink.consume(view);
                offset += size;
                count -= size;
            }
        }

        @Override public void copyTo(long offset, int count, ByteBuffer target) throws IOException {
            check(offset, count);
            if (target.remaining() < count) throw new java.nio.BufferOverflowException();
            while (count > 0) {
                ByteBuffer view = region(offset, count);
                int size = view.remaining();
                target.put(view);
                offset += size;
                count -= size;
            }
        }

        @Override public ByteBuffer getByteBuffer(long offset, int count) throws IOException {
            check(offset, count);
            if (count == 0) return ByteBuffer.allocate(0);
            ByteBuffer view = region(offset, count);
            if (view.remaining() == count) return view;
            ByteBuffer result = ByteBuffer.allocate(count);
            copyTo(offset, count, result);
            result.flip();
            return result;
        }
    }
}
