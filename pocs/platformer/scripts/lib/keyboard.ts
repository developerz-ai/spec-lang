// The keyboard of an X server, pressed from outside: XTEST events go the way of real ones, through the server to whichever
// window has the focus.

import { dlopen } from "bun:ffi";

/** Keys by the name X has for them. */
export type Key = "Left" | "Right" | "Up" | "Down" | "space" | "a" | "d" | "s" | "w" | "Escape";

const cString = (text: string) => Buffer.from(`${text}\0`);

function libraries() {
  try {
    const x = dlopen("libX11.so.6", {
      XOpenDisplay: { args: ["cstring"], returns: "ptr" },
      XCloseDisplay: { args: ["ptr"], returns: "i32" },
      XStringToKeysym: { args: ["cstring"], returns: "u64" },
      XKeysymToKeycode: { args: ["ptr", "u64"], returns: "u8" },
      XSync: { args: ["ptr", "i32"], returns: "i32" },
    });
    const test = dlopen("libXtst.so.6", { XTestFakeKeyEvent: { args: ["ptr", "u32", "i32", "u64"], returns: "i32" } });
    return { ...x.symbols, ...test.symbols };
  } catch (e) {
    throw new Error(`the X libraries that press keys cannot be loaded (apt install libx11-6 libxtst6): ${e}`);
  }
}

type Handle = NonNullable<ReturnType<ReturnType<typeof libraries>["XOpenDisplay"]>>;

export class Keyboard {
  private readonly x = libraries();
  private readonly display: Handle;

  constructor(name: string) {
    const display = this.x.XOpenDisplay(cString(name));
    if (!display) throw new Error(`no X server at ${name}`);
    this.display = display;
  }

  hold(...keys: Key[]): void {
    this.send(keys, 1);
  }

  release(...keys: Key[]): void {
    this.send(keys, 0);
  }

  close(): void {
    this.x.XCloseDisplay(this.display);
  }

  private send(keys: Key[], down: 0 | 1): void {
    for (const key of keys) {
      const code = this.x.XKeysymToKeycode(this.display, this.x.XStringToKeysym(cString(key)));
      if (code === 0) throw new Error(`the keyboard of this X server has no ${key}`);
      this.x.XTestFakeKeyEvent(this.display, code, down, 0n);
    }
    this.x.XSync(this.display, 0);
  }
}
