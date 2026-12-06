<?php
function fib(int $n): int { return $n < 2 ? $n : fib($n - 1) + fib($n - 2); }

$items = ["apple" => 3, "pear" => 5];
foreach ($items as $name => $qty) {
    echo "$name: $qty\n";
}
echo "fib(15) = " . fib(15) . "\n";
