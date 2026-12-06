#include <stdio.h>

int main(void) {
    setvbuf(stdout, NULL, _IONBF, 0);  /* needed so the prompt shows before you type */
    int a, b;
    printf("Enter two numbers: ");
    if (scanf("%d %d", &a, &b) == 2) printf("%d + %d = %d\n", a, b, a + b);
    return 0;
}
