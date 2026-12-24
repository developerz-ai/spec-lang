// The time in a trial of TypeScript. The harness puts this file beside the author's.
let ms = 0;

export const now = (): number => ms;

export const advance = (by: number): void => {
  ms += by;
};
