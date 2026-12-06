// Compiles fine. EXPECT after F5: line 6 marked - ArrayIndexOutOfBoundsException
class BrokenRuntime {
    public static void main(String[] args) {
        int[] a = {1, 2, 3};
        System.out.println("before");
        System.out.println(a[5]);
    }
}
