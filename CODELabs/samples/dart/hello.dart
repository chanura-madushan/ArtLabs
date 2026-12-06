class Person {
  final String name;
  final int age;
  Person(this.name, this.age);
}

void main() {
  final people = [Person('Ada', 36), Person('Linus', 28)];
  for (final p in people) {
    print('${p.name} is ${p.age}');
  }
}
