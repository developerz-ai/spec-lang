export function value(sum: string): number {
  const parts = sum.match(/\d+|\S/g) ?? [];
  let at = 0;
  const refuse = (): never => {
    throw new Error("NoSum");
  };
  const factor = (): number => {
    const part = parts[at++] ?? refuse();
    if (part === "(") {
      const inside = terms();
      return parts[at++] === ")" ? inside : refuse();
    }
    return /^\d+$/.test(part) ? Number(part) : refuse();
  };
  const product = (): number => {
    let all = factor();
    while (parts[at] === "*") {
      at++;
      all *= factor();
    }
    return all;
  };
  const terms = (): number => {
    let all = product();
    while (parts[at] === "+" || parts[at] === "-") all += parts[at++] === "+" ? product() : -product();
    return all;
  };
  const all = terms();
  return at === parts.length ? all : refuse();
}
