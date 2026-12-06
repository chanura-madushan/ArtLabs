#include <stdio.h>

int sum_to(int n) {
    int total = 0;
    for (int i = 1; i <= n; i++) total += i;
    return total;
}

int main(void) {
    setvbuf(stdout, NULL, _IONBF, 0);  /* show output immediately */
    printf("Hello, C!\n");
    printf("Sum 1..10 = %d\n", sum_to(10));
    return 0;
}
