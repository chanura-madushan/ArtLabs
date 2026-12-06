# Tests "Python > Install package (pip)". Works with or without numpy:
# 1) run it -> prints a hint   2) Python menu > Install package > numpy   3) run again
try:
    import numpy as np
except ImportError:
    print("numpy is not installed yet.")
    print("Use the Python menu > Install package (pip)... and install: numpy")
else:
    a = np.arange(1, 7).reshape(2, 3)
    print(a)
    print("sum:", a.sum(), " mean:", a.mean())
