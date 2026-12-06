// EXPECT after F5: line 5 marked - TypeError
interface User { name: string }
const u = null as unknown as User;
console.log("start");
console.log(u.name);
