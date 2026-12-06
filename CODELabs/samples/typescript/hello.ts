// Runs directly with Node 22.18+ (types are erased). Enums/namespaces are not supported without a runner like tsx.
interface Student {
  name: string;
  marks: number[];
}

function average(s: Student): number {
  return s.marks.reduce((a, b) => a + b, 0) / s.marks.length;
}

const students: Student[] = [
  { name: "Nimal", marks: [70, 80, 90] },
  { name: "Kamal", marks: [95, 85, 99] },
];
for (const s of students) {
  console.log(`${s.name}: ${average(s).toFixed(1)}`);
}
