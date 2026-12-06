// EXPECT (needs a JDK): error on line 4 - incompatible types: String cannot be converted to int
class BrokenType {
    public static void main(String[] args) {
        int count = "five";
        System.out.println(count);
    }
}
