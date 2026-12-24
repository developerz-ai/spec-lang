// The same mistakes in the to-do app of pocs/todo-app, five times: in its source, and in the projects of out/ that say
// the same by hand. Each is one replacement in one file.

export const SIDES = ["spec-lang", "bun", "ruby", "rust", "cpp"] as const;
export type Side = (typeof SIDES)[number];

/** In `file`, from the folder of the side's project, `is` becomes `becomes`. */
export type Edit = { file: string; is: string; becomes: string };
export type Mistake = { name: string; says: string; edits: Record<Side, Edit> };

const ADD = {
  "spec-lang": { file: "todo/board.slg", is: "next_no = no + 1;" },
  bun: { file: "src/board/add.ts", is: "nextNo: nextNo(no)" },
  ruby: { file: "lib/todo/board/add.rb", is: "next_no: no + 1" },
  rust: { file: "src/board/add.rs", is: "world.next_no = next_no;" },
  cpp: { file: "src/board/add.cpp", is: "next.next_no = no.next();" },
};
const DONE = {
  "spec-lang": { file: "todo/board.slg", is: "tasks[no].status = Done;" },
  bun: { file: "src/board/done.ts", is: 'status: "Done" as const' },
  ruby: { file: "lib/todo/board/done.rb", is: "with(status: Model::Status::DONE)" },
  rust: { file: "src/board/done.rs", is: "task.status = Status::Done;" },
  cpp: { file: "src/board/done_reopen.cpp", is: "t.status = to;" },
};

export const MISTAKES: Mistake[] = [
  {
    name: "syntax",
    says: "an operand is missing",
    edits: {
      "spec-lang": { ...ADD["spec-lang"], becomes: "next_no = no + ;" },
      bun: { ...ADD.bun, becomes: "nextNo: nextNo(no +)" },
      ruby: { ...ADD.ruby, becomes: "next_no: no + " },
      rust: { ...ADD.rust, becomes: "world.next_no = next_no + ;" },
      cpp: { ...ADD.cpp, becomes: "next.next_no = no.next() + ;" },
    },
  },
  {
    name: "name",
    says: "a name that nothing has",
    edits: {
      "spec-lang": { ...ADD["spec-lang"], becomes: "next_no = nou + 1;" },
      bun: { ...ADD.bun, becomes: "nextNo: nextNo(nou)" },
      ruby: { ...ADD.ruby, becomes: "next_no: nou + 1" },
      rust: { ...ADD.rust, becomes: "world.next_no = next_nou;" },
      cpp: { ...ADD.cpp, becomes: "next.next_no = nou.next();" },
    },
  },
  {
    name: "type",
    says: "a status is a number",
    edits: {
      "spec-lang": { ...DONE["spec-lang"], becomes: "tasks[no].status = 3;" },
      bun: { ...DONE.bun, becomes: "status: 3 as const" },
      ruby: { ...DONE.ruby, becomes: "with(status: 3)" },
      rust: { ...DONE.rust, becomes: "task.status = 3;" },
      cpp: { ...DONE.cpp, becomes: "t.status = 3;" },
    },
  },
  {
    name: "number used twice",
    says: "adding a task does not move the counter",
    edits: {
      "spec-lang": { ...ADD["spec-lang"], becomes: "next_no = no;" },
      bun: { ...ADD.bun, becomes: "nextNo: no" },
      ruby: { ...ADD.ruby, becomes: "next_no: no" },
      rust: { ...ADD.rust, becomes: "world.next_no = next_no.min(no);" },
      cpp: { ...ADD.cpp, becomes: "next.next_no = no;" },
    },
  },
  {
    name: "done does nothing",
    says: "a finished task stays open",
    edits: {
      "spec-lang": { ...DONE["spec-lang"], becomes: "tasks[no].status = Open;" },
      bun: { ...DONE.bun, becomes: 'status: "Open" as const' },
      ruby: { ...DONE.ruby, becomes: "with(status: Model::Status::OPEN)" },
      rust: { ...DONE.rust, becomes: "task.status = Status::Open;" },
      cpp: { ...DONE.cpp, becomes: "t.status = from;" },
    },
  },
];
