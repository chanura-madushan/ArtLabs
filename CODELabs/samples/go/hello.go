package main

import "fmt"

func fib(n int) int {
	if n < 2 {
		return n
	}
	return fib(n-1) + fib(n-2)
}

func main() {
	fmt.Println("Hello, Go!")
	for i := 1; i <= 5; i++ {
		fmt.Printf("fib(%d) = %d\n", i, fib(i))
	}
}
