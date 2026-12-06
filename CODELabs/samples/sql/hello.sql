-- Runs on a temporary in-memory SQLite database (press F5)
CREATE TABLE students (id INTEGER PRIMARY KEY, name TEXT, course TEXT);
CREATE TABLE marks (student_id INTEGER, score INTEGER);

INSERT INTO students (name, course) VALUES ('Nimal', 'SE'), ('Kamal', 'DS'), ('Sunil', 'SE');
INSERT INTO marks VALUES (1, 80), (1, 90), (2, 70), (3, 85);

SELECT s.name, s.course, AVG(m.score) AS average
FROM students s
JOIN marks m ON m.student_id = s.id
GROUP BY s.id
ORDER BY average DESC;
