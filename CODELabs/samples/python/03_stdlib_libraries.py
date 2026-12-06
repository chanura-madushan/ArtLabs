# Uses only the standard library, so it works on every Python install
import json
import math
import random
import statistics
from collections import Counter
from datetime import datetime

data = {"editor": "PyJEdit", "pi": round(math.pi, 4)}
print(json.dumps(data, indent=2))

nums = [random.randint(1, 100) for _ in range(10)]
print("numbers :", nums)
print("mean    :", statistics.mean(nums))
print("median  :", statistics.median(nums))
print("words   :", Counter("to be or not to be".split()).most_common(2))
print("time    :", datetime.now().strftime("%Y-%m-%d %H:%M"))
