import java.util.ArrayList;
import java.util.List;

// Several classes in one file: only the first (public) class has main
public class Library {
    static class Book {
        final String title;
        final int year;

        Book(String title, int year) {
            this.title = title;
            this.year = year;
        }

        @Override
        public String toString() {
            return title + " (" + year + ")";
        }
    }

    public static void main(String[] args) {
        List<Book> books = new ArrayList<>();
        books.add(new Book("Clean Code", 2008));
        books.add(new Book("Effective Java", 2018));
        books.sort((x, y) -> Integer.compare(y.year, x.year));
        for (Book b : books) {
            System.out.println(b);
        }
    }
}
