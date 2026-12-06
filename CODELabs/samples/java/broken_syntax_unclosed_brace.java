// EXPECT: error - reached end of file while parsing / '{' was never closed
class BrokenBrace {
    public static void main(String[] args) {
        System.out.println("missing a closing brace below");

}
