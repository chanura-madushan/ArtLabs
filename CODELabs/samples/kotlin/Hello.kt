data class Person(val name: String, val age: Int)

fun main() {
    val people = listOf(Person("Ada", 36), Person("Linus", 28))
    for (p in people) println("${p.name} is ${p.age}")
    println("Oldest: ${people.maxByOrNull { it.age }?.name}")
}
