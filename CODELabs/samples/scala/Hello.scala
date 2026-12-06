@main def hello(): Unit =
  val xs = List(1, 2, 3, 4)
  println("Hello, Scala!")
  println(xs.map(x => x * x).sum)
