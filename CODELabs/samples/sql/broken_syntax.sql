-- EXPECT: error on line 3 - near "SELEC": syntax error
CREATE TABLE t (a INTEGER);
SELEC * FROM t;
