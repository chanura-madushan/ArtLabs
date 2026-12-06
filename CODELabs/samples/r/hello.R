scores <- c(70, 80, 90, 95)
cat("Hello, R!\n")
cat("mean:", mean(scores), " sd:", round(sd(scores), 2), "\n")
df <- data.frame(name = c("Ada", "Linus"), age = c(36, 28))
print(df)
square <- function(x) x^2
print(sapply(1:5, square))
