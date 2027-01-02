/** What each came to, once all are at an end: who cleans up after the first that fails takes the folder of the others away. */
export async function settled<T>(all: Promise<T>[]): Promise<T[]> {
  await Promise.allSettled(all);
  return Promise.all(all);
}
