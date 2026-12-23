/**
 * Works through the items in their order, so many at once, until `work` says that is enough: then it returns, whatever
 * still runs, and starts nothing more.
 */
export async function each<T>(items: T[], atOnce: number, work: (item: T) => Promise<"go on" | "enough">): Promise<void> {
  const left = [...items];
  const enough = Promise.withResolvers<void>();
  const worker = async () => {
    for (let item = left.shift(); item !== undefined; item = left.shift()) {
      if ((await work(item)) === "go on") continue;
      left.length = 0;
      enough.resolve();
    }
  };
  await Promise.race([Promise.all(Array.from({ length: atOnce }, worker)), enough.promise]);
}
