/**
 * Works through the items in their order, so many at once. When `work` says "no more" it starts none and waits for those that
 * run; when it says "enough" it returns whatever still runs.
 */
export async function each<T>(items: T[], atOnce: number, work: (item: T) => Promise<"go on" | "no more" | "enough">): Promise<void> {
  const left = [...items];
  const enough = Promise.withResolvers<void>();
  const worker = async () => {
    for (let item = left.shift(); item !== undefined; item = left.shift()) {
      const says = await work(item);
      if (says !== "go on") left.length = 0;
      if (says === "enough") enough.resolve();
    }
  };
  await Promise.race([Promise.all(Array.from({ length: atOnce }, worker)), enough.promise]);
}
