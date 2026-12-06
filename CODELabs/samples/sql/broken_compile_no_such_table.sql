-- EXPECT: error on line 3 - no such table: missing_table
CREATE TABLE t (a INTEGER);
SELECT * FROM missing_table;
