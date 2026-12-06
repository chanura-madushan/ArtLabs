// EXPECT (needs a JDK): error on line 4 - cannot find symbol (variable y)
class BrokenUndefined {
    public static void main(String[] args) {
        System.out.println(y);
    }
}
