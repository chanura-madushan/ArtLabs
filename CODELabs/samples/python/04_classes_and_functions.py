from dataclasses import dataclass


@dataclass
class Student:
    name: str
    marks: list

    def average(self) -> float:
        return sum(self.marks) / len(self.marks)


def best(students):
    return max(students, key=lambda s: s.average())


class_list = [Student("Nimal", [70, 80, 90]), Student("Kamal", [95, 85, 99])]
for s in class_list:
    print(f"{s.name}: {s.average():.1f}")
print("Top student:", best(class_list).name)
