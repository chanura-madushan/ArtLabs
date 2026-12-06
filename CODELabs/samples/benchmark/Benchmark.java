import java.security.MessageDigest;
import java.util.*;
import java.util.concurrent.*;

/**
 * Heavy CPU benchmark for testing PyJEdit's Run / Stop / live output.
 * Save as Benchmark.java and press F5. Lower SCALE if it takes too long
 * (SCALE = 1 is the full test, 0.25 is a quick one).
 */
public class Benchmark {

    static final double SCALE = 1.0;

    static int n(int base) { return Math.max(1, (int) (base * SCALE)); }

    static long total = 0;

    interface Task { long run() throws Exception; }

    static void bench(String name, Task t) throws Exception {
        long start = System.nanoTime();
        try {
            long checksum = t.run();
            long ms = (System.nanoTime() - start) / 1_000_000;
            total += ms;
            System.out.printf("%-38s %8d ms   (checksum %d)%n", name, ms, checksum);
        } catch (OutOfMemoryError e) {
            System.out.printf("%-38s SKIPPED (not enough memory; lower SCALE)%n", name);
        }
        System.out.flush();
    }

    // 1. Sieve of Eratosthenes
    static long sieve() {
        int limit = n(100_000_000);
        boolean[] composite = new boolean[limit + 1];
        for (long i = 2; i * i <= limit; i++)
            if (!composite[(int) i])
                for (long j = i * i; j <= limit; j += i) composite[(int) j] = true;
        int count = 0;
        for (int i = 2; i <= limit; i++) if (!composite[i]) count++;
        return count;
    }

    // 2. Recursive Fibonacci (call overhead)
    static int fib(int x) { return x < 2 ? x : fib(x - 1) + fib(x - 2); }

    // 3. Matrix multiplication
    static long matrix() {
        int size = n(900);
        double[][] a = new double[size][size], b = new double[size][size], c = new double[size][size];
        for (int i = 0; i < size; i++)
            for (int j = 0; j < size; j++) { a[i][j] = (i + j) % 7; b[i][j] = (i * j) % 5; }
        for (int i = 0; i < size; i++)
            for (int k = 0; k < size; k++) {
                double v = a[i][k];
                for (int j = 0; j < size; j++) c[i][j] += v * b[k][j];
            }
        double sum = 0;
        for (double[] row : c) for (double v : row) sum += v;
        return (long) sum;
    }

    // 4. Sorting millions of numbers
    static long sorting() {
        int size = n(14_000_000);
        Random r = new Random(42);
        int[] arr = new int[size];
        for (int i = 0; i < size; i++) arr[i] = r.nextInt();
        Arrays.sort(arr);
        Integer[] boxed = new Integer[size / 8];
        for (int i = 0; i < boxed.length; i++) boxed[i] = r.nextInt();
        Arrays.sort(boxed, Comparator.reverseOrder());
        return arr[size / 2] + boxed[0];
    }

    // 5. Collatz: longest chain under a limit
    static long collatz() {
        int limit = n(10_000_000);
        int best = 1, bestLen = 1;
        for (int i = 1; i < limit; i++) {
            long x = i;
            int len = 1;
            while (x != 1) { x = (x & 1) == 0 ? x >> 1 : 3 * x + 1; len++; }
            if (len > bestLen) { bestLen = len; best = i; }
        }
        return best * 1000L + bestLen;
    }

    // 6. HashMap / collections churn
    static long collections() {
        int size = n(6_000_000);
        Map<Integer, Integer> map = new HashMap<>();
        for (int i = 0; i < size; i++) map.merge(i % 100_003, i, Integer::sum);
        List<Integer> list = new ArrayList<>();
        for (int i = 0; i < size; i++) list.add(i ^ (i >> 3));
        Collections.shuffle(list, new Random(1));
        long s = 0;
        for (int v : list) s += v;
        return s + map.size();
    }

    // 7. String building and hashing
    static long strings() {
        int size = n(4_000_000);
        StringBuilder sb = new StringBuilder();
        for (int i = 0; i < size; i++) sb.append(i % 10).append((char) ('a' + i % 26));
        String s = sb.toString();
        long h = 0;
        for (int i = 0; i < 20; i++) h += (s + i).hashCode() + s.indexOf("9z") + s.toUpperCase().length();
        return h;
    }

