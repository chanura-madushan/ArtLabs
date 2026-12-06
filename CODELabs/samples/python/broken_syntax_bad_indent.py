# EXPECT: error on line 4 - IndentationError (unexpected indent)
def add(a, b):
    total = a + b
      return total

print(add(1, 2))
