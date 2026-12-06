// EXPECT: error on line 4 - ';' expected
class BrokenSemicolon {
    public static void main(String[] args) {
        int x = 5
        System.out.println(x);
    }
}