    // 8. N-body style floating point simulation
    static long nbody() {
        int bodies = 200, steps = n(4000);
        double[] x = new double[bodies], y = new double[bodies], vx = new double[bodies], vy = new double[bodies];
        Random r = new Random(7);
        for (int i = 0; i < bodies; i++) { x[i] = r.nextDouble() * 100; y[i] = r.nextDouble() * 100; }
        for (int s = 0; s < steps; s++) {
            for (int i = 0; i < bodies; i++) {
                double fx = 0, fy = 0;
                for (int j = 0; j < bodies; j++) {
                    if (i == j) continue;
                    double dx = x[j] - x[i], dy = y[j] - y[i];
                    double d2 = dx * dx + dy * dy + 0.01;
                    double inv = 1.0 / (d2 * Math.sqrt(d2));
                    fx += dx * inv; fy += dy * inv;
                }
                vx[i] += fx * 0.001; vy[i] += fy * 0.001;
            }
            for (int i = 0; i < bodies; i++) { x[i] += vx[i]; y[i] += vy[i]; }
        }
        double e = 0;
        for (int i = 0; i < bodies; i++) e += vx[i] * vx[i] + vy[i] * vy[i];
        return (long) (e * 1_000_000);
    }

    // 9. Mandelbrot set
    static long mandelbrot() {
        int w = n(2000), h = n(2000), maxIter = 300;
        long inside = 0;
        for (int py = 0; py < h; py++)
            for (int px = 0; px < w; px++) {
                double cr = -2.0 + 3.0 * px / w, ci = -1.5 + 3.0 * py / h, zr = 0, zi = 0;
                int it = 0;
                while (zr * zr + zi * zi <= 4 && it < maxIter) {
                    double t = zr * zr - zi * zi + cr;
                    zi = 2 * zr * zi + ci; zr = t; it++;
                }
                if (it == maxIter) inside++;
            }
        return inside;
    }

    // 10. SHA-256 hashing loop
    static long sha() throws Exception {
        MessageDigest md = MessageDigest.getInstance("SHA-256");
        byte[] data = new byte[1024];
        int rounds = n(1_000_000);
        for (int i = 0; i < rounds; i++) {
            data[i % 1024] = (byte) i;
            data = md.digest(data.length == 32 ? Arrays.copyOf(data, 1024) : data);
            if (data.length != 1024) data = Arrays.copyOf(data, 1024);
        }
        return data[0] + data[17];
    }

    // 11. Multi-threaded parallel sum
    static long parallel() throws Exception {
        int threads = Runtime.getRuntime().availableProcessors();
        long perThread = n(500_000_000);
        ExecutorService pool = Executors.newFixedThreadPool(threads);
        List<Future<Long>> parts = new ArrayList<>();
        for (int t = 0; t < threads; t++) {
            final int id = t;
            parts.add(pool.submit(() -> {
                long s = 0;
                for (long i = 0; i < perThread; i++) s += (i * 31 + id) % 7;
                return s;
            }));
        }
        long sum = 0;
        for (Future<Long> f : parts) sum += f.get();
        pool.shutdown();
        return sum;
    }

    public static void main(String[] args) throws Exception {
        System.out.println("PyJEdit Java benchmark  |  SCALE = " + SCALE
                + "  |  CPU threads = " + Runtime.getRuntime().availableProcessors());
        System.out.println("-".repeat(74));
        long t0 = System.nanoTime();

        bench("1  Prime sieve (100M)", Benchmark::sieve);
        bench("2  Recursive fib(" + (SCALE >= 1 ? 46 : 40) + ")", () -> fib(SCALE >= 1 ? 46 : 40));
        bench("3  Matrix multiply (900x900)", Benchmark::matrix);
        bench("4  Sorting (14M ints + 1.7M boxed)", Benchmark::sorting);
        bench("5  Collatz longest chain (10M)", Benchmark::collatz);
        bench("6  HashMap / list churn (6M)", Benchmark::collections);
        bench("7  String building / hashing", Benchmark::strings);
        bench("8  N-body simulation (200 x 4000)", Benchmark::nbody);
        bench("9  Mandelbrot (2000x2000)", Benchmark::mandelbrot);
        bench("10 SHA-256 loop (1M)", Benchmark::sha);
        bench("11 Parallel sum (all cores)", Benchmark::parallel);

        System.out.println("-".repeat(74));
        System.out.printf("Sum of tests : %d ms%n", total);
        System.out.printf("Wall clock   : %.2f s%n", (System.nanoTime() - t0) / 1e9);
        Runtime rt = Runtime.getRuntime();
        System.out.printf("Heap in use  : %d MB%n", (rt.totalMemory() - rt.freeMemory()) / (1024 * 1024));
    }
}
