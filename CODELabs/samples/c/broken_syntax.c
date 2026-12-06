// EXPECT: error on line 5 - expected ',' or ';' before 'printf'
#include <stdio.h>
int main(void) {
    int x = 5
    printf("%d\n", x);
    return 0;
}
