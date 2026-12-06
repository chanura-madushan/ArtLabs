// Needs the .NET SDK 10+ (single-file programs)
var names = new List<string> { "Ada", "Linus", "Grace" };
foreach (var n in names)
{
    Console.WriteLine($"Hello, {n}!");
}
Console.WriteLine(names.Count);
